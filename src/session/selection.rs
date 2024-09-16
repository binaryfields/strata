use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Selection {
    paths: BTreeSet<PathBuf>,
}

impl Selection {
    pub fn toggle(&mut self, dir: &Path, names: impl IntoIterator<Item = impl AsRef<Path>>) {
        for name in names {
            let path = dir.join(name);
            if !self.paths.remove(&path) {
                self.paths.insert(path);
            }
        }
    }

    pub fn insert_all(&mut self, dir: &Path, names: impl IntoIterator<Item = impl AsRef<Path>>) {
        self.paths
            .extend(names.into_iter().map(|name| dir.join(name)));
    }

    pub fn clear(&mut self) {
        self.paths.clear();
    }

    pub fn remove_all(&mut self, dir: &Path, names: impl IntoIterator<Item = impl AsRef<Path>>) {
        for name in names {
            self.paths.remove(&dir.join(name));
        }
    }

    pub fn prune_missing(&mut self) {
        self.paths.retain(|path| fs::symlink_metadata(path).is_ok());
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.paths.contains(path)
    }

    pub fn len(&self) -> usize {
        self.paths.len()
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.paths.iter().cloned().collect()
    }

    pub fn roots(&self) -> Vec<PathBuf> {
        let mut covered: HashMap<&Path, bool> = HashMap::new();
        self.paths
            .iter()
            .filter(|path| match path.parent() {
                Some(dir) => !*covered.entry(dir).or_insert_with(|| self.covers(dir)),
                None => true,
            })
            .cloned()
            .collect()
    }

    fn covers(&self, dir: &Path) -> bool {
        dir.ancestors()
            .take_while(|dir| !dir.is_symlink())
            .any(|dir| self.paths.contains(dir))
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }
}

pub struct Targets {
    pub paths: Vec<PathBuf>,
    pub scope: Scope,
}

impl fmt::Display for Targets {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match &self.scope {
            Scope::Selected => write!(f, "{} selected items", self.paths.len()),
            Scope::Entry(name) => write!(f, "'{}'", name.to_string_lossy()),
        }
    }
}

pub enum Scope {
    Selected,
    Entry(OsString),
}
