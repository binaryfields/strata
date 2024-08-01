use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::config::Config;
use crate::files::{is_binary, EntryKind, FileEntry, LinkState};
use crate::job::JobRequest;
use crate::key::{Code, Key, Modifiers};
use crate::ops;
use crate::session::{SearchOutcome, Session};
use crate::terminal::{self, TerminalGuard};
use crate::ui::{Confirm, Help, Input, InputKind, Pane, Prompt, Screen};
use crate::{open, ui};

const TICK: Duration = Duration::from_millis(50);

pub fn run(cwd: PathBuf, config: Config, notice: Option<String>) -> io::Result<()> {
    let _guard = TerminalGuard::new()?;
    let mut terminal = terminal::open()?;
    let mut app = App::new(cwd, config)?;
    if let Some(notice) = notice {
        app.session.notify(notice);
    }
    loop {
        app.session.settle();
        terminal.draw(|frame| ui::draw(frame, &app))?;
        app.set_page_rows(ui::page_rows(terminal.size()?.height));
        let timeout = app.session.busy().then_some(TICK);
        let combo = match terminal::next_key(timeout)? {
            Some(combo) => combo,
            None => continue,
        };
        match app.handle_key(combo) {
            Control::Continue => {}
            Control::OpenEditor(path) => {
                let configured_editor = app.session.config().open.editor.clone();
                let opened = open::in_editor(&mut terminal, &path, &configured_editor)?;
                app.session.resumed(opened);
            }
            Control::OpenExternal(path) => {
                if let Err(err) = open::in_desktop(&path) {
                    app.session.notify(err);
                }
            }
            Control::Quit => {
                app.session.shutdown();
                return Ok(());
            }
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
    session: Session,
    screen: Screen,
}

impl App {
    fn new(cwd: PathBuf, config: Config) -> io::Result<App> {
        let session = Session::new(cwd, config)?;
        Ok(App {
            session,
            screen: Screen::default(),
        })
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    pub fn current(&self) -> Option<&FileEntry> {
        self.session.tab.listing().cursor_entry()
    }

    pub fn progress_line(&self) -> Option<String> {
        let progress = self.session.jobs.progress()?;
        let label = match &progress.item {
            Some(item) => item.as_str(),
            None => "measuring",
        };
        let mut line = format!(
            "{} {}/{} \u{b7} {label} \u{b7} esc cancels",
            progress.kind.label(),
            progress.position,
            progress.total
        );
        if progress.queued > 0 {
            line.push_str(&format!(" \u{b7} +{}", progress.queued));
        }
        Some(line)
    }

    // ---- Input ----

    fn handle_key(&mut self, key: Key) -> Control {
        if self.screen.prompt.is_none() {
            self.session.clear_status();
        }
        match (&self.screen.prompt, &self.screen.pane) {
            (Some(Prompt::Input(_)), _) => self.handle_input_key(key),
            (Some(Prompt::Confirm(_)), _) => self.handle_confirm_key(key),
            (None, Pane::Browse) => self.handle_action_key(key),
            (None, Pane::Help(_)) => self.handle_help_key(),
        }
    }

    fn handle_help_key(&mut self) -> Control {
        self.screen.pane = Pane::Browse;
        Control::Continue
    }

    fn handle_input_key(&mut self, key: Key) -> Control {
        let input = match &mut self.screen.prompt {
            Some(Prompt::Input(input)) => input,
            Some(Prompt::Confirm(_)) | None => return Control::Continue,
        };
        let mods = key.mods;
        let plain = mods == Modifiers::default();
        match key.code {
            Code::Esc => self.cancel_prompt(),
            Code::Enter => self.submit_prompt(),
            Code::Up if plain => self.prompt_steer(-1),
            Code::Down if plain => self.prompt_steer(1),
            Code::Backspace => {
                input.pop();
                self.prompt_changed();
            }
            Code::Char(c) if !mods.ctrl && !mods.alt && !mods.meta => {
                input.push(c);
                self.prompt_changed();
            }
            _ => {}
        }
        Control::Continue
    }

    fn handle_confirm_key(&mut self, key: Key) -> Control {
        match key.code {
            Code::Char('y') | Code::Enter => self.confirm(),
            _ => self.screen.prompt = None,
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
            Code::Char('u') if mods.ctrl => self.move_by(-self.session.tab.listing().half_page()),
            Code::Char('d') if mods.ctrl => self.move_by(self.session.tab.listing().half_page()),
            Code::PageUp if plain => self.move_by(-self.session.tab.listing().half_page() * 2),
            Code::PageDown if plain => self.move_by(self.session.tab.listing().half_page() * 2),
            Code::Home if plain => self.move_to(0),
            Code::End if plain => self.move_bottom(),
            Code::Left if plain => self.go_parent(),
            Code::Right | Code::Enter if plain => return self.activate(),
            Code::Char('-') if plain => self.go_back(),
            Code::Char('~') if shifted => self.go_home(),
            Code::Char('f') if plain => {
                self.start_input(Input::new(InputKind::Filter, String::new()))
            }
            Code::Char('/') if plain => {
                self.start_input(Input::new(InputKind::Search, String::new()))
            }
            Code::Char('n') if plain => self.repeat_search(1),
            Code::Char('N') if shifted => self.repeat_search(-1),
            Code::Char('.') if plain => self.toggle_hidden(),
            Code::Char('s') if plain => self.cycle_sort(),
            Code::Char('S') if shifted => self.reverse_sort(),
            Code::Char('r') if mods.ctrl => self.reload(None),
            Code::Char(' ') if plain => self.toggle_selection(),
            Code::Char('a') if mods.ctrl => self.select_all(),
            Code::Char('i') if plain => self.invert_selection(),
            Code::Char('u') if plain => self.session.selection.clear(),
            Code::Char('c') if plain => self.set_clipboard(false),
            Code::Char('x') if plain => self.set_clipboard(true),
            Code::Char('v') if plain => self.paste(),
            Code::Char('B') if shifted => self.clear_clipboard(),
            Code::Char('o') if plain => return self.open_external(),
            Code::Char('d') if plain => self.request_trash(),
            Code::Char('D') if shifted => self.request_delete(),
            Code::Char('r') if plain => self.start_rename(),
            Code::Char('a') if plain => {
                self.start_input(Input::new(InputKind::Create, String::new()))
            }
            Code::Char('?') if shifted => self.screen.pane = Pane::Help(Help),
            Code::Char('q') if plain => return Control::Quit,
            Code::Char('c') if mods.ctrl => return Control::Quit,
            Code::Esc if plain => self.cancel(),
            _ => {}
        }
        Control::Continue
    }

    // ---- Navigation ----

    fn set_page_rows(&mut self, rows: usize) {
        self.session.tab.listing_mut().set_page_rows(rows);
    }

    fn move_to(&mut self, index: usize) {
        self.session.tab.listing_mut().move_to(index);
    }

    fn move_bottom(&mut self) {
        self.session.tab.listing_mut().move_to(usize::MAX);
    }

    fn go_parent(&mut self) {
        let parent = match self.session.tab.cwd().parent() {
            Some(parent) => parent.to_path_buf(),
            None => return,
        };
        let child = self.session.tab.cwd().file_name().map(OsString::from);
        self.enter_dir(parent, child);
    }

    fn activate(&mut self) -> Control {
        let kind = match self.current() {
            Some(entry) if entry.link != LinkState::Broken => entry.kind,
            _ => return Control::Continue,
        };
        match kind {
            EntryKind::Dir => {
                if let Some(target) = self.session.tab.cursor_path() {
                    self.enter_dir(target, None);
                }
                Control::Continue
            }
            EntryKind::File => self.open_file(),
        }
    }

    fn go_home(&mut self) {
        let home = self.session.home().map(Path::to_path_buf);
        if let Some(home) = home {
            self.enter_dir(home, None);
        }
    }

    fn go_back(&mut self) {
        if let Err(message) = self.session.tab.back() {
            self.session.notify(message);
        }
    }

    fn repeat_search(&mut self, step: isize) {
        match self.session.tab.listing_mut().repeat_search(step) {
            SearchOutcome::Moved => {}
            SearchOutcome::NoMatch(pattern) => self.session.notify(format!("no match: {pattern}")),
            SearchOutcome::NoPattern => {}
        }
    }

    fn open_external(&mut self) -> Control {
        match self.session.tab.cursor_path() {
            Some(path) => Control::OpenExternal(path),
            None => Control::Continue,
        }
    }

    fn move_by(&mut self, delta: isize) {
        self.session.tab.listing_mut().move_by(delta);
    }

    fn open_file(&mut self) -> Control {
        let path = match self.session.tab.cursor_path() {
            Some(path) => path,
            None => return Control::Continue,
        };
        let status = match is_binary(&path) {
            Ok(false) => return Control::OpenEditor(path),
            Ok(true) => "binary - o opens it".to_owned(),
            Err(err) => err.to_string(),
        };
        self.session.notify(status);
        Control::Continue
    }

    fn enter_dir(&mut self, path: PathBuf, focus: Option<OsString>) {
        if let Err(message) = self.session.tab.enter(path, focus) {
            self.session.notify(message);
        }
    }

    fn set_filter(&mut self, pattern: &str) {
        self.session.tab.listing_mut().set_filter(pattern);
    }

    fn set_search(&mut self, pattern: &str) {
        self.session.tab.listing_mut().set_search(pattern);
    }

    fn reload(&mut self, focus: Option<OsString>) {
        if let Err(message) = self.session.tab.reload(focus) {
            self.session.notify(message);
        }
    }

    // ---- View ----

    fn toggle_hidden(&mut self) {
        self.session
            .update_config(|config| config.ui.show_hidden = !config.ui.show_hidden);
    }

    fn cycle_sort(&mut self) {
        self.session
            .update_config(|config| config.sort.by = config.sort.by.next());
    }

    fn reverse_sort(&mut self) {
        self.session
            .update_config(|config| config.sort.reverse = !config.sort.reverse);
    }

    // ---- Files ----

    fn toggle_selection(&mut self) {
        let name = match self.current() {
            Some(entry) => entry.name.clone(),
            None => return,
        };
        self.session
            .selection
            .toggle(self.session.tab.cwd(), [&name]);
        self.move_by(1);
    }

    fn select_all(&mut self) {
        let names = self.session.tab.listing().visible_names();
        self.session
            .selection
            .insert_all(self.session.tab.cwd(), names);
    }

    fn invert_selection(&mut self) {
        let names = self.session.tab.listing().visible_names();
        self.session.selection.toggle(self.session.tab.cwd(), names);
    }

    fn set_clipboard(&mut self, cut: bool) {
        let paths = self.session.targets().paths;
        self.session.set_clipboard(paths, cut);
    }

    fn paste(&mut self) {
        if let Err(message) = self.session.paste() {
            self.session.notify(message);
        }
    }

    fn clear_clipboard(&mut self) {
        self.session.clear_clipboard();
        self.session.notify("clipboard cleared".to_owned());
    }

    fn request_trash(&mut self) {
        let targets = self.session.targets();
        if targets.paths.is_empty() {
            return;
        }
        let question = format!("trash {targets}? y/n");
        let request = JobRequest::Trash {
            sources: targets.paths,
        };
        if self.session.config().ops.confirm_trash {
            self.screen.prompt = Some(Prompt::Confirm(Confirm::new(question, request)));
        } else {
            self.session.jobs.start(request);
        }
    }

    fn request_delete(&mut self) {
        let targets = self.session.targets();
        if targets.paths.is_empty() {
            return;
        }
        let question = format!("delete {targets} permanently? y/n");
        self.screen.prompt = Some(Prompt::Confirm(Confirm::new(
            question,
            JobRequest::Delete {
                sources: targets.paths,
            },
        )));
    }

    fn confirm(&mut self) {
        if let Some(Prompt::Confirm(confirm)) = self.screen.prompt.take() {
            self.session.jobs.start(confirm.into_request());
        }
    }

    fn start_rename(&mut self) {
        let name = match self.current() {
            Some(entry) => entry.name.clone(),
            None => return,
        };
        let text = name.to_string_lossy().into_owned();
        self.screen.prompt = Some(Prompt::Input(Input::new(InputKind::Rename(name), text)));
    }

    fn commit_rename(&mut self, from: &OsStr, to: &str) {
        if to.is_empty() || to == from.to_string_lossy() {
            return;
        }
        match ops::rename(self.session.tab.cwd(), from, to) {
            Ok(focus) => self.reload(Some(focus)),
            Err(message) => self.session.notify(message),
        }
    }

    fn commit_create(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        match ops::create(self.session.tab.cwd(), text) {
            Ok(focus) => self.reload(focus),
            Err(message) => self.session.notify(message),
        }
    }

    // ---- Prompts ----

    fn start_input(&mut self, input: Input) {
        self.screen.prompt = Some(Prompt::Input(input));
    }

    fn cancel(&mut self) {
        if self.session.busy() {
            self.session.jobs.cancel_all();
        } else if self.session.tab.listing().filter().is_some() {
            self.set_filter("");
        } else if self.session.tab.listing().search().is_some() {
            self.session.tab.listing_mut().clear_search();
        } else if !self.session.selection.is_empty() {
            self.session.selection.clear();
        }
    }

    fn submit_prompt(&mut self) {
        if let Some(Prompt::Input(input)) = self.screen.prompt.take() {
            let (kind, text) = input.into_parts();
            self.submit(kind, text);
        }
    }

    fn cancel_prompt(&mut self) {
        if let Some(Prompt::Input(input)) = self.screen.prompt.take() {
            let (kind, _) = input.into_parts();
            self.edit(&kind, "");
        }
    }

    fn prompt_changed(&mut self) {
        let (kind, text) = match &self.screen.prompt {
            Some(Prompt::Input(input)) => (input.kind().clone(), input.text().to_owned()),
            Some(Prompt::Confirm(_)) | None => return,
        };
        self.edit(&kind, &text);
    }

    fn prompt_steer(&mut self, delta: isize) {
        let kind = match &self.screen.prompt {
            Some(Prompt::Input(input)) => input.kind().clone(),
            Some(Prompt::Confirm(_)) | None => return,
        };
        self.steer(&kind, delta);
    }

    fn submit(&mut self, kind: InputKind, text: String) {
        match kind {
            InputKind::Filter | InputKind::Search if text.is_empty() => self.edit(&kind, ""),
            InputKind::Filter | InputKind::Search => {}
            InputKind::Rename(from) => self.commit_rename(&from, &text),
            InputKind::Create => self.commit_create(&text),
        }
    }

    fn edit(&mut self, kind: &InputKind, text: &str) {
        match kind {
            InputKind::Filter => self.set_filter(text),
            InputKind::Search => self.set_search(text),
            InputKind::Rename(_) | InputKind::Create => {}
        }
    }

    fn steer(&mut self, kind: &InputKind, delta: isize) {
        match kind {
            InputKind::Filter | InputKind::Search => self.move_by(delta),
            InputKind::Rename(_) | InputKind::Create => {}
        }
    }
}
