use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::Path;

pub fn rename(dir: &Path, from: &OsStr, to: &str) -> Result<OsString, String> {
    if fs::symlink_metadata(dir.join(to)).is_ok() {
        return Err(format!("exists: {to}"));
    }
    match fs::rename(dir.join(from), dir.join(to)) {
        Ok(()) => Ok(to.into()),
        Err(err) => Err(format!("rename: {err}")),
    }
}

pub fn create(dir: &Path, text: &str) -> Result<Option<OsString>, String> {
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
        Err(err) => Err(format!("create: {err}")),
    }
}
