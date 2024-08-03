use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::Widget;

use super::marker::{Marker, Markers};
use crate::files::{EntryKind, FileEntry, LinkState};
use crate::text::{display_width, truncate_to_width};

const SCROLL_MARGIN: usize = 3;
const GUTTER_WIDTH: usize = 2;
pub const CURSOR_HIGHLIGHT: Modifier = Modifier::REVERSED;
pub const PARENT_HIGHLIGHT: Modifier = Modifier::REVERSED.union(Modifier::DIM);

pub struct FileList<'a> {
    pub entries: &'a [FileEntry],
    pub rows: Option<&'a [usize]>,
    pub dir: &'a Path,
    pub cursor: Option<usize>,
    pub highlight: Modifier,
    pub markers: Markers<'a>,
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
        let rows = area.height as usize;
        let offset = self.cursor.map_or(0, |c| scroll_offset(c, len, rows));
        let lines: Vec<Line> = (offset..len.min(offset + rows))
            .map(|i| {
                let entry = self.at(i);
                let gutter = self.markers.get(self.dir, &entry.name).map(marker_color);
                let line = entry_line(entry, area.width as usize, gutter);
                if Some(i) == self.cursor {
                    line.style(entry_style(entry).add_modifier(self.highlight))
                } else {
                    line
                }
            })
            .collect();
        Text::from(lines).render(area, buf);
    }
}

fn scroll_offset(cursor: usize, len: usize, rows: usize) -> usize {
    if rows == 0 {
        return 0;
    }
    cursor
        .saturating_sub(rows.saturating_sub(SCROLL_MARGIN + 1))
        .min(len.saturating_sub(rows))
}

fn entry_line(entry: &FileEntry, width: usize, gutter: Option<Color>) -> Line<'static> {
    let name = entry.name.to_string_lossy();
    let name = truncate_to_width(&name, width.saturating_sub(GUTTER_WIDTH));
    let pad = width.saturating_sub(GUTTER_WIDTH + display_width(&name));
    let gutter = match gutter {
        Some(color) => Span::styled(" ", Style::reset().bg(color)),
        None => Span::styled(" ", Style::reset()),
    };
    Line::from(vec![
        gutter,
        Span::raw(" "),
        Span::styled(name, entry_style(entry)),
        Span::raw(" ".repeat(pad)),
    ])
}

fn entry_style(entry: &FileEntry) -> Style {
    if entry.link == LinkState::Broken {
        Style::new().fg(Color::Red)
    } else if entry.is_symlink() {
        Style::new().fg(Color::Cyan)
    } else {
        match entry.kind {
            EntryKind::Dir => Style::new().fg(Color::Blue),
            EntryKind::File if entry.is_executable() => Style::new().fg(Color::Green),
            _ => Style::new(),
        }
    }
}

fn marker_color(marker: Marker) -> Color {
    match marker {
        Marker::Selected => Color::Yellow,
        Marker::Copied => Color::LightMagenta,
        Marker::Cut => Color::LightRed,
    }
}
