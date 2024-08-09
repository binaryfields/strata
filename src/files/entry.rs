use std::ffi::OsString;
use std::fs;
use std::time::SystemTime;

const FILE_TYPE: u32 = 0o170000;

const REGULAR_FILE: u32 = 0o100000;

const EXECUTE: u32 = 0o111;

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub name: OsString,
    pub stat: Stat,
    pub link: LinkState,
    pub child_count: Option<u64>,
}

impl FileEntry {
    pub fn read(entry: &fs::DirEntry) -> Option<FileEntry> {
        let is_symlink = entry.file_type().ok()?.is_symlink();
        let (meta, link) = match is_symlink.then(|| fs::metadata(entry.path())) {
            None => (entry.metadata(), LinkState::None),
            Some(Ok(meta)) => (Ok(meta), LinkState::Working),
            Some(Err(_)) => (entry.metadata(), LinkState::Broken),
        };
        Some(FileEntry {
            name: entry.file_name(),
            stat: meta.map_or_else(|_| Stat::unknown(), |meta| Stat::new(&meta)),
            link,
            child_count: None,
        })
    }

    pub fn is_symlink(&self) -> bool {
        self.link != LinkState::None
    }

    pub fn is_executable(&self) -> bool {
        self.stat.mode & FILE_TYPE == REGULAR_FILE && self.stat.mode & EXECUTE != 0
    }
}

#[derive(Clone, Debug)]
pub struct Stat {
    pub kind: EntryKind,
    pub size: u64,
    pub mtime: Option<SystemTime>,
    pub uid: u32,
    pub gid: u32,
    pub mode: u32,
}

impl Stat {
    fn new(meta: &fs::Metadata) -> Stat {
        let (mode, uid, gid) = unix_meta(meta);
        Stat {
            kind: match meta.is_dir() {
                true => EntryKind::Dir,
                false => EntryKind::File,
            },
            size: meta.len(),
            mtime: meta.modified().ok(),
            uid,
            gid,
            mode,
        }
    }

    fn unknown() -> Stat {
        Stat {
            kind: EntryKind::File,
            size: 0,
            mtime: None,
            uid: 0,
            gid: 0,
            mode: 0,
        }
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

pub struct Ownership {
    pub user: String,
    pub group: String,
}

impl Ownership {
    #[cfg(unix)]
    pub fn lookup(uid: u32, gid: u32) -> Ownership {
        let user = uzers::get_user_by_uid(uid)
            .map(|user| user.name().to_string_lossy().into_owned())
            .unwrap_or_else(|| uid.to_string());
        let group = uzers::get_group_by_gid(gid)
            .map(|group| group.name().to_string_lossy().into_owned())
            .unwrap_or_else(|| gid.to_string());
        Ownership { user, group }
    }

    #[cfg(not(unix))]
    pub fn lookup(uid: u32, gid: u32) -> Ownership {
        Ownership {
            user: uid.to_string(),
            group: gid.to_string(),
        }
    }
}

#[cfg(unix)]
fn unix_meta(meta: &fs::Metadata) -> (u32, u32, u32) {
    use std::os::unix::fs::MetadataExt;
    (meta.mode(), meta.uid(), meta.gid())
}

#[cfg(not(unix))]
fn unix_meta(_meta: &fs::Metadata) -> (u32, u32, u32) {
    (0, 0, 0)
}
