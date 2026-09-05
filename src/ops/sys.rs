use std::ffi::{CStr, CString, OsStr};
use std::fs::{self, DirBuilder, File, FileTimes, OpenOptions, Permissions};
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

use rustix::fs::{
    fgetxattr, flistxattr, fsetxattr, openat, renameat_with, statat, unlinkat, AtFlags, Dir,
    FileType, Mode, OFlags, RenameFlags, XattrFlags, CWD,
};
use rustix::io::Errno;

use super::{Fault, Step};

const SET_BY_MACOS: &CStr = c"com.apple.provenance";

// ---- Renaming ----

pub fn rename_new(src: &Path, dest: &Path) -> io::Result<()> {
    let unsupported = [Errno::INVAL, Errno::NOSYS, Errno::NOTSUP, Errno::OPNOTSUPP];
    match renameat_with(CWD, src, CWD, dest, RenameFlags::NOREPLACE) {
        Err(err) if unsupported.contains(&err) => {
            if fs::symlink_metadata(dest).is_ok() {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            fs::rename(src, dest)
        }
        renamed => Ok(renamed?),
    }
}

// ---- Removing ----

pub fn remove(path: &Path, step: Step) -> Result<(), Fault> {
    let (parent, name) = match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => (parent, name),
        _ => return Err(Fault::at(path, "no file name")),
    };
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let failed = |err| Fault::at(path, io::Error::from(err));
    let parent = openat(CWD, parent, flags, Mode::empty()).map_err(failed)?;
    let name = CString::new(name.as_bytes()).map_err(|err| Fault::at(path, err))?;
    remove_at(parent.as_fd(), &name, step)
}

fn remove_at(parent: BorrowedFd, name: &CStr, step: Step) -> Result<(), Fault> {
    step(0)?;
    let failed = |err| {
        let name = Path::new(OsStr::from_bytes(name.to_bytes()));
        Fault::at(name, io::Error::from(err))
    };
    let stat = statat(parent, name, AtFlags::SYMLINK_NOFOLLOW).map_err(failed)?;
    if FileType::from_raw_mode(stat.st_mode) != FileType::Directory {
        return unlinkat(parent, name, AtFlags::empty()).map_err(failed);
    }
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let dir = openat(parent, name, flags, Mode::empty()).map_err(failed)?;
    let names = entry_names(dir.as_fd()).map_err(failed)?;
    Fault::collect(names, |name| remove_at(dir.as_fd(), &name, step))?;
    unlinkat(parent, name, AtFlags::REMOVEDIR).map_err(failed)
}

fn entry_names(dir: BorrowedFd) -> Result<Vec<CString>, Errno> {
    let mut names = Vec::new();
    for entry in Dir::read_from(dir)? {
        let name = entry?.file_name().to_owned();
        if name.as_c_str() != c"." && name.as_c_str() != c".." {
            names.push(name);
        }
    }
    Ok(names)
}

// ---- Creating ----

pub fn open(path: &Path) -> io::Result<File> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    Ok(openat(CWD, path, flags, Mode::empty())?.into())
}

pub fn create_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true).mode(0o600).open(path)
}

pub fn create_dir(path: &Path) -> io::Result<()> {
    DirBuilder::new().mode(0o700).create(path)
}

// ---- Cloning ----

#[cfg(target_os = "macos")]
pub fn clone_file(src: &File, dest: &Path) -> bool {
    use rustix::fs::{fclonefileat, CloneFlags};
    fclonefileat(src, CWD, dest, CloneFlags::NOOWNERCOPY).is_ok()
}

#[cfg(target_os = "linux")]
pub fn clone_file(_src: &File, _dest: &Path) -> bool {
    false
}

#[cfg(target_os = "macos")]
pub fn clone_data(_src: &File, _dest: &File) -> bool {
    false
}

#[cfg(target_os = "linux")]
pub fn clone_data(src: &File, dest: &File) -> bool {
    rustix::fs::ioctl_ficlone(dest, src).is_ok()
}

// ---- Attributes ----

pub fn copy_xattrs(src: &File, dest: &File) {
    let names = match read_xattr(|buf| flistxattr(src, buf)) {
        Ok(names) => names,
        Err(_) => return,
    };
    let names = names.split_inclusive(|&byte| byte == 0);
    for name in names.filter_map(|name| CStr::from_bytes_with_nul(name).ok()) {
        if name == SET_BY_MACOS {
            continue;
        }
        if let Ok(value) = read_xattr(|buf| fgetxattr(src, name, buf)) {
            let _ = fsetxattr(dest, name, &value, XattrFlags::empty());
        }
    }
}

fn read_xattr(read: impl Fn(&mut [u8]) -> Result<usize, Errno>) -> Result<Vec<u8>, Errno> {
    let mut buf = vec![0; read(&mut [])?];
    let len = match buf.is_empty() {
        true => 0,
        false => read(&mut buf)?,
    };
    buf.truncate(len);
    Ok(buf)
}

pub fn finish(dest: &File, meta: &fs::Metadata) {
    let _ = dest.set_permissions(Permissions::from_mode(meta.mode() & 0o1777));
    if let (Ok(accessed), Ok(modified)) = (meta.accessed(), meta.modified()) {
        let times = FileTimes::new().set_accessed(accessed);
        let _ = dest.set_times(times.set_modified(modified));
    }
}

// ---- Identity ----

pub fn same_disk(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    a.dev() == b.dev()
}

pub fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    same_disk(a, b) && a.ino() == b.ino()
}
