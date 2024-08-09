use std::cmp::Ordering;
use std::ffi::OsStr;
use std::path::Path;

use serde::Deserialize;

use super::{EntryKind, FileEntry};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sort {
    pub by: SortKey,
    pub reverse: bool,
    pub dirs_first: bool,
}

impl Sort {
    pub fn arrange(&self, entries: Vec<FileEntry>) -> Vec<FileEntry> {
        let mut keyed: Vec<(OrderKey, FileEntry)> = entries
            .into_iter()
            .map(|entry| (OrderKey::new(&entry, self.by), entry))
            .collect();
        keyed.sort_by(|a, b| self.compare(a, b));
        keyed.into_iter().map(|(_, entry)| entry).collect()
    }

    fn compare(
        &self,
        (ak, a): &(OrderKey, FileEntry),
        (bk, b): &(OrderKey, FileEntry),
    ) -> Ordering {
        if self.dirs_first {
            let rank = |e: &FileEntry| (e.stat.kind != EntryKind::Dir) as u8;
            let grouped = rank(a).cmp(&rank(b));
            if grouped != Ordering::Equal {
                return grouped;
            }
        }
        let keyed = match self.by {
            SortKey::Name => Ordering::Equal,
            SortKey::Size => a.stat.size.cmp(&b.stat.size),
            SortKey::Mtime => a.stat.mtime.cmp(&b.stat.mtime),
            SortKey::Ext => ak.extension.cmp(&bk.extension),
        };
        let keyed = keyed
            .then_with(|| natural_cmp(&ak.name, &bk.name))
            .then_with(|| a.name.as_encoded_bytes().cmp(b.name.as_encoded_bytes()));
        match self.reverse {
            true => keyed.reverse(),
            false => keyed,
        }
    }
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
#[serde(try_from = "String")]
pub enum SortKey {
    #[default]
    Name,
    Size,
    Mtime,
    Ext,
}

impl SortKey {
    pub const ALL: [SortKey; 4] = [SortKey::Name, SortKey::Size, SortKey::Mtime, SortKey::Ext];

    pub fn from_label(label: &str) -> Option<SortKey> {
        SortKey::ALL.into_iter().find(|key| key.label() == label)
    }

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Name => "name",
            SortKey::Size => "size",
            SortKey::Mtime => "mtime",
            SortKey::Ext => "ext",
        }
    }

    pub fn next(self) -> SortKey {
        SortKey::ALL[(self as usize + 1) % SortKey::ALL.len()]
    }
}

impl TryFrom<String> for SortKey {
    type Error = String;

    fn try_from(label: String) -> Result<SortKey, String> {
        SortKey::from_label(&label).ok_or_else(|| {
            let expected: Vec<String> = SortKey::ALL
                .iter()
                .map(|key| format!("`{}`", key.label()))
                .collect();
            format!(
                "unknown variant `{label}`, expected one of {}",
                expected.join(", ")
            )
        })
    }
}

struct OrderKey {
    name: String,
    extension: String,
}

impl OrderKey {
    fn new(entry: &FileEntry, by: SortKey) -> OrderKey {
        OrderKey {
            name: entry.name.to_string_lossy().to_lowercase(),
            extension: match by {
                SortKey::Ext => extension(&entry.name),
                _ => String::new(),
            },
        }
    }
}

fn extension(name: &OsStr) -> String {
    Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    loop {
        match (ab.get(i), bb.get(j)) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let ie = digit_run_end(ab, i);
                let je = digit_run_end(bb, j);
                let ord = digit_run_cmp(&a[i..ie], &b[j..je]);
                if ord != Ordering::Equal {
                    return ord;
                }
                i = ie;
                j = je;
            }
            (Some(x), Some(y)) => {
                let ord = x.cmp(y);
                if ord != Ordering::Equal {
                    return ord;
                }
                i += 1;
                j += 1;
            }
        }
    }
}

fn digit_run_end(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while bytes.get(end).is_some_and(u8::is_ascii_digit) {
        end += 1;
    }
    end
}

fn digit_run_cmp(a: &str, b: &str) -> Ordering {
    let at = a.trim_start_matches('0');
    let bt = b.trim_start_matches('0');
    at.len()
        .cmp(&bt.len())
        .then_with(|| at.cmp(bt))
        .then_with(|| a.len().cmp(&b.len()))
}
