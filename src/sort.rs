use std::cmp::Ordering;
use std::ffi::OsStr;
use std::path::Path;

use serde::Deserialize;

use crate::dir::{EntryKind, FileEntry};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sort {
    pub by: SortKey,
    pub reverse: bool,
    pub dirs_first: bool,
}

impl Default for Sort {
    fn default() -> Sort {
        Sort {
            by: SortKey::Name,
            reverse: false,
            dirs_first: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortKey {
    #[default]
    Name,
    Size,
    Mtime,
    Ext,
}

pub fn entry_cmp(a: &FileEntry, b: &FileEntry, sort: &Sort) -> Ordering {
    if sort.dirs_first {
        let rank = |e: &FileEntry| (e.kind != EntryKind::Dir) as u8;
        let grouped = rank(a).cmp(&rank(b));
        if grouped != Ordering::Equal {
            return grouped;
        }
    }
    let keyed = match sort.by {
        SortKey::Name => Ordering::Equal,
        SortKey::Size => a.size.cmp(&b.size),
        SortKey::Mtime => a.mtime.cmp(&b.mtime),
        SortKey::Ext => extension(&a.name).cmp(&extension(&b.name)),
    };
    let keyed = keyed.then_with(|| by_name(a, b));
    if sort.reverse {
        keyed.reverse()
    } else {
        keyed
    }
}

fn extension(name: &OsStr) -> String {
    Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn by_name(a: &FileEntry, b: &FileEntry) -> Ordering {
    a.name
        .to_string_lossy()
        .to_lowercase()
        .cmp(&b.name.to_string_lossy().to_lowercase())
        .then_with(|| a.name.as_encoded_bytes().cmp(b.name.as_encoded_bytes()))
}
