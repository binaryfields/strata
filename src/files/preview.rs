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
        EntryKind::File => match FileContent::read(path, options) {
            Ok(content) => Body::File(content),
            Err(err) => Body::Error(err.to_string()),
        },
    };
    Preview {
        path: path.to_path_buf(),
        link,
        body,
    }
}
