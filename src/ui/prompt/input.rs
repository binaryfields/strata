use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;
use unicode_segmentation::UnicodeSegmentation;

use self::Movement::{CharLeft, CharRight, End, Start, WordLeft, WordRight};
use self::TextEdit::{Delete, Move};
use super::{InputKind, PromptEvent};
use crate::key::{Code, Key, Modifiers};
use crate::session::History;
use crate::text::display_width;

pub struct Input {
    kind: InputKind,
    text: String,
    caret: usize,
    back: usize,
    draft: String,
}

impl Input {
    pub fn new(kind: InputKind, text: String) -> Input {
        Input {
            kind,
            caret: text.len(),
            text,
            back: 0,
            draft: String::new(),
        }
    }

    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        Line::from(vec![
            Span::styled(self.kind.label(), Style::new().dim()),
            Span::raw(&self.text[self.offset(area)..]),
        ])
        .render(area, buf);
    }

    pub fn cursor(&self, area: Rect) -> Option<Position> {
        let shown = &self.text[self.offset(area)..self.caret];
        let column = display_width(self.kind.label()) + display_width(shown);
        (column < area.width as usize).then(|| Position::new(area.x + column as u16, area.y))
    }

    fn offset(&self, area: Rect) -> usize {
        let room = (area.width as usize).saturating_sub(display_width(self.kind.label()));
        let head = &self.text[..self.caret];
        let mut excess = (display_width(head) + 1).saturating_sub(room);
        for (i, grapheme) in head.grapheme_indices(true) {
            if excess == 0 {
                return i;
            }
            excess = excess.saturating_sub(display_width(grapheme));
        }
        self.caret
    }

    pub fn key(mut self, key: Key, history: &History) -> (Option<Input>, Option<PromptEvent>) {
        let Modifiers { ctrl, alt, .. } = key.mods;
        let event = match (ctrl, alt, key.code) {
            (false, false, Code::Enter) => {
                return (None, Some(PromptEvent::Submitted(self.kind, self.text)));
            }
            (false, false, Code::Esc) | (true, false, Code::Char('c')) => return self.cancelled(),
            (false, false, Code::Backspace) if self.text.is_empty() => return self.cancelled(),
            (false, false, Code::Up) => self.step(-1, history),
            (false, false, Code::Down) => self.step(1, history),
            _ => self.edit(key).then(|| self.edited()),
        };
        (Some(self), event)
    }

    pub fn paste(&mut self, text: &str) -> Option<PromptEvent> {
        self.insert(text).then(|| self.edited())
    }

    fn cancelled(self) -> (Option<Input>, Option<PromptEvent>) {
        (None, Some(PromptEvent::Cancelled(self.kind)))
    }

    fn step(&mut self, delta: isize, history: &History) -> Option<PromptEvent> {
        if let InputKind::Command = self.kind {
            self.recall(delta, history);
            return None;
        }
        Some(PromptEvent::Moved(self.kind.clone(), delta))
    }

    fn recall(&mut self, delta: isize, history: &History) {
        let back = self.back.saturating_add_signed(-delta).min(history.len());
        if back == self.back {
            return;
        }
        if self.back == 0 {
            self.draft = self.text.clone();
        }
        let line = back.checked_sub(1).and_then(|n| history.nth_back(n));
        self.text = line.unwrap_or(&self.draft).to_owned();
        self.caret = self.text.len();
        self.back = back;
    }

    fn edit(&mut self, key: Key) -> bool {
        let Modifiers {
            ctrl, alt, meta, ..
        } = key.mods;
        let edit = match (ctrl, alt, key.code) {
            (false, false, Code::Left) => Move(CharLeft),
            (false, false, Code::Right) => Move(CharRight),
            (false, true, Code::Left) => Move(WordLeft),
            (false, true, Code::Right) => Move(WordRight),
            (false, false, Code::Home) => Move(Start),
            (false, false, Code::End) => Move(End),
            (false, false, Code::Backspace) => Delete(CharLeft),
            (false, false, Code::Delete) => Delete(CharRight),
            (false, true, Code::Backspace) => Delete(WordLeft),
            (false, false, Code::Char(c)) if !meta => {
                return self.insert(c.encode_utf8(&mut [0; 4]));
            }
            _ => return false,
        };
        self.apply(edit)
    }

    fn insert(&mut self, text: &str) -> bool {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        self.text.insert_str(self.caret, &text);
        self.caret += text.len();
        !text.is_empty()
    }

    fn apply(&mut self, edit: TextEdit) -> bool {
        match edit {
            Move(movement) => {
                self.caret = self.target(movement);
                false
            }
            Delete(movement) => {
                let to = self.target(movement);
                let range = self.caret.min(to)..self.caret.max(to);
                let changed = !range.is_empty();
                self.caret = range.start;
                self.text.replace_range(range, "");
                changed
            }
        }
    }

    fn target(&self, movement: Movement) -> usize {
        let (head, tail) = self.text.split_at(self.caret);
        match movement {
            CharLeft => head
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i),
            CharRight => tail
                .graphemes(true)
                .next()
                .map_or(self.caret, |g| self.caret + g.len()),
            WordLeft => head
                .trim_end_matches(is_gap)
                .trim_end_matches(is_word)
                .len(),
            WordRight => {
                let rest = tail.trim_start_matches(is_gap).trim_start_matches(is_word);
                self.text.len() - rest.len()
            }
            Start => 0,
            End => self.text.len(),
        }
    }

    fn edited(&self) -> PromptEvent {
        PromptEvent::Edited(self.kind.clone(), self.text.clone())
    }
}

#[derive(Clone, Copy, Debug)]
enum TextEdit {
    Move(Movement),
    Delete(Movement),
}

#[derive(Clone, Copy, Debug)]
enum Movement {
    CharLeft,
    CharRight,
    WordLeft,
    WordRight,
    Start,
    End,
}

fn is_word(c: char) -> bool {
    !is_gap(c)
}

fn is_gap(c: char) -> bool {
    c.is_whitespace() || c == '/'
}
