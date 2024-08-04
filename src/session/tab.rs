use std::collections::HashMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use super::listing::Listing;
use crate::error::Error;
use crate::files::{DirSnapshot, FileEntry, ListOptions};

pub struct Tab {
    prev: Option<PathBuf>,
    parent: Option<DirSnapshot>,
    last_cursor: HashMap<PathBuf, OsString>,
    options: ListOptions,
    listing: Listing,
}

impl Tab {
    pub fn new(cwd: PathBuf, options: ListOptions) -> io::Result<Tab> {
        let snapshot = DirSnapshot::read(&cwd, &options)?;
        let mut tab = Tab {
            prev: None,
            parent: None,
            last_cursor: HashMap::new(),
            options,
            listing: Listing::new(snapshot),
        };
        tab.commit();
        Ok(tab)
    }

    pub fn parent(&self) -> Option<&[FileEntry]> {
        self.parent.as_ref().map(|parent| parent.entries.as_slice())
    }

    pub fn listing(&self) -> &Listing {
        &self.listing
    }

    pub fn listing_mut(&mut self) -> &mut Listing {
        &mut self.listing
    }

    pub fn cwd(&self) -> &Path {
        self.listing.path()
    }

    pub fn generation(&self) -> u64 {
        self.listing.generation()
    }

    pub fn cursor_path(&self) -> Option<PathBuf> {
        self.listing
            .cursor_entry()
            .map(|entry| self.cwd().join(&entry.name))
    }

    pub fn parent_cursor(&self) -> Option<usize> {
        let parent = &self.parent.as_ref()?.entries;
        let name = self.cwd().file_name()?;
        parent.iter().position(|entry| entry.name == name)
    }

    pub fn enter(&mut self, path: PathBuf, focus: Option<OsString>) -> Result<(), Error> {
        let leaving = self.listing.cursor_entry().map(|entry| entry.name.clone());
        let snapshot = self.read(&path)?;
        if let Some(name) = leaving {
            self.last_cursor.insert(self.cwd().to_path_buf(), name);
        }
        let cwd_changed = snapshot.path != self.cwd();
        if cwd_changed {
            self.prev = Some(self.cwd().to_path_buf());
        }
        let focus = focus.or_else(|| self.last_cursor.get(&snapshot.path).cloned());
        match cwd_changed {
            true => self.listing.enter(snapshot, focus.as_deref()),
            false => self.listing.reload(snapshot, focus.as_deref()),
        }
        self.commit();
        Ok(())
    }

    pub fn back(&mut self) -> Result<(), Error> {
        match self.prev.clone() {
            Some(prev) => self.enter(prev, None),
            None => Ok(()),
        }
    }

    pub fn reload(&mut self, focus: Option<OsString>) -> Result<(), Error> {
        self.enter(self.cwd().to_path_buf(), focus)
    }

    pub fn set_options(&mut self, options: ListOptions) -> Result<(), Error> {
        self.options = options;
        self.reload(None)
    }

    fn read(&self, path: &Path) -> Result<DirSnapshot, Error> {
        match DirSnapshot::read(path, &self.options) {
            Ok(snapshot) => Ok(snapshot),
            Err(err) => Err(Error::CannotOpen {
                path: path.to_path_buf(),
                error: err.to_string(),
            }),
        }
    }

    fn commit(&mut self) {
        self.parent = self
            .cwd()
            .parent()
            .and_then(|p| DirSnapshot::read(p, &self.options).ok());
    }
}
