use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use super::{delete, sys, Fault, Step};

const CHUNK_SIZE: usize = 1024 * 1024;

// ---- Transfer ----

pub fn copy(src: &Path, into: &Path, step: Step) -> Result<(), Fault> {
    copy_tree(src, &destination(src, into)?, step)
}

pub fn move_to(src: &Path, into: &Path, step: Step) -> Result<(), Fault> {
    loop {
        let dest = destination(src, into)?;
        match sys::rename_new(src, &dest) {
            Err(err) if err.kind() == ErrorKind::AlreadyExists => {}
            Err(err) if err.kind() == ErrorKind::CrossesDevices => {
                copy_tree(src, &dest, step)?;
                return delete(src, &mut |_| Ok(()));
            }
            renamed => return renamed.map_err(|err| Fault::at(src, err)),
        }
    }
}

// ---- Measuring ----

pub fn needs_copy(src: &Path, into: &Path) -> bool {
    match (fs::symlink_metadata(src), fs::metadata(into)) {
        (Ok(src), Ok(into)) => !sys::same_disk(&src, &into),
        _ => false,
    }
}

pub fn size(path: &Path, step: Step) -> Result<u64, Fault> {
    step(0)?;
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(_) => return Ok(0),
    };
    if meta.is_file() {
        return Ok(meta.len());
    }
    let entries = match fs::read_dir(path) {
        Ok(entries) if meta.is_dir() => entries,
        _ => return Ok(0),
    };
    let mut total = 0;
    for entry in entries.flatten() {
        total += size(&entry.path(), step)?;
    }
    Ok(total)
}

// ---- Destination ----

fn destination(src: &Path, into: &Path) -> Result<PathBuf, Fault> {
    let failed = |err| Fault::at(src, err);
    let name = match src.file_name() {
        Some(name) => name,
        None => return Err(Fault::at(src, "no file name")),
    };
    let real_into = into.canonicalize().map_err(failed)?;
    let real_dir = src.parent().unwrap_or(src).canonicalize().map_err(failed)?;
    if real_dir == real_into {
        return Err(Fault::at(src, "source and destination are the same"));
    }
    if fs::symlink_metadata(src).map_err(failed)?.is_dir()
        && real_into.starts_with(real_dir.join(name))
    {
        return Err(Fault::at(src, "destination is inside the source"));
    }
    Ok(next_available(&into.join(name)))
}

fn next_available(dest: &Path) -> PathBuf {
    if fs::symlink_metadata(dest).is_err() {
        return dest.to_path_buf();
    }
    for n in 1u32.. {
        let candidate = numbered(dest, n);
        if fs::symlink_metadata(&candidate).is_err() {
            return candidate;
        }
    }
    unreachable!("u32 counter exhausted");
}

fn numbered(dest: &Path, n: u32) -> PathBuf {
    let dir = dest.parent().unwrap_or(Path::new("")).to_path_buf();
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let split = name
        .char_indices()
        .skip(1)
        .find(|&(_, c)| c == '.')
        .map(|(i, _)| i)
        .unwrap_or(name.len());
    let (stem, ext) = name.split_at(split);
    dir.join(format!("{stem} ({n}){ext}"))
}

// ---- Copying ----

fn copy_tree(src: &Path, dest: &Path, step: Step) -> Result<(), Fault> {
    step(0)?;
    let failed = |err| Fault::at(src, err);
    let meta = fs::symlink_metadata(src).map_err(failed)?;
    if meta.is_symlink() {
        let target = fs::read_link(src).map_err(failed)?;
        symlink(&target, dest).map_err(failed)
    } else if meta.is_dir() {
        copy_dir(src, dest, &meta, step)
    } else if meta.is_file() {
        copy_file(src, dest, step)
    } else {
        Err(Fault::at(src, "not a regular file"))
    }
}

fn copy_dir(src: &Path, dest: &Path, meta: &fs::Metadata, step: Step) -> Result<(), Fault> {
    let failed = |err| Fault::at(src, err);
    let entries = fs::read_dir(src).map_err(failed)?;
    sys::create_dir(dest).map_err(failed)?;
    let copied = Fault::collect(entries, |entry| {
        let entry = entry.map_err(failed)?;
        copy_tree(&entry.path(), &dest.join(entry.file_name()), step)
    });
    if let (Ok(from), Ok(to)) = (sys::open(src), sys::open(dest)) {
        sys::copy_xattrs(&from, &to);
        sys::finish(&to, meta);
    }
    copied
}

fn copy_file(src: &Path, dest: &Path, step: Step) -> Result<(), Fault> {
    let failed = |err| Fault::at(src, err);
    let from = sys::open(src).map_err(failed)?;
    let meta = from.metadata().map_err(failed)?;
    if meta.len() >= CHUNK_SIZE as u64 && sys::clone_file(&from, dest) {
        return step(meta.len());
    }
    let to = sys::create_file(dest).map_err(|err| Fault::at(dest, err))?;
    sys::copy_xattrs(&from, &to);
    let copied = match sys::clone_data(&from, &to) {
        true => step(meta.len()),
        false => copy_bytes(&from, &to, dest, step),
    };
    match copied {
        Ok(()) => sys::finish(&to, &meta),
        Err(_) => drop(fs::remove_file(dest)),
    }
    copied
}

fn copy_bytes(mut from: &File, mut to: &File, dest: &Path, step: Step) -> Result<(), Fault> {
    let failed = |err| Fault::at(dest, err);
    let mut buf = vec![0u8; CHUNK_SIZE];
    loop {
        let n = from.read(&mut buf).map_err(failed)?;
        if n == 0 {
            return Ok(());
        }
        to.write_all(&buf[..n]).map_err(failed)?;
        step(n as u64)?;
    }
}

#[cfg(unix)]
fn symlink(target: &Path, dest: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, dest)
}

#[cfg(not(unix))]
fn symlink(_target: &Path, _dest: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "symlink copy unsupported here",
    ))
}
