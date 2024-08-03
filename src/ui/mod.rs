use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::widgets::Widget;
use ratatui::Frame;

use self::browse::Browse;
use self::path_bar::PathBar;
use self::status_bar::StatusBar;
use crate::session::Session;

pub use browse::page_rows;
pub use help::Help;
pub use prompt::{Confirm, Input, InputKind, Prompt};

mod browse;
mod help;
mod path_bar;
mod prompt;
mod status_bar;

#[derive(Default)]
pub struct Screen {
    pub pane: Pane,
    pub prompt: Option<Prompt>,
}

impl Screen {
    pub fn draw(&self, frame: &mut Frame, session: &Session) {
        let area = frame.size();
        let buf = frame.buffer_mut();
        let [top, body, bottom] = frame_rows(area);
        PathBar { session }.render(top, buf);
        match &self.pane {
            Pane::Browse => Browse { session }.render(body, buf),
            Pane::Help(help) => help.render(body, buf),
        }
        match &self.prompt {
            Some(prompt) => prompt.render(bottom, buf),
            None => StatusBar { session }.render(bottom, buf),
        }
        mask_controls(buf);
    }
}

#[derive(Default)]
pub enum Pane {
    #[default]
    Browse,
    Help(Help),
}

fn frame_rows(area: Rect) -> [Rect; 3] {
    Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area)
}

fn mask_controls(buf: &mut Buffer) {
    for cell in &mut buf.content {
        if cell.symbol().contains(char::is_control) {
            cell.set_symbol("\u{fffd}");
        }
    }
}
