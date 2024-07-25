use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use super::InputKind;

pub struct Input {
    kind: InputKind,
    text: String,
}

impl Input {
    pub fn new(kind: InputKind, text: String) -> Input {
        Input { kind, text }
    }

    pub fn kind(&self) -> &InputKind {
        &self.kind
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        Line::from(vec![
            Span::styled(self.kind.label(), Style::new().dim()),
            Span::raw(self.text.clone()),
            Span::styled(" ", Style::new().add_modifier(Modifier::REVERSED)),
        ])
        .render(area, buf);
    }

    pub fn pop(&mut self) {
        self.text.pop();
    }

    pub fn push(&mut self, c: char) {
        self.text.push(c);
    }

    pub fn into_parts(self) -> (InputKind, String) {
        (self.kind, self.text)
    }
}
