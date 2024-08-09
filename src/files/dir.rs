use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::{EntryKind, FileEntry, Sort};

const CHILD_COUNT_LIMIT: usize = 1000;

static GENERATION: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
pub struct DirSnapshot {
    pub path: PathBuf,
    pub entries: Vec<FileEntry>,
    pub generation: u64,
}

impl DirSnapshot {
    pub fn read(path: &Path, options: &ListOptions) -> io::Result<DirSnapshot> {
        let entries = fs::read_dir(path)?
            .flatten()
            .filter(|entry| options.show_hidden || !is_hidden(&entry.file_name()))
            .filter_map(|entry| FileEntry::read(&entry))
            .collect();
        Ok(DirSnapshot {
            path: path.to_path_buf(),
            entries: options.sort.arrange(entries),
            generation: next_generation(),
        })
    }

    pub fn count_children(&mut self, show_hidden: bool) {
        if self.entries.len() > CHILD_COUNT_LIMIT {
            return;
        }
        for entry in &mut self.entries {
            if entry.stat.kind == EntryKind::Dir {
                entry.child_count = count_children(&self.path.join(&entry.name), show_hidden);
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListOptions {
    pub show_hidden: bool,
    pub sort: Sort,
}

fn count_children(path: &Path, show_hidden: bool) -> Option<u64> {
    let dir = fs::read_dir(path).ok()?;
    let count = dir
        .flatten()
        .filter(|entry| show_hidden || !is_hidden(&entry.file_name()))
        .count();
    Some(count as u64)
}

fn next_generation() -> u64 {
    GENERATION.fetch_add(1, Ordering::Relaxed) + 1
}

fn is_hidden(name: &OsStr) -> bool {
    name.as_encoded_bytes().first() == Some(&b'.')
}
