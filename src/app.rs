use std::io;
use std::path::{Path, PathBuf};

use crate::dir::{DirSnapshot, FileEntry};
use crate::key::{Code, Key, Modifiers};

#[derive(Debug, PartialEq, Eq)]
pub enum Control {
    Continue,
    Quit,
}

pub struct App {
    snapshot: DirSnapshot,
    cursor: usize,
    page_rows: usize,
    status: Option<String>,
}

impl App {
    pub fn new(cwd: PathBuf) -> io::Result<App> {
        let snapshot = DirSnapshot::read(&cwd)?;
        Ok(App {
            snapshot,
            cursor: 0,
            page_rows: 20,
            status: None,
        })
    }

    pub fn entries(&self) -> &[FileEntry] {
        &self.snapshot.entries
    }

    pub fn cwd(&self) -> &Path {
        &self.snapshot.path
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    pub fn handle_key(&mut self, key: Key) -> Control {
        self.status = None;
        let mods = key.mods;
        let plain = mods == Modifiers::default();
        match key.code {
            Code::Up if plain => self.move_cursor_by(-1),
            Code::Down if plain => self.move_cursor_by(1),
            Code::Char('u') if mods.ctrl => self.move_cursor_by(-self.half_page()),
            Code::Char('d') if mods.ctrl => self.move_cursor_by(self.half_page()),
            Code::PageUp if plain => self.move_cursor_by(-self.half_page() * 2),
            Code::PageDown if plain => self.move_cursor_by(self.half_page() * 2),
            Code::Char('q') if plain => return Control::Quit,
            Code::Char('c') if mods.ctrl => return Control::Quit,
            _ => {}
        }
        Control::Continue
    }

    pub fn set_page_rows(&mut self, rows: usize) {
        self.page_rows = rows.max(1);
    }

    fn half_page(&self) -> isize {
        (self.page_rows / 2).max(1) as isize
    }

    fn move_cursor_by(&mut self, delta: isize) {
        if self.snapshot.entries.is_empty() {
            return;
        }
        let max = self.snapshot.entries.len() - 1;
        self.cursor = self.cursor.saturating_add_signed(delta).min(max);
    }
}
