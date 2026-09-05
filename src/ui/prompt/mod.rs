use std::ffi::OsString;

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};

use crate::jobs::JobRequest;
use crate::key::Key;
use crate::session::History;

pub use confirm::Confirm;
pub use input::Input;

mod confirm;
mod input;

pub enum PromptEvent {
    Edited(InputKind, String),
    Moved(InputKind, isize),
    Submitted(InputKind, String),
    Cancelled(InputKind),
    Accepted(Proposal),
}

pub enum Proposal {
    Start(JobRequest),
    Quit,
}

pub enum Prompt {
    Input(Input),
    Confirm(Confirm),
}

impl Prompt {
    pub fn render(&self, area: Rect, buf: &mut Buffer) -> Option<Position> {
        match self {
            Prompt::Input(input) => {
                input.render(area, buf);
                input.cursor(area)
            }
            Prompt::Confirm(confirm) => {
                confirm.render(area, buf);
                None
            }
        }
    }

    pub fn key(self, key: Key, history: &History) -> (Option<Prompt>, Option<PromptEvent>) {
        match self {
            Prompt::Input(input) => {
                let (input, event) = input.key(key, history);
                (input.map(Prompt::Input), event)
            }
            Prompt::Confirm(confirm) => (None, confirm.key(key)),
        }
    }

    pub fn paste(&mut self, text: &str) -> Option<PromptEvent> {
        match self {
            Prompt::Input(input) => input.paste(text),
            Prompt::Confirm(_) => None,
        }
    }
}

#[derive(Clone)]
pub enum InputKind {
    Filter,
    Search,
    Rename(OsString),
    Create,
    Command,
}

impl InputKind {
    pub fn label(&self) -> &'static str {
        match self {
            InputKind::Filter => " filter: ",
            InputKind::Search => " /",
            InputKind::Rename(_) => " rename: ",
            InputKind::Create => " create: ",
            InputKind::Command => " :",
        }
    }
}
