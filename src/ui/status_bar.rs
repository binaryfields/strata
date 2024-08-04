use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::job::JobProgress;
use crate::session::Session;

pub struct StatusBar<'a> {
    pub session: &'a Session,
}

impl Widget for StatusBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        match self.session.jobs.progress() {
            Some(progress) => {
                Line::from(format!(" {}", progress_line(&progress))).render(area, buf)
            }
            None => status_line(self.session).render(area, buf),
        }
    }
}

fn progress_line(progress: &JobProgress) -> String {
    let label = match &progress.item {
        Some(item) => item.as_str(),
        None => "measuring",
    };
    let mut line = format!(
        "{} {}/{} \u{b7} {label} \u{b7} esc cancels",
        progress.kind.label(),
        progress.position,
        progress.total
    );
    if progress.queued > 0 {
        line.push_str(&format!(" \u{b7} +{}", progress.queued));
    }
    line
}

fn status_line(session: &Session) -> Line<'static> {
    let listing = session.tab.listing();
    let len = listing.len();
    let position = if len == 0 { 0 } else { listing.cursor() + 1 };
    let mut spans = vec![Span::raw(format!(" {position}/{len}"))];
    let mut fragment = session.config().sort.by.label().to_owned();
    if session.config().sort.reverse {
        fragment.push_str(" rev");
    }
    if session.config().ui.show_hidden {
        fragment.push_str(" +hidden");
    }
    if let Some(pattern) = listing.filter() {
        fragment.push_str(&format!(" \u{b7} f:{pattern}"));
    }
    let selected = session.selection.len();
    if selected > 0 {
        fragment.push_str(&format!(" \u{b7} {selected} selected"));
    }
    if let Some(clipboard) = session.clipboard() {
        let verb = if clipboard.is_cut() { "cut" } else { "copied" };
        fragment.push_str(&format!(" \u{b7} {} {verb}", clipboard.len()));
    }
    spans.push(Span::raw("  "));
    spans.push(Span::styled(fragment, Style::new().dim()));
    if let Some(status) = session.status() {
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            status.to_string(),
            Style::new().fg(Color::Red),
        ));
    }
    Line::from(spans)
}
