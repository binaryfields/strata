use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{FileEntry, Sort};

#[derive(Default)]
pub struct DirSnapshot {
    pub path: PathBuf,
    pub entries: Vec<FileEntry>,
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
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct ListOptions {
    pub show_hidden: bool,
    pub sort: Sort,
}

fn is_hidden(name: &OsStr) -> bool {
    name.as_encoded_bytes().first() == Some(&b'.')
}
