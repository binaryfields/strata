use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::files::{EntryKind, FileEntry, Ownership};
use crate::jobs::JobProgress;
use crate::session::Session;
use crate::text::{display_width, format_size_compact, format_time, truncate_to_width};
use crate::ui::theme;

const SIZE_WIDTH: usize = 5;

pub struct StatusBar<'a> {
    pub session: &'a Session,
}

impl Widget for StatusBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let progress = self.session.jobs.progress();
        let right = right_spans(self.session, progress.as_ref());
        let [left_area, right_area] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(spans_width(&right) as u16),
        ])
        .areas(area);
        let (text, style) = left_text(self.session, progress.as_ref());
        let room = (left_area.width as usize).saturating_sub(1);
        Span::styled(truncate_to_width(&format!(" {text}"), room), style).render(left_area, buf);
        Line::from(right).render(right_area, buf);
    }
}

fn right_spans(session: &Session, progress: Option<&JobProgress>) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    if let Some(progress) = progress {
        spans.push(Span::raw(format!("[{}%] ", progress.percent)));
    }
    if let Some(clipboard) = session.clipboard() {
        let (verb, color) = if clipboard.is_cut() {
            ('x', theme::CLIPBOARD_CUT)
        } else {
            ('c', theme::CLIPBOARD_COPY)
        };
        spans.push(Span::styled(
            format!("{}{verb}", clipboard.len()),
            Style::new().fg(color),
        ));
        spans.push(Span::raw(" "));
    }
    let selected = session.tab().selection().len();
    if selected > 0 {
        spans.push(Span::styled(
            format!(" {selected} "),
            Style::new().bg(theme::COUNT_BG).fg(theme::COUNT_FG),
        ));
        spans.push(Span::raw(" "));
    }
    let listing = session.tab().listing();
    let position = listing.cursor().map_or(0, |cursor| cursor + 1);
    let total = listing.len();
    spans.push(Span::raw(format!("{position}/{total} ")));
    spans
}

fn spans_width(spans: &[Span<'static>]) -> usize {
    spans.iter().map(|span| display_width(&span.content)).sum()
}

fn left_text(session: &Session, progress: Option<&JobProgress>) -> (String, Style) {
    if let Some(status) = session.status() {
        return (status.to_string(), Style::new().fg(theme::status(status)));
    }
    if let Some(progress) = progress {
        return (progress.to_string(), Style::new());
    }
    match (session.tab().listing().cursor_entry(), session.ownership()) {
        (Some(entry), Some(ownership)) => (
            entry_details(entry, ownership),
            Style::new().fg(theme::DETAIL),
        ),
        _ => (String::new(), Style::new()),
    }
}

fn entry_details(entry: &FileEntry, ownership: &Ownership) -> String {
    let size = format_size_compact(entry.stat.size);
    let mtime = entry.stat.mtime.map(format_time).unwrap_or_default();
    format!(
        "{} {} {} {size:>SIZE_WIDTH$} {mtime}",
        format_permissions(entry),
        ownership.user,
        ownership.group
    )
}

fn format_permissions(entry: &FileEntry) -> String {
    let kind = match (entry.is_symlink(), entry.stat.kind) {
        (true, _) => 'l',
        (false, EntryKind::Dir) => 'd',
        (false, EntryKind::File) => '-',
    };
    let mut out = String::with_capacity(10);
    out.push(kind);
    for shift in [6u32, 3, 0] {
        let bits = (entry.stat.mode >> shift) & 0o7;
        out.push(if bits & 0o4 != 0 { 'r' } else { '-' });
        out.push(if bits & 0o2 != 0 { 'w' } else { '-' });
        out.push(if bits & 0o1 != 0 { 'x' } else { '-' });
    }
    out
}
