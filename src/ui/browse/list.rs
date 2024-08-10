use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use super::marker::Markers;
use crate::files::{EntryKind, FileEntry};
use crate::text::{display_width, format_size_compact, format_time, truncate_to_width};
use crate::ui::theme;

const GUTTER_WIDTH: usize = 2;
const TIME_WIDTH: usize = 16;
const MIN_NAME_WIDTH: usize = 12;

pub struct FileList<'a> {
    pub entries: &'a [FileEntry],
    pub rows: Option<&'a [usize]>,
    pub dir: &'a Path,
    pub cursor: Option<usize>,
    pub offset: usize,
    pub highlight: Modifier,
    pub markers: Markers<'a>,
    pub details: bool,
}

impl FileList<'_> {
    fn len(&self) -> usize {
        self.rows.map_or(self.entries.len(), <[usize]>::len)
    }

    fn at(&self, index: usize) -> &FileEntry {
        match self.rows {
            Some(rows) => &self.entries[rows[index]],
            None => &self.entries[index],
        }
    }
}

impl Widget for FileList<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let len = self.len();
        if len == 0 {
            Line::from(" empty").dim().render(area, buf);
            return;
        }
        let width = area.width as usize;
        let visible = self.offset..len.min(self.offset + area.height as usize);
        let size_width = self
            .details
            .then(|| {
                visible
                    .clone()
                    .map(|i| display_width(&detail_size(self.at(i))))
                    .max()
            })
            .flatten()
            .filter(|size_width| {
                width >= GUTTER_WIDTH + size_width + 1 + TIME_WIDTH + MIN_NAME_WIDTH
            });
        let detail_width = size_width.map_or(0, |size_width| 1 + size_width + 1 + TIME_WIDTH);
        let [gutter, body] =
            Layout::horizontal([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
        let [_, name, detail] = Layout::horizontal([
            Constraint::Length(1),
            Constraint::Fill(1),
            Constraint::Length(detail_width as u16),
        ])
        .areas(body);
        for (i, y) in visible.zip(area.y..) {
            let entry = self.at(i);
            let row = |column: Rect| Rect {
                y,
                height: 1,
                ..column
            };
            if let Some(marker) = self.markers.get(self.dir, &entry.name) {
                buf.set_style(row(gutter), Style::new().bg(theme::marker(marker)));
            }
            let mut style = theme::entry(entry);
            if Some(i) == self.cursor {
                style = style.add_modifier(self.highlight);
                buf.set_style(row(body), style);
            }
            let text = truncate_to_width(&entry.name.to_string_lossy(), name.width as usize);
            Span::styled(text, style).render(row(name), buf);
            if let Some(size_width) = size_width {
                let text = format!(
                    "{:>size_width$} {:>TIME_WIDTH$}",
                    detail_size(entry),
                    detail_time(entry)
                );
                Line::from(Span::styled(text, Style::new().fg(theme::DETAIL)))
                    .right_aligned()
                    .render(row(detail), buf);
            }
        }
    }
}

fn detail_size(entry: &FileEntry) -> String {
    match entry.stat.kind {
        EntryKind::Dir => entry.child_count.map(|n| n.to_string()).unwrap_or_default(),
        _ => format_size_compact(entry.stat.size),
    }
}

fn detail_time(entry: &FileEntry) -> String {
    entry.stat.mtime.map(format_time).unwrap_or_default()
}
