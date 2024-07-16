use std::fs;
use std::path::{Path, PathBuf};

use crate::dir::{self, DirSnapshot, EntryKind, FileEntry, LinkState, ListOptions};

const SNIFF_BYTES: usize = 8 * 1024;

#[derive(Default)]
pub struct Preview {
    pub path: PathBuf,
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

pub struct PreviewOptions {
    pub list: ListOptions,
    pub max_bytes: usize,
    pub tab_width: usize,
}

pub fn build(path: &Path, entry: &FileEntry, options: &PreviewOptions) -> Preview {
    let link = entry
        .is_symlink()
        .then(|| fs::read_link(path).ok())
        .flatten();
    let body = match entry.kind {
        EntryKind::Dir => match DirSnapshot::read(path, &options.list) {
            Ok(snapshot) => Body::Dir(snapshot),
            Err(err) => Body::Error(err.to_string()),
        },
        _ if entry.link == LinkState::Broken => Body::Error("dangling symlink".into()),
        EntryKind::File => match dir::read_prefix(path, options.max_bytes) {
            Ok((bytes, size)) => Body::File(read_content(&bytes, size, options.tab_width)),
            Err(err) => Body::Error(err.to_string()),
        },
    };
    Preview {
        path: path.to_path_buf(),
        link,
        body,
    }
}

fn read_content(bytes: &[u8], file_size: u64, tab_width: usize) -> FileContent {
    let sniff = &bytes[..bytes.len().min(SNIFF_BYTES)];
    if sniff.contains(&0) {
        return FileContent::Binary { size: file_size };
    }
    let text = String::from_utf8_lossy(bytes);
    FileContent::Text(text.lines().map(|l| expand_tabs(l, tab_width)).collect())
}

fn expand_tabs(line: &str, tab_width: usize) -> String {
    if !line.contains('\t') {
        return line.to_owned();
    }
    let mut out = String::new();
    let mut col = 0;
    for c in line.chars() {
        if c == '\t' {
            let spaces = tab_width - (col % tab_width);
            out.extend(std::iter::repeat_n(' ', spaces));
            col += spaces;
        } else {
            out.push(c);
            col += 1;
        }
    }
    out
}
