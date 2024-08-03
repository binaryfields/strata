use std::ffi::OsStr;
use std::path::Path;

use crate::session::{Clipboard, Selection};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Selected,
    Copied,
    Cut,
}

#[derive(Clone, Copy)]
pub struct Markers<'a> {
    pub selection: &'a Selection,
    pub clipboard: Option<&'a Clipboard>,
}

impl Markers<'_> {
    pub fn get(&self, dir: &Path, name: &OsStr) -> Option<Marker> {
        let path = dir.join(name);
        match self.clipboard.filter(|clipboard| clipboard.contains(&path)) {
            Some(clipboard) if clipboard.is_cut() => Some(Marker::Cut),
            Some(_) => Some(Marker::Copied),
            None => self.selection.contains(&path).then_some(Marker::Selected),
        }
    }
}
