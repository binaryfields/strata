use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use super::state::{Cancelled, JobState};

pub const CHUNK_SIZE: usize = 1024 * 1024;

// ---- Measuring ----

pub fn size(path: &Path, ctx: &JobState) -> Result<u64, Cancelled> {
    ctx.check_cancelled()?;
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(_) => return Ok(0),
    };
    if meta.file_type().is_symlink() {
        return Ok(0);
    }
    if !meta.is_dir() {
        return Ok(meta.len());
    }
    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(_) => return Ok(0),
    };
    let mut total = 0;
    for entry in entries.flatten() {
        total += size(&entry.path(), ctx)?;
    }
    Ok(total)
}

// ---- Naming ----

pub fn next_available(dest: &Path) -> PathBuf {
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

pub fn copy(src: &Path, dest: &Path, buf: &mut [u8], ctx: &JobState) -> Result<(), Cancelled> {
    ctx.check_cancelled()?;
    let meta = match fs::symlink_metadata(src) {
        Ok(meta) => meta,
        Err(err) => {
            ctx.fail(src, err);
            return Ok(());
        }
    };
    if meta.file_type().is_symlink() {
        copy_link(src, dest, ctx);
        Ok(())
    } else if meta.is_dir() {
        copy_dir(src, dest, &meta, buf, ctx)
    } else {
        copy_file(src, dest, &meta, buf, ctx)
    }
}

fn copy_link(src: &Path, dest: &Path, ctx: &JobState) {
    if let Err(err) = fs::read_link(src).and_then(|target| symlink(&target, dest)) {
        ctx.fail(src, err);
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

fn copy_dir(
    src: &Path,
    dest: &Path,
    meta: &fs::Metadata,
    buf: &mut [u8],
    ctx: &JobState,
) -> Result<(), Cancelled> {
    if let Err(err) = fs::create_dir(dest) {
        ctx.fail(src, err);
        return Ok(());
    }
    match fs::read_dir(src) {
        Ok(entries) => {
            for entry in entries.flatten() {
                copy(&entry.path(), &dest.join(entry.file_name()), buf, ctx)?;
            }
        }
        Err(err) => ctx.fail(src, err),
    }
    let _ = fs::set_permissions(dest, meta.permissions());
    Ok(())
}

fn copy_file(
    src: &Path,
    dest: &Path,
    meta: &fs::Metadata,
    buf: &mut [u8],
    ctx: &JobState,
) -> Result<(), Cancelled> {
    let mut reader = match fs::File::open(src) {
        Ok(file) => file,
        Err(err) => {
            ctx.fail(src, err);
            return Ok(());
        }
    };
    let mut writer = match fs::File::create_new(dest) {
        Ok(file) => file,
        Err(err) => {
            ctx.fail(dest, err);
            return Ok(());
        }
    };
    loop {
        if ctx.is_cancelled() {
            drop(writer);
            let _ = fs::remove_file(dest);
            return Err(Cancelled);
        }
        let n = match reader.read(buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(err) => return discard_partial(dest, err, ctx),
        };
        if let Err(err) = writer.write_all(&buf[..n]) {
            return discard_partial(dest, err, ctx);
        }
        ctx.add_done_bytes(n as u64);
    }
    let _ = fs::set_permissions(dest, meta.permissions());
    Ok(())
}

fn discard_partial(dest: &Path, err: impl fmt::Display, ctx: &JobState) -> Result<(), Cancelled> {
    ctx.fail(dest, err);
    let _ = fs::remove_file(dest);
    Ok(())
}

// ---- Removing ----

pub fn remove(path: &Path, ctx: &JobState) {
    let removed = fs::symlink_metadata(path).and_then(|meta| {
        if meta.is_dir() {
            fs::remove_dir_all(path)
        } else {
            fs::remove_file(path)
        }
    });
    if let Err(err) = removed {
        ctx.fail(path, err);
    }
}
