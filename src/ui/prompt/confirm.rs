use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Widget;

use super::PromptEvent;
use crate::jobs::JobRequest;
use crate::key::{Code, Key, Modifiers};
use crate::text::{display_width, truncate_to_width};
use crate::ui::theme;

pub struct Confirm {
    question: String,
    ending: &'static str,
    request: JobRequest,
}

impl Confirm {
    pub fn new(question: String, ending: &'static str, request: JobRequest) -> Confirm {
        Confirm {
            question,
            ending,
            request,
        }
    }

    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let room = (area.width as usize).saturating_sub(display_width(self.ending));
        let question = truncate_to_width(&format!(" {}", self.question), room);
        Line::from(format!("{question}{}", self.ending))
            .style(Style::new().fg(theme::WARN))
            .render(area, buf);
    }

    pub fn key(self, key: Key) -> Option<PromptEvent> {
        let plain = key.mods == Modifiers::default();
        let accepted = plain && matches!(key.code, Code::Char('y') | Code::Enter);
        accepted.then_some(PromptEvent::Accepted(self.request))
    }
}
