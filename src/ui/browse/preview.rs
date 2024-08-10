use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Text};
use ratatui::widgets::Widget;

use super::list::FileList;
use super::marker::Markers;
use crate::files::{Body, FileContent, Preview};
use crate::text::{format_size, truncate_to_width};
use crate::ui::theme;

pub struct PreviewPane<'a> {
    pub preview: &'a Preview,
    pub markers: Markers<'a>,
}

impl Widget for PreviewPane<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let link = self.preview.link.as_ref();
        let [header, body] = Layout::vertical([
            Constraint::Length(link.is_some().into()),
            Constraint::Fill(1),
        ])
        .areas(area);
        if let Some(target) = link {
            let label =
                truncate_to_width(&format!(" -> {}", target.display()), area.width as usize);
            Line::from(label)
                .style(Style::new().fg(theme::LINK))
                .render(header, buf);
        }
        match &self.preview.body {
            Body::None => {}
            Body::Dir(snapshot) => FileList {
                entries: &snapshot.entries,
                rows: None,
                dir: &self.preview.path,
                cursor: None,
                offset: 0,
                highlight: theme::CURSOR,
                markers: self.markers,
                details: true,
            }
            .render(body, buf),
            Body::File(content) => render_file(content, body, buf),
            Body::Error(msg) => Line::from(format!(" {msg}"))
                .style(Style::new().fg(theme::ERROR))
                .render(body, buf),
        }
    }
}

fn render_file(content: &FileContent, area: Rect, buf: &mut Buffer) {
    match content {
        FileContent::Binary { size } => {
            Line::from(format!(" binary \u{b7} {}", format_size(*size)))
                .dim()
                .render(area, buf);
        }
        FileContent::Text(lines) => {
            let width = (area.width as usize).saturating_sub(1);
            let text: Vec<Line> = lines
                .iter()
                .take(area.height as usize)
                .map(|l| Line::from(format!(" {}", truncate_to_width(l, width))))
                .collect();
            Text::from(text).render(area, buf);
        }
    }
}
