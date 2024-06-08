use std::fs;
use std::path::{Path, PathBuf};

use crate::dir::{self, DirSnapshot, EntryKind, FileEntry, LinkState};

pub const TAB_WIDTH: usize = 4;

const SNIFF_BYTES: usize = 8 * 1024;

#[derive(Default)]
pub struct Preview {
    pub link: Option<PathBuf>,
    pub body: Body,
}

#[derive(Default)]
pub enum Body {
    #[default]
    None,
    Dir(DirSnapshot),
    File(FileContent),
    Error(String),
}

pub enum FileContent {
    Text(Vec<String>),
    Binary { size: u64 },
}

pub fn build(path: &Path, entry: &FileEntry) -> Preview {
    let link = entry
        .is_symlink()
        .then(|| fs::read_link(path).ok())
        .flatten();
    let body = match entry.kind {
        EntryKind::Dir => match DirSnapshot::read(path) {
            Ok(snapshot) => Body::Dir(snapshot),
            Err(err) => Body::Error(err.to_string()),
        },
        _ if entry.link == LinkState::Broken => Body::Error("dangling symlink".into()),
        EntryKind::File => match dir::read_prefix(path, dir::PREVIEW_CAP) {
            Ok((bytes, size)) => Body::File(read_content(&bytes, size)),
            Err(err) => Body::Error(err.to_string()),
        },
    };
    Preview { link, body }
}

fn read_content(bytes: &[u8], file_size: u64) -> FileContent {
    let sniff = &bytes[..bytes.len().min(SNIFF_BYTES)];
    if sniff.contains(&0) {
        return FileContent::Binary { size: file_size };
    }
    let text = String::from_utf8_lossy(bytes);
    FileContent::Text(text.lines().map(expand_tabs).collect())
}

fn expand_tabs(line: &str) -> String {
    if !line.contains('\t') {
        return line.to_owned();
    }
    let mut out = String::new();
    let mut col = 0;
    for c in line.chars() {
        if c == '\t' {
            let spaces = TAB_WIDTH - (col % TAB_WIDTH);
            out.extend(std::iter::repeat_n(' ', spaces));
            col += spaces;
        } else {
            out.push(c);
            col += 1;
        }
    }
    out
}
