use std::cmp::Ordering;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub const PREVIEW_CAP: usize = 64 * 1024;

const FILE_TYPE: u32 = 0o170000;
const REGULAR_FILE: u32 = 0o100000;
const EXECUTE: u32 = 0o111;

#[derive(Default)]
pub struct DirSnapshot {
    pub path: PathBuf,
    pub entries: Vec<FileEntry>,
}

impl DirSnapshot {
    pub fn read(path: &Path) -> io::Result<DirSnapshot> {
        let mut entries: Vec<FileEntry> = fs::read_dir(path)?
            .flatten()
            .filter_map(|entry| file_entry(&entry))
            .collect();
        entries.sort_by(entry_cmp);
        Ok(DirSnapshot {
            path: path.to_path_buf(),
            entries,
        })
    }
}

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub name: OsString,
    pub kind: EntryKind,
    pub link: LinkState,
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

fn file_entry(entry: &fs::DirEntry) -> Option<FileEntry> {
    let name = entry.file_name();
    if is_hidden(&name) {
        return None;
    }
    let is_symlink = entry.file_type().ok()?.is_symlink();
    let (kind, link, mode) = stat_entry(&entry.path(), is_symlink);
    Some(FileEntry {
        name,
        kind,
        link,
        mode,
    })
}

fn entry_cmp(a: &FileEntry, b: &FileEntry) -> Ordering {
    let rank = |e: &FileEntry| (e.kind != EntryKind::Dir) as u8;
    rank(a)
        .cmp(&rank(b))
        .then_with(|| {
            a.name
                .to_string_lossy()
                .to_lowercase()
                .cmp(&b.name.to_string_lossy().to_lowercase())
        })
        .then_with(|| a.name.as_encoded_bytes().cmp(b.name.as_encoded_bytes()))
}

fn is_hidden(name: &OsStr) -> bool {
    name.as_encoded_bytes().first() == Some(&b'.')
}

fn stat_entry(path: &Path, is_symlink: bool) -> (EntryKind, LinkState, u32) {
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(_) if is_symlink => return (EntryKind::File, LinkState::Broken, 0),
        Err(_) => return (EntryKind::File, LinkState::None, 0),
    };
    let link = match is_symlink {
        true => LinkState::Working,
        false => LinkState::None,
    };
    let kind = match meta.is_dir() {
        true => EntryKind::Dir,
        false => EntryKind::File,
    };
    (kind, link, mode_bits(&meta))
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
