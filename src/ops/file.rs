use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use super::sys;
use crate::error::Error;

pub fn rename(dir: &Path, from: &OsStr, to: &str) -> Result<OsString, Error> {
    let (src, dest) = (dir.join(from), dir.join(to));
    let renamed = match sys::rename_new(&src, &dest) {
        Err(err) if err.kind() == ErrorKind::AlreadyExists => {
            if !only_case_differs(&src, &dest) {
                return Err(Error::NameTaken(to.to_owned()));
            }
            fs::rename(&src, &dest)
        }
        renamed => renamed,
    };
    match renamed {
        Ok(()) => Ok(to.into()),
        Err(err) => Err(Error::Failed {
            action: "rename",
            error: err.to_string(),
        }),
    }
}

fn only_case_differs(a: &Path, b: &Path) -> bool {
    let lowered = |path: &Path| path.to_string_lossy().to_lowercase();
    match (fs::symlink_metadata(a), fs::symlink_metadata(b)) {
        (Ok(meta_a), Ok(meta_b)) => lowered(a) == lowered(b) && sys::same_file(&meta_a, &meta_b),
        _ => false,
    }
}

pub fn create(dir: &Path, text: &str) -> Result<Option<OsString>, Error> {
    let path = dir.join(text);
    let made = if text.ends_with('/') {
        fs::create_dir_all(&path)
    } else {
        path.parent()
            .map(fs::create_dir_all)
            .unwrap_or(Ok(()))
            .and_then(|()| fs::File::create_new(&path).map(|_| ()))
    };
    match made {
        Ok(()) => Ok(Path::new(text.trim_end_matches('/'))
            .components()
            .next()
            .map(|component| component.as_os_str().to_os_string())),
        Err(err) => Err(Error::Failed {
            action: "create",
            error: err.to_string(),
        }),
    }
}
