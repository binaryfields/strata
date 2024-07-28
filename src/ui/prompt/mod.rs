use std::ffi::OsString;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

pub use input::Input;

mod input;

pub enum Prompt {
    Input(Input),
}

impl Prompt {
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        match self {
            Prompt::Input(input) => input.render(area, buf),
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
