use std::ffi::OsStr;
use std::path::Path;

use super::pattern::{matches_filter, matches_search};
use crate::files::{DirSnapshot, FileEntry};

pub enum SearchOutcome {
    Moved,
    NoMatch(String),
    NoPattern,
}

pub struct Listing {
    snapshot: DirSnapshot,
    visible: Vec<usize>,
    cursor: usize,
    filter: Option<String>,
    search: Option<String>,
    page_rows: usize,
}

impl Listing {
    pub(super) fn new(snapshot: DirSnapshot) -> Listing {
        let len = snapshot.entries.len();
        Listing {
            snapshot,
            visible: (0..len).collect(),
            cursor: 0,
            filter: None,
            search: None,
            page_rows: 20,
        }
    }

    pub fn path(&self) -> &Path {
        &self.snapshot.path
    }

    pub fn generation(&self) -> u64 {
        self.snapshot.generation
    }

    pub fn entries(&self) -> &[FileEntry] {
        &self.snapshot.entries
    }

    pub fn rows(&self) -> &[usize] {
        &self.visible
    }

    pub fn len(&self) -> usize {
        self.visible.len()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn filter(&self) -> Option<&str> {
        self.filter.as_deref()
    }

    pub fn search(&self) -> Option<&str> {
        self.search.as_deref()
    }

    pub(super) fn enter(&mut self, snapshot: DirSnapshot, focus: Option<&OsStr>) {
        self.filter = None;
        self.cursor = 0;
        self.reload(snapshot, focus);
    }

    pub(super) fn reload(&mut self, snapshot: DirSnapshot, focus: Option<&OsStr>) {
        self.snapshot = snapshot;
        let previous = self.cursor;
        self.rebuild();
        self.cursor = focus
            .and_then(|name| self.position(name))
            .unwrap_or_else(|| self.clamped(previous));
    }

    fn rebuild(&mut self) {
        let lowered = self.filter.as_ref().map(|pattern| pattern.to_lowercase());
        self.visible = match &lowered {
            None => (0..self.snapshot.entries.len()).collect(),
            Some(pattern) => (0..self.snapshot.entries.len())
                .filter(|&i| matches_filter(&self.snapshot.entries[i].name, pattern))
                .collect(),
        };
    }

    fn clamped(&self, index: usize) -> usize {
        index.min(self.visible.len().saturating_sub(1))
    }

    pub fn cursor_entry(&self) -> Option<&FileEntry> {
        self.entry_index()
            .and_then(|index| self.snapshot.entries.get(index))
    }

    pub fn move_to(&mut self, index: usize) {
        if self.visible.is_empty() {
            return;
        }
        self.cursor = self.clamped(index);
    }

    pub fn move_by(&mut self, delta: isize) {
        self.move_to(self.cursor.saturating_add_signed(delta));
    }

    pub fn half_page(&self) -> isize {
        (self.page_rows / 2).max(1) as isize
    }

    pub fn set_page_rows(&mut self, rows: usize) {
        self.page_rows = rows.max(1);
    }

    fn entry_index(&self) -> Option<usize> {
        self.visible.get(self.cursor).copied()
    }

    pub fn set_filter(&mut self, pattern: &str) {
        let focus = self
            .entry_index()
            .map(|index| self.snapshot.entries[index].name.clone());
        self.filter = (!pattern.is_empty()).then(|| pattern.to_owned());
        self.rebuild();
        self.cursor = focus
            .and_then(|name| self.position(&name))
            .unwrap_or_default();
    }

    pub fn set_search(&mut self, pattern: &str) {
        if pattern.is_empty() {
            self.search = None;
            return;
        }
        self.search = Some(pattern.to_owned());
        if let Some(index) = self
            .visible
            .iter()
            .position(|&i| matches_search(&self.snapshot.entries[i].name, pattern))
        {
            self.cursor = index;
        }
    }

    pub fn repeat_search(&mut self, step: isize) -> SearchOutcome {
        let pattern = match &self.search {
            Some(pattern) => pattern.clone(),
            None => return SearchOutcome::NoPattern,
        };
        let len = self.visible.len();
        let mut index = self.cursor;
        for _ in 0..len {
            index = (index as isize + step).rem_euclid(len as isize) as usize;
            if matches_search(&self.snapshot.entries[self.visible[index]].name, &pattern) {
                self.cursor = index;
                return SearchOutcome::Moved;
            }
        }
        SearchOutcome::NoMatch(pattern)
    }

    pub fn clear_search(&mut self) {
        self.search = None;
    }

    pub fn visible_names(&self) -> impl Iterator<Item = &OsStr> {
        self.visible
            .iter()
            .map(|&index| self.snapshot.entries[index].name.as_os_str())
    }

    fn position(&self, name: &OsStr) -> Option<usize> {
        self.visible
            .iter()
            .position(|&i| self.snapshot.entries[i].name == name)
    }
}
