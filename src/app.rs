use std::collections::HashMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::dir::{DirSnapshot, EntryKind, FileEntry, LinkState, ListOptions};
use crate::key::{Code, Key, Modifiers};
use crate::preview::{self, FileContent, Preview};
use crate::sort::Sort;
use crate::terminal::{self, TerminalGuard};
use crate::{open, ui};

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
    snapshot: DirSnapshot,
    parent: Option<DirSnapshot>,
    preview: Preview,
    cursor: usize,
    last_cursor: HashMap<PathBuf, OsString>,
    prev_cwd: Option<PathBuf>,
    help: bool,
    page_rows: usize,
    status: Option<String>,
}

impl App {
    pub fn new(cwd: PathBuf, config: Config) -> io::Result<App> {
        let options = ListOptions {
            show_hidden: config.ui.show_hidden,
            sort: config.sort.clone(),
        };
        let snapshot = DirSnapshot::read(&cwd, &options)?;
        let parent = cwd
            .parent()
            .and_then(|p| DirSnapshot::read(p, &options).ok());
        let mut app = App {
            config,
            snapshot,
            parent,
            preview: Preview::default(),
            cursor: 0,
            last_cursor: HashMap::new(),
            prev_cwd: None,
            help: false,
            page_rows: 20,
            status: None,
        };
        app.refresh_preview();
        Ok(app)
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn entries(&self) -> &[FileEntry] {
        &self.snapshot.entries
    }

    pub fn cwd(&self) -> &Path {
        &self.snapshot.path
    }

    pub fn parent(&self) -> Option<&[FileEntry]> {
        self.parent.as_ref().map(|parent| parent.entries.as_slice())
    }

    pub fn parent_cursor(&self) -> Option<usize> {
        let parent = &self.parent.as_ref()?.entries;
        let name = self.snapshot.path.file_name()?;
        parent.iter().position(|e| e.name == name)
    }

    pub fn preview(&self) -> &Preview {
        &self.preview
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn is_help_open(&self) -> bool {
        self.help
    }

    pub fn sort(&self) -> &Sort {
        &self.config.sort
    }

    pub fn show_hidden(&self) -> bool {
        self.config.ui.show_hidden
    }

    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    pub fn set_status(&mut self, msg: String) {
        self.status = Some(msg);
    }

    // ---- Input ----

    pub fn handle_key(&mut self, key: Key) -> Control {
        self.status = None;
        if self.help {
            self.help = false;
            return Control::Continue;
        }
        let mods = key.mods;
        let plain = mods == Modifiers::default();
        let shifted = !mods.ctrl && !mods.alt && !mods.meta;
        match key.code {
            Code::Up if plain => self.move_cursor_by(-1),
            Code::Down if plain => self.move_cursor_by(1),
            Code::Char('u') if mods.ctrl => self.move_cursor_by(-self.half_page()),
            Code::Char('d') if mods.ctrl => self.move_cursor_by(self.half_page()),
            Code::PageUp if plain => self.move_cursor_by(-self.half_page() * 2),
            Code::PageDown if plain => self.move_cursor_by(self.half_page() * 2),
            Code::Home if plain => self.move_cursor_to(0),
            Code::End if plain => {
                self.move_cursor_to(self.snapshot.entries.len().saturating_sub(1))
            }
            Code::Left if plain => self.go_parent(),
            Code::Right | Code::Enter if plain => return self.activate(),
            Code::Char('-') if plain => self.go_back(),
            Code::Char('~') if shifted => self.go_home(),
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
            Code::Char('o') if plain => return self.open_external(),
            Code::Char('?') if shifted => self.help = true,
            Code::Char('q') if plain => return Control::Quit,
            Code::Char('c') if mods.ctrl => return Control::Quit,
            _ => {}
        }
        Control::Continue
    }

    // ---- Navigation ----

    pub fn set_page_rows(&mut self, rows: usize) {
        self.page_rows = rows.max(1);
    }

    pub fn refresh(&mut self) {
        let focus = self
            .snapshot
            .entries
            .get(self.cursor)
            .map(|e| e.name.clone());
        self.enter_dir(self.snapshot.path.clone(), focus);
    }

    fn go_parent(&mut self) {
        let parent = match self.snapshot.path.parent() {
            Some(parent) => parent,
            None => return,
        };
        let child = self.snapshot.path.file_name().map(OsString::from);
        self.enter_dir(parent.to_path_buf(), child);
    }

    fn activate(&mut self) -> Control {
        let entry = match self.snapshot.entries.get(self.cursor) {
            Some(entry) if entry.link != LinkState::Broken => entry,
            _ => return Control::Continue,
        };
        match entry.kind {
            EntryKind::Dir => {
                let target = self.snapshot.path.join(&entry.name);
                self.enter_dir(target, None);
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
        if let Some(prev) = self.prev_cwd.clone() {
            self.enter_dir(prev, None);
        }
    }

    fn open_external(&mut self) -> Control {
        match self.snapshot.entries.get(self.cursor) {
            Some(entry) => Control::OpenExternal(self.snapshot.path.join(&entry.name)),
            None => Control::Continue,
        }
    }

    fn half_page(&self) -> isize {
        (self.page_rows / 2).max(1) as isize
    }

    fn move_cursor_by(&mut self, delta: isize) {
        if self.snapshot.entries.is_empty() {
            return;
        }
        let max = self.snapshot.entries.len() - 1;
        let next = self.cursor.saturating_add_signed(delta).min(max);
        if next != self.cursor {
            self.cursor = next;
            self.refresh_preview();
        }
    }

    fn move_cursor_to(&mut self, index: usize) {
        if self.snapshot.entries.is_empty() {
            return;
        }
        let next = index.min(self.snapshot.entries.len() - 1);
        if next != self.cursor {
            self.cursor = next;
            self.refresh_preview();
        }
    }

    fn open_file(&mut self) -> Control {
        let path = self
            .snapshot
            .path
            .join(&self.snapshot.entries[self.cursor].name);
        match &self.preview.body {
            preview::Body::File(FileContent::Binary { .. }) => {
                self.status = Some("binary - o opens it".into());
                Control::Continue
            }
            preview::Body::Error(err) => {
                self.status = Some(err.clone());
                Control::Continue
            }
            _ => Control::OpenEditor(path),
        }
    }

    fn enter_dir(&mut self, path: PathBuf, focus: Option<OsString>) {
        let options = self.config.list_options();
        let snapshot = match DirSnapshot::read(&path, &options) {
            Ok(snapshot) => snapshot,
            Err(err) => {
                self.status = Some(format!("cannot open {}: {err}", path.display()));
                return;
            }
        };
        if let Some(entry) = self.snapshot.entries.get(self.cursor) {
            self.last_cursor
                .insert(self.snapshot.path.clone(), entry.name.clone());
        }
        if path != self.snapshot.path {
            self.prev_cwd = Some(self.snapshot.path.clone());
        }
        self.snapshot = snapshot;
        self.parent = self
            .snapshot
            .path
            .parent()
            .and_then(|p| DirSnapshot::read(p, &options).ok());
        self.cursor = self.cursor_for(focus);
        self.refresh_preview();
    }

    fn cursor_for(&self, focus: Option<OsString>) -> usize {
        let find = |name: &OsString| self.snapshot.entries.iter().position(|e| &e.name == name);
        if let Some(index) = focus.as_ref().and_then(find) {
            return index;
        }
        match self.last_cursor.get(&self.snapshot.path) {
            Some(name) => find(name).unwrap_or_else(|| self.clamped_cursor()),
            None => 0,
        }
    }

    fn clamped_cursor(&self) -> usize {
        if self.snapshot.entries.is_empty() {
            0
        } else {
            self.cursor.min(self.snapshot.entries.len() - 1)
        }
    }

    fn refresh_preview(&mut self) {
        if !self.config.preview.enabled {
            self.preview = Preview::default();
            return;
        }
        self.preview = match self.snapshot.entries.get(self.cursor) {
            None => Preview::default(),
            Some(entry) => preview::build(
                &self.snapshot.path.join(&entry.name),
                entry,
                &self.config.preview_options(),
            ),
        };
    }
}
