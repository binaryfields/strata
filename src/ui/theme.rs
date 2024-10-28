use ratatui::style::{Color, Modifier, Style};

use crate::files::{EntryKind, FileEntry, LinkState};
use crate::session::Status;
use crate::ui::browse::Marker;

pub const SELECTED: Color = Color::Yellow;
pub const COPIED: Color = Color::LightMagenta;
pub const CUT: Color = Color::LightRed;

pub const BROKEN_LINK: Color = Color::Red;
pub const SYMLINK: Color = Color::Cyan;
pub const DIR: Color = Color::Blue;
pub const EXECUTABLE: Color = Color::Green;

pub const ERROR: Color = Color::Red;
pub const NOTICE: Color = Color::Cyan;

pub const TAB_ACTIVE: Modifier = Modifier::REVERSED;
pub const TAB: Modifier = Modifier::DIM;

pub const HOST: Color = Color::LightGreen;
pub const PATH: Color = Color::LightBlue;

pub const PARENT_CURSOR: Modifier = Modifier::REVERSED.union(Modifier::DIM);
pub const CURSOR: Modifier = Modifier::REVERSED;

pub const DETAIL: Color = Color::White;

pub const LINK: Color = Color::Cyan;

pub const CLIPBOARD_CUT: Color = Color::Red;
pub const CLIPBOARD_COPY: Color = Color::Cyan;
pub const COUNT_BG: Color = Color::Yellow;
pub const COUNT_FG: Color = Color::Black;

pub const WARN: Color = Color::Yellow;

pub fn marker(marker: Marker) -> Color {
    match marker {
        Marker::Selected => SELECTED,
        Marker::Copied => COPIED,
        Marker::Cut => CUT,
    }
}

pub fn entry(entry: &FileEntry) -> Style {
    if entry.link == LinkState::Broken {
        Style::new().fg(BROKEN_LINK)
    } else if entry.is_symlink() {
        Style::new().fg(SYMLINK)
    } else {
        match entry.stat.kind {
            EntryKind::Dir => Style::new().fg(DIR),
            EntryKind::File if entry.is_executable() => Style::new().fg(EXECUTABLE),
            _ => Style::new(),
        }
    }
}

pub fn status(status: &Status) -> Color {
    if status.is_error() {
        ERROR
    } else {
        NOTICE
    }
}
