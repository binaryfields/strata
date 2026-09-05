use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Widget;
use ratatui::Frame;

use self::browse::Browse;
use self::help::Help;
use self::path_bar::PathBar;
use self::prompt::{Confirm, Input, Prompt};
use self::status_bar::StatusBar;
use crate::jobs::JobRequest;
use crate::key::Key;
use crate::session::{History, Session};

pub use prompt::{InputKind, PromptEvent};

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
    pane: Pane,
    prompt: Option<Prompt>,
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
        session.tab_mut().listing_mut().follow(self.rows);
        let session = &*session;
        PathBar { session }.render(top, buf);
        match &mut self.pane {
            Pane::Browse => Browse { session }.render(body, buf),
            Pane::Help(help) => help.render(body, buf),
        }
        let caret = match &self.prompt {
            Some(prompt) => prompt.render(bottom, buf),
            None => {
                StatusBar { session }.render(bottom, buf);
                None
            }
        };
        mask_controls(buf);
        if let Some(caret) = caret {
            frame.set_cursor(caret.x, caret.y);
        }
    }

    pub fn layer(&self) -> Layer {
        match (&self.prompt, &self.pane) {
            (Some(_), _) => Layer::Prompt,
            (None, Pane::Browse) => Layer::Browse,
            (None, Pane::Help(_)) => Layer::Help,
        }
    }

    pub fn has_prompt(&self) -> bool {
        self.prompt.is_some()
    }

    pub fn half_page(&self) -> isize {
        (self.rows / 2).max(1) as isize
    }

    pub fn open_input(&mut self, kind: InputKind, text: String) {
        self.prompt = Some(Prompt::Input(Input::new(kind, text)));
    }

    pub fn open_confirm(&mut self, question: String, ending: &'static str, request: JobRequest) {
        self.prompt = Some(Prompt::Confirm(Confirm::new(question, ending, request)));
    }

    pub fn prompt_key(&mut self, key: Key, history: &History) -> Option<PromptEvent> {
        let (prompt, event) = self.prompt.take()?.key(key, history);
        self.prompt = prompt;
        event
    }

    pub fn paste(&mut self, text: &str) -> Option<PromptEvent> {
        match &mut self.prompt {
            Some(prompt) => prompt.paste(text),
            None => None,
        }
    }

    pub fn open_help(&mut self, rows: Vec<(String, String)>) {
        self.pane = Pane::Help(Help::new(rows));
    }

    pub fn close_help(&mut self) {
        self.pane = Pane::Browse;
    }

    pub fn scroll_help(&mut self, delta: isize) {
        if let Pane::Help(help) = &mut self.pane {
            help.scroll_by(delta);
        }
    }

    pub fn page_help(&mut self, pages: isize) {
        if let Pane::Help(help) = &mut self.pane {
            help.page_by(pages);
        }
    }
}

#[derive(Default)]
enum Pane {
    #[default]
    Browse,
    Help(Help),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Browse,
    Help,
    Prompt,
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
