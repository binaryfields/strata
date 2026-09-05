use std::fs::{self, File, FileTimes};
use std::io;
use std::path::Path;

use super::{Fault, Step};

// ---- Renaming ----

pub fn rename_new(src: &Path, dest: &Path) -> io::Result<()> {
    if fs::symlink_metadata(dest).is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(src, dest)
}

// ---- Removing ----

pub fn remove(path: &Path, step: Step) -> Result<(), Fault> {
    step(0)?;
    let failed = |err| Fault::at(path, err);
    if !fs::symlink_metadata(path).map_err(failed)?.is_dir() {
        return fs::remove_file(path).map_err(failed);
    }
    Fault::collect(fs::read_dir(path).map_err(failed)?, |entry| {
        remove(&entry.map_err(failed)?.path(), step)
    })?;
    fs::remove_dir(path).map_err(failed)
}

// ---- Creating ----

pub fn open(path: &Path) -> io::Result<File> {
    File::open(path)
}

pub fn create_file(path: &Path) -> io::Result<File> {
    File::create_new(path)
}

pub fn create_dir(path: &Path) -> io::Result<()> {
    fs::create_dir(path)
}

// ---- Cloning ----

pub fn clone_file(_src: &File, _dest: &Path) -> bool {
    false
}

pub fn clone_data(_src: &File, _dest: &File) -> bool {
    false
}

// ---- Attributes ----

pub fn copy_xattrs(_src: &File, _dest: &File) {}

pub fn finish(dest: &File, meta: &fs::Metadata) {
    if let Ok(modified) = meta.modified() {
        let _ = dest.set_times(FileTimes::new().set_modified(modified));
    }
    let _ = dest.set_permissions(meta.permissions());
}

// ---- Identity ----

pub fn same_disk(_a: &fs::Metadata, _b: &fs::Metadata) -> bool {
    true
}

pub fn same_file(_a: &fs::Metadata, _b: &fs::Metadata) -> bool {
    false
}
