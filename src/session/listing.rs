use std::ffi::OsStr;
use std::path::Path;

use super::pattern::{matches_filter, matches_glob, matches_search};
use super::scroll::scroll_offset;
use crate::error::Error;
use crate::files::{DirSnapshot, FileEntry};

pub struct Listing {
    snapshot: DirSnapshot,
    visible: Vec<usize>,
    cursor: Option<usize>,
    offset: usize,
    filter: Option<String>,
    search: Option<String>,
}

impl Listing {
    pub(super) fn new(snapshot: DirSnapshot, focus: Option<&OsStr>) -> Listing {
        let mut listing = Listing {
            snapshot: DirSnapshot::default(),
            visible: Vec::new(),
            cursor: None,
            offset: 0,
            filter: None,
            search: None,
        };
        listing.reload(snapshot, focus);
        listing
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

    pub fn visible(&self) -> &[usize] {
        &self.visible
    }

    pub fn len(&self) -> usize {
        self.visible.len()
    }

    pub fn cursor(&self) -> Option<usize> {
        self.cursor
    }

    pub fn offset(&self) -> usize {
        self.offset
    }

    pub fn filter(&self) -> Option<&str> {
        self.filter.as_deref()
    }

    pub fn search(&self) -> Option<&str> {
        self.search.as_deref()
    }

    pub(super) fn enter(&mut self, snapshot: DirSnapshot, focus: Option<&OsStr>) {
        self.filter = None;
        self.cursor = None;
        self.offset = 0;
        self.reload(snapshot, focus);
    }

    pub(super) fn reload(&mut self, snapshot: DirSnapshot, focus: Option<&OsStr>) {
        self.snapshot = snapshot;
        self.rebuild();
        let target = focus.and_then(|name| self.position(name));
        self.move_to(target.or(self.cursor).unwrap_or(0));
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

    pub fn cursor_entry(&self) -> Option<&FileEntry> {
        self.entry_index()
            .and_then(|index| self.snapshot.entries.get(index))
    }

    pub fn move_to(&mut self, index: usize) {
        self.cursor = (!self.visible.is_empty()).then(|| index.min(self.visible.len() - 1));
        if self.cursor.is_none() {
            self.offset = 0;
        }
    }

    pub fn move_by(&mut self, delta: isize) {
        self.move_to(self.cursor.unwrap_or_default().saturating_add_signed(delta));
    }

    pub fn follow(&mut self, rows: usize) {
        self.offset = self.cursor.map_or(0, |cursor| {
            scroll_offset(self.offset, cursor, self.visible.len(), rows)
        });
    }

    fn entry_index(&self) -> Option<usize> {
        self.cursor
            .and_then(|index| self.visible.get(index).copied())
    }

    pub fn set_filter(&mut self, pattern: &str) {
        let focus = self
            .entry_index()
            .map(|index| self.snapshot.entries[index].name.clone());
        self.filter = (!pattern.is_empty()).then(|| pattern.to_owned());
        self.rebuild();
        let target = focus.and_then(|name| self.position(&name));
        self.move_to(target.unwrap_or(0));
    }

    pub fn set_search(&mut self, pattern: &str) {
        if pattern.is_empty() {
            self.search = None;
            return;
        }
        self.search = Some(pattern.to_owned());
        let found = self
            .visible
            .iter()
            .position(|&i| matches_search(&self.snapshot.entries[i].name, pattern));
        if let Some(index) = found {
            self.move_to(index);
        }
    }

    pub fn repeat_search(&mut self, step: isize) -> Result<(), Error> {
        let pattern = match &self.search {
            Some(pattern) => pattern.clone(),
            None => return Ok(()),
        };
        let len = self.visible.len();
        let mut index = self.cursor.unwrap_or(0);
        for _ in 0..len {
            index = (index as isize + step).rem_euclid(len as isize) as usize;
            if matches_search(&self.snapshot.entries[self.visible[index]].name, &pattern) {
                self.move_to(index);
                return Ok(());
            }
        }
        Err(Error::NoMatch(pattern))
    }

    pub fn visible_names(&self) -> impl Iterator<Item = &OsStr> {
        self.visible
            .iter()
            .map(|&index| self.snapshot.entries[index].name.as_os_str())
    }

    pub fn matching(&self, pattern: &str) -> Result<Vec<&OsStr>, Error> {
        let names: Vec<&OsStr> = self
            .visible_names()
            .filter(|name| matches_glob(name, pattern))
            .collect();
        match names.is_empty() {
            true => Err(Error::NoMatch(pattern.to_owned())),
            false => Ok(names),
        }
    }

    fn position(&self, name: &OsStr) -> Option<usize> {
        self.visible
            .iter()
            .position(|&i| self.snapshot.entries[i].name == name)
    }
}
