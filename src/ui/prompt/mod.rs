use std::ffi::OsString;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use crate::job::JobRequest;
use crate::key::Key;

pub use confirm::Confirm;
pub use input::Input;

mod confirm;
mod input;

pub enum PromptEvent {
    Edited(InputKind, String),
    Moved(InputKind, isize),
    Submitted(InputKind, String),
    Cancelled(InputKind),
    Accepted(JobRequest),
}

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

    pub fn key(self, key: Key) -> (Option<Prompt>, Option<PromptEvent>) {
        match self {
            Prompt::Input(input) => {
                let (input, event) = input.key(key);
                (input.map(Prompt::Input), event)
            }
            Prompt::Confirm(confirm) => (None, confirm.key(key)),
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
