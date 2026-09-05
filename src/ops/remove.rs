use std::fs;
use std::path::{Path, PathBuf};

use super::{sys, Fault, Step};

pub fn delete(path: &Path, step: Step) -> Result<(), Fault> {
    sys::remove(path, step)
}

pub fn trash(paths: &[PathBuf], step: Step) -> Vec<Result<(), Fault>> {
    let found = |path: &PathBuf| match fs::symlink_metadata(path) {
        Ok(_) => Ok(()),
        Err(err) => Err(Fault::at(path, err)),
    };
    let present: Vec<_> = paths.iter().filter(|path| found(path).is_ok()).collect();
    let mut results: Vec<_> = paths.iter().map(found).collect();
    if present.is_empty() || ::trash::delete_all(&present).is_ok() {
        return results;
    }
    for (path, result) in paths.iter().zip(&mut results) {
        if result.is_ok() && found(path).is_ok() {
            *result =
                step(0).and_then(|()| ::trash::delete(path).map_err(|err| Fault::at(path, err)));
        }
    }
    results
}
