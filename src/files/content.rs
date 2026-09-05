use std::fs;
use std::io::{self, Read};
use std::path::Path;

use super::PreviewOptions;
use crate::md;
use crate::text::display_width;

const SNIFF_BYTES: usize = 8 * 1024;

pub enum FileContent {
    Text(Vec<String>),
    Markdown(md::Doc),
    Binary { size: u64 },
}

impl FileContent {
    pub fn read(path: &Path, options: &PreviewOptions) -> io::Result<FileContent> {
        let (bytes, size) = read_head(path, options.max_bytes)?;
        if has_nul(&bytes) {
            return Ok(FileContent::Binary { size });
        }
        let text = String::from_utf8_lossy(&bytes);
        if options.markdown && is_markdown(path) {
            return Ok(FileContent::Markdown(md::parse(&text)));
        }
        let lines = text.lines().map(|l| expand_tabs(l, options.tab_width));
        Ok(FileContent::Text(lines.collect()))
    }
}

fn is_markdown(path: &Path) -> bool {
    let lossy = path.to_string_lossy().to_lowercase();
    lossy.ends_with(".md") || lossy.ends_with(".markdown")
}

fn expand_tabs(line: &str, tab_width: usize) -> String {
    if !line.contains('\t') {
        return line.to_owned();
    }
    let mut out = String::new();
    let mut col = 0;
    for (i, part) in line.split('\t').enumerate() {
        if i > 0 {
            let spaces = tab_width - (col % tab_width);
            out.extend(std::iter::repeat_n(' ', spaces));
            col += spaces;
        }
        out.push_str(part);
        col += display_width(part);
    }
    out
}

pub fn is_binary(path: &Path) -> io::Result<bool> {
    let (head, _) = read_head(path, SNIFF_BYTES)?;
    Ok(has_nul(&head))
}

fn read_head(path: &Path, max_bytes: usize) -> io::Result<(Vec<u8>, u64)> {
    let meta = fs::metadata(path).map_err(|err| match path.is_symlink() {
        true => io::Error::new(err.kind(), "dangling symlink"),
        false => err,
    })?;
    if !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a regular file",
        ));
    }
    let file = fs::File::open(path)?;
    let mut head = Vec::new();
    file.take(max_bytes as u64).read_to_end(&mut head)?;
    Ok((head, meta.len()))
}

fn has_nul(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(SNIFF_BYTES)].contains(&0)
}
