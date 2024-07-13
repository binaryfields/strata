use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::sort::{entry_cmp, Sort};

const FILE_TYPE: u32 = 0o170000;
const REGULAR_FILE: u32 = 0o100000;
const EXECUTE: u32 = 0o111;

#[derive(Default)]
pub struct DirSnapshot {
    pub path: PathBuf,
    pub entries: Vec<FileEntry>,
}

impl DirSnapshot {
    pub fn read(path: &Path, options: &ListOptions) -> io::Result<DirSnapshot> {
        let mut keyed: Vec<(FileEntry, String)> = fs::read_dir(path)?
            .flatten()
            .filter_map(|entry| entry_with_sort_key(&entry, options))
            .collect();
        keyed.sort_by(|(a, ak), (b, bk)| entry_cmp(a, ak, b, bk, &options.sort));
        Ok(DirSnapshot {
            path: path.to_path_buf(),
            entries: keyed.into_iter().map(|(entry, _)| entry).collect(),
        })
    }
}

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub name: OsString,
    pub kind: EntryKind,
    pub link: LinkState,
    pub size: u64,
    pub mtime: Option<SystemTime>,
    pub mode: u32,
}

impl FileEntry {
    pub fn is_symlink(&self) -> bool {
        self.link != LinkState::None
    }

    pub fn is_executable(&self) -> bool {
        self.mode & FILE_TYPE == REGULAR_FILE && self.mode & EXECUTE != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    Dir,
    File,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkState {
    None,
    Working,
    Broken,
}

#[derive(Clone, Debug, Default)]
pub struct ListOptions {
    pub show_hidden: bool,
    pub sort: Sort,
}

fn entry_with_sort_key(entry: &fs::DirEntry, options: &ListOptions) -> Option<(FileEntry, String)> {
    let name = entry.file_name();
    if !options.show_hidden && is_hidden(&name) {
        return None;
    }
    let is_symlink = entry.file_type().ok()?.is_symlink();
    let (kind, link, size, mtime, mode) = stat_entry(entry, is_symlink);
    let key = name.to_string_lossy().to_lowercase();
    Some((
        FileEntry {
            name,
            kind,
            link,
            size,
            mtime,
            mode,
        },
        key,
    ))
}

fn is_hidden(name: &OsStr) -> bool {
    name.as_encoded_bytes().first() == Some(&b'.')
}

fn stat_entry(
    entry: &fs::DirEntry,
    is_symlink: bool,
) -> (EntryKind, LinkState, u64, Option<SystemTime>, u32) {
    let (meta, link) = match is_symlink {
        true => (fs::metadata(entry.path()), LinkState::Working),
        false => (entry.metadata(), LinkState::None),
    };
    let meta = match (meta, link) {
        (Ok(meta), _) => meta,
        (Err(_), LinkState::Working) => return (EntryKind::File, LinkState::Broken, 0, None, 0),
        (Err(_), link) => return (EntryKind::File, link, 0, None, 0),
    };
    let kind = match meta.is_dir() {
        true => EntryKind::Dir,
        false => EntryKind::File,
    };
    (
        kind,
        link,
        meta.len(),
        meta.modified().ok(),
        mode_bits(&meta),
    )
}

#[cfg(unix)]
fn mode_bits(meta: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode()
}

#[cfg(not(unix))]
fn mode_bits(_meta: &fs::Metadata) -> u32 {
    0
}

pub fn read_prefix(path: &Path, max_bytes: usize) -> io::Result<(Vec<u8>, u64)> {
    let meta = fs::metadata(path)?;
    if !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a regular file",
        ));
    }
    let file = fs::File::open(path)?;
    let mut head = Vec::new();
    file.take(max_bytes as u64).read_to_end(&mut head)?;
    Ok((head, meta.len()))
}
