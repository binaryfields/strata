use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Widget;
use ratatui::Frame;

use self::browse::Browse;
use self::path_bar::PathBar;
use self::status_bar::StatusBar;
use crate::session::Session;

pub use help::Help;
pub use prompt::{Confirm, Input, InputKind, Prompt};

mod browse;
mod help;
mod path_bar;
mod prompt;
mod status_bar;
mod theme;

const MIN_COLS: u16 = 24;
const MIN_ROWS: u16 = 4;

#[derive(Default)]
pub struct Screen {
    pub pane: Pane,
    pub prompt: Option<Prompt>,
    rows: usize,
}

impl Screen {
    pub fn draw(&mut self, frame: &mut Frame, session: &mut Session) {
        let area = frame.size();
        let buf = frame.buffer_mut();
        if area.width < MIN_COLS || area.height < MIN_ROWS {
            too_small(area, buf);
            return;
        }
        let [top, body, bottom] = frame_rows(area);
        self.rows = body.height as usize;
        session.tab.listing_mut().follow(self.rows);
        let session = &*session;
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

    pub fn half_page(&self) -> isize {
        (self.rows / 2).max(1) as isize
    }
}

#[derive(Default)]
pub enum Pane {
    #[default]
    Browse,
    Help(Help),
}

fn too_small(area: Rect, buf: &mut Buffer) {
    let [middle] = Layout::vertical([Constraint::Length(1)])
        .flex(Flex::Center)
        .areas(area);
    Line::from("terminal too small")
        .centered()
        .render(middle, buf);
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
