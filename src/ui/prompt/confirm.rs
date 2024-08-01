use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::job::JobRequest;

pub struct Confirm {
    question: String,
    request: JobRequest,
}

impl Confirm {
    pub fn new(question: String, request: JobRequest) -> Confirm {
        Confirm { question, request }
    }

    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        Line::from(format!(" {}", self.question))
            .style(Style::new().fg(Color::Yellow))
            .render(area, buf);
    }

    pub fn into_request(self) -> JobRequest {
        self.request
    }
}
