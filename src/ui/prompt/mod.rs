use std::ffi::OsString;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

pub use confirm::Confirm;
pub use input::Input;

mod confirm;
mod input;

pub enum Prompt {
    Input(Input),
    Confirm(Confirm),
}

impl Prompt {
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        match self {
            Prompt::Input(input) => input.render(area, buf),
            Prompt::Confirm(confirm) => confirm.render(area, buf),
        }
    }
}

#[derive(Clone)]
pub enum InputKind {
    Filter,
    Search,
    Rename(OsString),
    Create,
}

impl InputKind {
    pub fn label(&self) -> &'static str {
        match self {
            InputKind::Filter => " filter: ",
            InputKind::Search => " /",
            InputKind::Rename(_) => " rename: ",
            InputKind::Create => " create: ",
        }
    }
}
