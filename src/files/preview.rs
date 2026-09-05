use std::fs;
use std::path::{Path, PathBuf};

use super::dir::DirSnapshot;
use super::{EntryKind, FileContent, FileEntry, ListOptions};

#[derive(Default)]
pub struct Preview {
    pub path: PathBuf,
    pub link: Option<PathBuf>,
    pub body: Body,
}

impl Preview {
    pub fn read(path: PathBuf, entry: &FileEntry, options: &PreviewOptions) -> Preview {
        let link = entry
            .is_symlink()
            .then(|| fs::read_link(&path).ok())
            .flatten();
        let body = read_body(&path, entry, options);
        Preview { path, link, body }
    }
}

#[derive(Default)]
pub enum Body {
    #[default]
    None,
    Dir(DirSnapshot),
    File(FileContent),
    Error(String),
}

pub struct PreviewOptions {
    pub list: ListOptions,
    pub max_bytes: usize,
    pub tab_width: usize,
    pub markdown: bool,
}

fn read_body(path: &Path, entry: &FileEntry, options: &PreviewOptions) -> Body {
    match entry.stat.kind {
        EntryKind::Dir => match DirSnapshot::read(path, &options.list) {
            Ok(mut snapshot) => {
                snapshot.count_children(options.list.show_hidden);
                Body::Dir(snapshot)
            }
            Err(err) => Body::Error(err.to_string()),
        },
        EntryKind::File => match FileContent::read(path, options) {
            Ok(content) => Body::File(content),
            Err(err) => Body::Error(err.to_string()),
        },
    }
}
