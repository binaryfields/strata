use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Stylize;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::text::display_width;

const COLUMN_GAPS: u16 = 3;

pub struct Help {
    rows: Vec<(String, String)>,
    offset: usize,
    page: usize,
}

impl Help {
    pub fn new(rows: Vec<(String, String)>) -> Help {
        Help {
            rows,
            offset: 0,
            page: 0,
        }
    }

    pub fn scroll_by(&mut self, delta: isize) {
        self.offset = self.offset.saturating_add_signed(delta);
    }

    pub fn page_by(&mut self, pages: isize) {
        self.scroll_by(pages * self.page as isize);
    }

    pub fn render(&mut self, area: Rect, buf: &mut Buffer) {
        let [title, body] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
        self.page = body.height.max(1) as usize;
        let len = self.column_len(body.width as usize);
        self.offset = self.offset.min(len - self.page);
        Line::from(" keys - up/down scroll, any other key closes")
            .bold()
            .render(title, buf);
        let mut x = body.x;
        for column in self.rows.chunks(len) {
            let (keys_width, label_width) = column_widths(column);
            for ((keys, label), y) in column
                .iter()
                .skip(self.offset)
                .zip(body.top()..body.bottom())
            {
                let area = Rect::new(x, y, body.right() - x, 1);
                Line::from(vec![
                    Span::raw(format!(" {keys:<keys_width$} ")),
                    Span::raw(label).dim(),
                ])
                .render(area, buf);
            }
            x = body
                .right()
                .min(x + (keys_width + label_width) as u16 + COLUMN_GAPS);
        }
    }

    fn column_len(&self, width: usize) -> usize {
        let total = self.rows.len();
        let fits = |len: &usize| {
            let columns = self.rows.chunks(*len).map(column_widths);
            let used: usize = columns
                .map(|(keys, label)| keys + label + COLUMN_GAPS as usize)
                .sum();
            used <= width
        };
        (1..=total.div_ceil(self.page))
            .rev()
            .map(|columns| total.div_ceil(columns).max(self.page))
            .find(fits)
            .unwrap_or(total.max(self.page))
    }
}

fn column_widths(rows: &[(String, String)]) -> (usize, usize) {
    let keys = rows.iter().map(|(keys, _)| display_width(keys)).max();
    let label = rows.iter().map(|(_, label)| display_width(label)).max();
    (keys.unwrap_or(0), label.unwrap_or(0))
}
