use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::files::{is_binary, EntryKind, FileEntry, LinkState, ListOptions, Preview, Sort};
use crate::key::{Code, Key, Modifiers};
use crate::session::{Clipboard, Listing, SearchOutcome, Selection, Tab};
use crate::terminal::{self, TerminalGuard};
use crate::{files, open, ui};

pub fn run(cwd: PathBuf, config: Config, notice: Option<String>) -> io::Result<()> {
    let _guard = TerminalGuard::new()?;
    let mut terminal = terminal::open()?;
    let mut app = App::new(cwd, config)?;
    if let Some(notice) = notice {
        app.set_status(notice);
    }
    let perf = std::env::var_os("STRATA_PERF").is_some();
    loop {
        let start = std::time::Instant::now();
        terminal.draw(|frame| ui::draw(frame, &app))?;
        if perf {
            eprintln!("draw {}us", start.elapsed().as_micros());
        }
        app.set_page_rows(ui::page_rows(terminal.size()?.height));
        let combo = match terminal::next_key()? {
            Some(combo) => combo,
            None => continue,
        };
        let start = std::time::Instant::now();
        let outcome = app.handle_key(combo);
        if perf {
            eprintln!("key {}us", start.elapsed().as_micros());
        }
        match outcome {
            Control::Continue => {}
            Control::OpenEditor(path) => {
                let configured_editor = app.config().open.editor.clone();
                if let Err(err) = open::in_editor(&mut terminal, &path, &configured_editor)? {
                    app.set_status(err);
                }
                app.refresh();
            }
            Control::OpenExternal(path) => {
                if let Err(err) = open::in_desktop(&path) {
                    app.set_status(err);
                }
            }
            Control::Quit => return Ok(()),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Control {
    Continue,
    OpenEditor(PathBuf),
    OpenExternal(PathBuf),
    Quit,
}

pub struct App {
    config: Config,
    tab: Tab,
    mode: Mode,
    preview: Preview,
    selection: Selection,
    clipboard: Option<Clipboard>,
    help: bool,
    status: Option<String>,
}

impl App {
    fn new(cwd: PathBuf, config: Config) -> io::Result<App> {
        let options = ListOptions {
            show_hidden: config.ui.show_hidden,
            sort: config.sort.clone(),
        };
        let tab = Tab::new(cwd, options)?;
        let mut app = App {
            config,
            tab,
            mode: Mode::Normal,
            preview: Preview::default(),
            selection: Selection::default(),
            clipboard: None,
            help: false,
            status: None,
        };
        app.refresh_preview();
        Ok(app)
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn entries(&self) -> &[FileEntry] {
        self.tab.listing().entries()
    }

    pub fn listing(&self) -> &Listing {
        self.tab.listing()
    }

    pub fn current(&self) -> Option<&FileEntry> {
        self.tab.listing().cursor_entry()
    }

    pub fn cwd(&self) -> &Path {
        self.tab.cwd()
    }

    pub fn parent(&self) -> Option<&[FileEntry]> {
        self.tab.parent()
    }

    pub fn parent_cursor(&self) -> Option<usize> {
        self.tab.parent_cursor()
    }

    pub fn preview(&self) -> &Preview {
        &self.preview
    }

    pub fn is_help_open(&self) -> bool {
        self.help
    }

    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    pub fn sort(&self) -> &Sort {
        &self.config.sort
    }

    pub fn show_hidden(&self) -> bool {
        self.config.ui.show_hidden
    }

    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    pub fn clipboard(&self) -> Option<&Clipboard> {
        self.clipboard.as_ref()
    }

    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    fn set_status(&mut self, msg: String) {
        self.status = Some(msg);
    }

    // ---- Input ----

    fn handle_key(&mut self, key: Key) -> Control {
        self.status = None;
        if self.help {
            self.help = false;
            return Control::Continue;
        }
        if matches!(self.mode, Mode::Input(_)) {
            return self.handle_input_key(key);
        }
        self.handle_action_key(key)
    }

    fn handle_input_key(&mut self, key: Key) -> Control {
        let input = match &mut self.mode {
            Mode::Input(input) => input,
            _ => return Control::Continue,
        };
        let kind = input.kind;
        match key.code {
            Code::Esc => {
                self.mode = Mode::Normal;
                self.cancel_input(kind);
            }
            Code::Enter => {
                let text = input.text.clone();
                self.mode = Mode::Normal;
                if text.is_empty() {
                    self.cancel_input(kind);
                }
            }
            Code::Up => self.move_by(-1),
            Code::Down => self.move_by(1),
            Code::Backspace => {
                input.text.pop();
                self.input_changed(kind);
            }
            Code::Char(c) if !key.mods.ctrl && !key.mods.alt && !key.mods.meta => {
                input.text.push(c);
                self.input_changed(kind);
            }
            _ => {}
        }
        Control::Continue
    }

    fn handle_action_key(&mut self, key: Key) -> Control {
        let mods = key.mods;
        let plain = mods == Modifiers::default();
        let shifted = !mods.ctrl && !mods.alt && !mods.meta;
        match key.code {
            Code::Up if plain => self.move_by(-1),
            Code::Down if plain => self.move_by(1),
            Code::Char('u') if mods.ctrl => self.move_by(-self.tab.listing().half_page()),
            Code::Char('d') if mods.ctrl => self.move_by(self.tab.listing().half_page()),
            Code::PageUp if plain => self.move_by(-self.tab.listing().half_page() * 2),
            Code::PageDown if plain => self.move_by(self.tab.listing().half_page() * 2),
            Code::Home if plain => self.move_to(0),
            Code::End if plain => self.move_bottom(),
            Code::Left if plain => self.go_parent(),
            Code::Right | Code::Enter if plain => return self.activate(),
            Code::Char('-') if plain => self.go_back(),
            Code::Char('~') if shifted => self.go_home(),
            Code::Char('f') if plain => self.start_input(InputKind::Filter),
            Code::Char('/') if plain => self.start_input(InputKind::Search),
            Code::Char('n') if plain => self.repeat_search(1),
            Code::Char('N') if shifted => self.repeat_search(-1),
            Code::Char('.') if plain => {
                self.config.ui.show_hidden = !self.config.ui.show_hidden;
                self.refresh();
            }
            Code::Char('s') if plain => {
                self.config.sort.by = self.config.sort.by.next();
                self.refresh();
            }
            Code::Char('S') if shifted => {
                self.config.sort.reverse = !self.config.sort.reverse;
                self.refresh();
            }
            Code::Char('r') if mods.ctrl => self.refresh(),
            Code::Char(' ') if plain => self.toggle_selection(),
            Code::Char('a') if mods.ctrl => self.select_all(),
            Code::Char('i') if plain => self.invert_selection(),
            Code::Char('u') if plain => self.selection.clear(),
            Code::Char('c') if plain => self.set_clipboard(false),
            Code::Char('x') if plain => self.set_clipboard(true),
            Code::Char('o') if plain => return self.open_external(),
            Code::Char('?') if shifted => self.help = true,
            Code::Char('q') if plain => return Control::Quit,
            Code::Char('c') if mods.ctrl => return Control::Quit,
            Code::Esc if plain => self.cancel(),
            _ => {}
        }
        Control::Continue
    }

    fn input_changed(&mut self, kind: InputKind) {
        let text = match &self.mode {
            Mode::Input(input) => input.text.clone(),
            _ => return,
        };
        match kind {
            InputKind::Filter => self.set_filter(&text),
            InputKind::Search => self.set_search(&text),
        }
    }

    // ---- Navigation ----

    fn set_page_rows(&mut self, rows: usize) {
        self.tab.listing_mut().set_page_rows(rows);
    }

    fn refresh(&mut self) {
        let options = self.config.list_options();
        match self.tab.set_options(options) {
            Ok(()) => self.refresh_preview(),
            Err(message) => self.status = Some(message),
        }
    }

    fn move_to(&mut self, index: usize) {
        self.tab.listing_mut().move_to(index);
        self.refresh_preview();
    }

    fn move_bottom(&mut self) {
        self.tab.listing_mut().move_to(usize::MAX);
        self.refresh_preview();
    }

    fn go_parent(&mut self) {
        let parent = match self.tab.cwd().parent() {
            Some(parent) => parent.to_path_buf(),
            None => return,
        };
        let child = self.tab.cwd().file_name().map(OsString::from);
        self.enter_dir(parent, child);
    }

    fn activate(&mut self) -> Control {
        let kind = match self.current() {
            Some(entry) if entry.link != LinkState::Broken => entry.kind,
            _ => return Control::Continue,
        };
        match kind {
            EntryKind::Dir => {
                if let Some(target) = self.tab.cursor_path() {
                    self.enter_dir(target, None);
                }
                Control::Continue
            }
            EntryKind::File => self.open_file(),
        }
    }

    fn go_home(&mut self) {
        if let Some(home) = std::env::home_dir() {
            self.enter_dir(home, None);
        }
    }

    fn go_back(&mut self) {
        match self.tab.back() {
            Ok(()) => self.refresh_preview(),
            Err(message) => self.status = Some(message),
        }
    }

    fn repeat_search(&mut self, step: isize) {
        match self.tab.listing_mut().repeat_search(step) {
            SearchOutcome::Moved => self.refresh_preview(),
            SearchOutcome::NoMatch(pattern) => self.status = Some(format!("no match: {pattern}")),
            SearchOutcome::NoPattern => {}
        }
    }

    fn open_external(&mut self) -> Control {
        match self.tab.cursor_path() {
            Some(path) => Control::OpenExternal(path),
            None => Control::Continue,
        }
    }

    fn move_by(&mut self, delta: isize) {
        self.tab.listing_mut().move_by(delta);
        self.refresh_preview();
    }

    fn open_file(&mut self) -> Control {
        let path = match self.tab.cursor_path() {
            Some(path) => path,
            None => return Control::Continue,
        };
        let status = match is_binary(&path) {
            Ok(false) => return Control::OpenEditor(path),
            Ok(true) => "binary - o opens it".to_owned(),
            Err(err) => err.to_string(),
        };
        self.status = Some(status);
        Control::Continue
    }

    fn enter_dir(&mut self, path: PathBuf, focus: Option<OsString>) {
        match self.tab.enter(path, focus) {
            Ok(()) => self.refresh_preview(),
            Err(message) => self.status = Some(message),
        }
    }

    fn set_filter(&mut self, pattern: &str) {
        self.tab.listing_mut().set_filter(pattern);
        self.refresh_preview();
    }

    fn set_search(&mut self, pattern: &str) {
        self.tab.listing_mut().set_search(pattern);
        self.refresh_preview();
    }

    fn refresh_preview(&mut self) {
        let (entry, path) = match (self.tab.listing().cursor_entry(), self.tab.cursor_path()) {
            (Some(entry), Some(path)) if self.config.preview.enabled => (entry.clone(), path),
            _ => {
                self.preview = Preview::default();
                return;
            }
        };
        self.preview = files::build(&path, &entry, &self.config.preview_options());
    }

    // ---- Files ----

    fn toggle_selection(&mut self) {
        let name = match self.current() {
            Some(entry) => entry.name.clone(),
            None => return,
        };
        let cwd = self.tab.cwd().to_path_buf();
        self.selection.toggle(&cwd, [&name]);
        self.move_by(1);
    }

    fn select_all(&mut self) {
        let names = self.tab.listing().visible_names();
        let cwd = self.tab.cwd().to_path_buf();
        self.selection.insert_all(&cwd, names);
    }

    fn invert_selection(&mut self) {
        let names = self.tab.listing().visible_names();
        let cwd = self.tab.cwd().to_path_buf();
        self.selection.toggle(&cwd, names);
    }

    fn set_clipboard(&mut self, cut: bool) {
        let paths = self.targets();
        if paths.is_empty() {
            return;
        }
        self.clipboard = Some(Clipboard::new(paths, cut));
    }

    fn targets(&self) -> Vec<PathBuf> {
        let paths = self.selection.roots();
        if !paths.is_empty() {
            return paths;
        }
        self.tab.cursor_path().into_iter().collect()
    }

    // ---- Prompts ----

    fn start_input(&mut self, kind: InputKind) {
        self.mode = Mode::Input(InputState {
            kind,
            text: String::new(),
        });
    }

    fn cancel(&mut self) {
        if self.tab.listing().filter().is_some() {
            self.set_filter("");
        } else if self.tab.listing().search().is_some() {
            self.tab.listing_mut().clear_search();
        } else if !self.selection.is_empty() {
            self.selection.clear();
        }
    }

    fn cancel_input(&mut self, kind: InputKind) {
        match kind {
            InputKind::Filter => self.set_filter(""),
            InputKind::Search => self.set_search(""),
        }
    }
}

pub enum Mode {
    Normal,
    Input(InputState),
}

pub struct InputState {
    pub kind: InputKind,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    Filter,
    Search,
}
