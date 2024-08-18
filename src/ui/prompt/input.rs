use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use super::{InputKind, PromptEvent};
use crate::key::{Code, Key, Modifiers};

pub struct Input {
    kind: InputKind,
    text: String,
}

impl Input {
    pub fn new(kind: InputKind, text: String) -> Input {
        Input { kind, text }
    }

    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        Line::from(vec![
            Span::styled(self.kind.label(), Style::new().dim()),
            Span::raw(self.text.clone()),
            Span::styled(" ", Style::new().add_modifier(Modifier::REVERSED)),
        ])
        .render(area, buf);
    }

    pub fn key(mut self, key: Key) -> (Option<Input>, Option<PromptEvent>) {
        let plain = key.mods == Modifiers::default();
        let event = match key.code {
            Code::Enter => {
                return (None, Some(PromptEvent::Submitted(self.kind, self.text)));
            }
            Code::Esc => return (None, Some(PromptEvent::Cancelled(self.kind))),
            Code::Up if plain => Some(PromptEvent::Moved(self.kind.clone(), -1)),
            Code::Down if plain => Some(PromptEvent::Moved(self.kind.clone(), 1)),
            _ => self.edit(key).then(|| self.edited()),
        };
        (Some(self), event)
    }

    fn edit(&mut self, key: Key) -> bool {
        let Modifiers {
            ctrl, alt, meta, ..
        } = key.mods;
        match key.code {
            Code::Backspace => {
                self.text.pop();
                true
            }
            Code::Char(c) if !ctrl && !alt && !meta => {
                self.text.push(c);
                true
            }
            _ => false,
        }
    }

    fn edited(&self) -> PromptEvent {
        PromptEvent::Edited(self.kind.clone(), self.text.clone())
    }
}
