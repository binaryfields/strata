use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::jobs::{Action, JobRequest};

pub struct Clipboard {
    paths: BTreeSet<PathBuf>,
    cut: bool,
}

impl Clipboard {
    pub fn new(paths: Vec<PathBuf>, cut: bool) -> Clipboard {
        Clipboard {
            paths: paths.into_iter().collect(),
            cut,
        }
    }

    pub fn is_cut(&self) -> bool {
        self.cut
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.paths.contains(path)
    }

    pub fn len(&self) -> usize {
        self.paths.len()
    }

    pub fn request(&self, into: PathBuf) -> JobRequest {
        JobRequest {
            action: match self.cut {
                true => Action::Move { into },
                false => Action::Copy { into },
            },
            sources: self.paths.iter().cloned().collect(),
        }
    }
}
