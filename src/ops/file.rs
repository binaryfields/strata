use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;

use crate::error::Error;

pub fn rename(dir: &Path, from: &OsStr, to: &str) -> Result<OsString, Error> {
    if fs::symlink_metadata(dir.join(to)).is_ok() {
        return Err(Error::NameTaken(to.to_owned()));
    }
    match fs::rename(dir.join(from), dir.join(to)) {
        Ok(()) => Ok(to.into()),
        Err(err) => Err(Error::Failed {
            action: "rename",
            error: err.to_string(),
        }),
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
