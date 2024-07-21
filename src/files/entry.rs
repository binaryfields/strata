use std::ffi::OsString;
use std::fs;
use std::time::SystemTime;

const FILE_TYPE: u32 = 0o170000;

const REGULAR_FILE: u32 = 0o100000;

const EXECUTE: u32 = 0o111;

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
    pub fn read(entry: &fs::DirEntry) -> Option<FileEntry> {
        let is_symlink = entry.file_type().ok()?.is_symlink();
        let (meta, link) = match is_symlink.then(|| fs::metadata(entry.path())) {
            None => (entry.metadata().ok(), LinkState::None),
            Some(Ok(meta)) => (Some(meta), LinkState::Working),
            Some(Err(_)) => (entry.metadata().ok(), LinkState::Broken),
        };
        let meta = meta.as_ref();
        Some(FileEntry {
            name: entry.file_name(),
            kind: match meta.is_some_and(fs::Metadata::is_dir) {
                true => EntryKind::Dir,
                false => EntryKind::File,
            },
            link,
            size: meta.map_or(0, fs::Metadata::len),
            mtime: meta.and_then(|meta| meta.modified().ok()),
            mode: meta.map_or(0, mode_bits),
        })
    }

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

#[cfg(unix)]
fn mode_bits(meta: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode()
}

#[cfg(not(unix))]
fn mode_bits(_meta: &fs::Metadata) -> u32 {
    0
}
