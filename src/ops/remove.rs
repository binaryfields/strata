use std::fs;
use std::path::Path;

use super::{Fault, Step};

pub fn trash(path: &Path) -> Result<(), Fault> {
    ::trash::delete(path).map_err(|err| Fault::at(path, err))
}

pub fn delete(path: &Path, step: Step) -> Result<(), Fault> {
    step(0)?;
    let failed = |err| Fault::at(path, err);
    if !fs::symlink_metadata(path).map_err(failed)?.is_dir() {
        return fs::remove_file(path).map_err(failed);
    }
    Fault::collect(fs::read_dir(path).map_err(failed)?, |entry| {
        delete(&entry.map_err(failed)?.path(), step)
    })?;
    fs::remove_dir(path).map_err(failed)
}
