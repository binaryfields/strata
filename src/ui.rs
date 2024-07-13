use std::path::Path;
use std::sync::OnceLock;

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span, Text};
use ratatui::Frame;

use crate::app::{App, InputKind, InputState, Mode};
use crate::dir::{EntryKind, FileEntry, LinkState};
use crate::preview::{self, FileContent, Preview};

const PARENT_HIGHLIGHT: Modifier = Modifier::REVERSED.union(Modifier::DIM);
const CURSOR_HIGHLIGHT: Modifier = Modifier::REVERSED;
const THREE_PANE_MIN_WIDTH: u16 = 80;

static USER_HOST: OnceLock<String> = OnceLock::new();

const SCROLL_MARGIN: usize = 3;

const HELP: &[(&str, &str)] = &[
    ("Up / Down", "move the cursor"),
    ("Ctrl+u / Ctrl+d", "half a page up / down"),
    ("Home / End", "top / bottom"),
    ("Left", "parent directory"),
    ("Right  Enter", "enter directory / open file"),
    ("~ / -", "home / previous directory"),
    (".", "toggle hidden files"),
    ("s / S", "cycle sort key / reverse"),
    ("Ctrl+r", "refresh"),
    ("o", "open with the system opener"),
    ("?", "this help (any key closes)"),
    ("q  Ctrl+c", "quit"),
];

pub fn draw(frame: &mut Frame, app: &App) {
    let [path_row, panes, status_row] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.size());
    let (parent, current, preview) = pane_areas(panes, app.config().ui.ratio);

    let home = std::env::home_dir();
    frame.render_widget(
        path_line(
            app.cwd(),
            app.visible_entries().get(app.cursor()),
            home.as_deref(),
        ),
        path_row,
    );
    if let (Some(area), Some(entries)) = (parent, app.parent()) {
        render_list(frame, area, entries, app.parent_cursor(), PARENT_HIGHLIGHT);
    }
    render_list(
        frame,
        current,
        app.visible_entries(),
        Some(app.cursor()),
        CURSOR_HIGHLIGHT,
    );
    render_preview(frame, preview, app.preview());
    if app.is_help_open() {
        render_help(frame, panes);
    }
    match app.mode() {
        Mode::Input(input) => frame.render_widget(input_line(input), status_row),
        Mode::Normal => frame.render_widget(status_line(app), status_row),
    }
}

// ---- Panes ----

fn pane_areas(area: Rect, ratio: [u32; 3]) -> (Option<Rect>, Rect, Rect) {
    let three = area.width >= THREE_PANE_MIN_WIDTH;
    let ratio = &ratio[usize::from(!three)..];
    let sum = ratio.iter().sum();
    let panes = Layout::horizontal(ratio.iter().map(|&r| Constraint::Ratio(r, sum)))
        .spacing(2)
        .horizontal_margin(1)
        .split(area);
    let n = panes.len();
    (three.then(|| panes[0]), panes[n - 2], panes[n - 1])
}

fn render_preview(frame: &mut Frame, area: Rect, preview: &Preview) {
    let mut body_area = area;
    if let Some(target) = &preview.link {
        let label = truncate_to_width(&format!(" -> {}", target.display()), area.width as usize);
        frame.render_widget(
            Line::from(label).style(Style::new().fg(Color::Cyan)),
            Rect { height: 1, ..area },
        );
        body_area = Rect {
            y: area.y + 1,
            height: area.height.saturating_sub(1),
            ..area
        };
    }
    match &preview.body {
        preview::Body::None => {}
        preview::Body::Dir(snapshot) => {
            render_list(frame, body_area, &snapshot.entries, None, CURSOR_HIGHLIGHT)
        }
        preview::Body::File(content) => render_file(frame, body_area, content),
        preview::Body::Error(msg) => {
            frame.render_widget(
                Line::from(format!(" {msg}")).style(Style::new().fg(Color::Red)),
                body_area,
            );
        }
    }
}

fn render_file(frame: &mut Frame, area: Rect, content: &FileContent) {
    match content {
        FileContent::Binary { size } => {
            frame.render_widget(
                Line::from(format!(" binary \u{b7} {}", format_size(*size))).dim(),
                area,
            );
        }
        FileContent::Text(lines) => {
            let width = (area.width as usize).saturating_sub(1);
            let text: Vec<Line> = lines
                .iter()
                .take(area.height as usize)
                .map(|l| Line::from(format!(" {}", truncate_to_width(l, width))))
                .collect();
            frame.render_widget(Text::from(text), area);
        }
    }
}

fn render_list(
    frame: &mut Frame,
    area: Rect,
    entries: &[FileEntry],
    cursor: Option<usize>,
    highlight: Modifier,
) {
    if entries.is_empty() {
        frame.render_widget(Line::from(" empty").dim(), area);
        return;
    }
    let rows = area.height as usize;
    let offset = cursor.map_or(0, |c| scroll_offset(c, entries.len(), rows));
    let lines: Vec<Line> = entries
        .iter()
        .enumerate()
        .skip(offset)
        .take(rows)
        .map(|(i, entry)| {
            let line = entry_line(entry, area.width as usize);
            if Some(i) == cursor {
                line.style(entry_style(entry).add_modifier(highlight))
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Text::from(lines), area);
}

fn scroll_offset(cursor: usize, len: usize, rows: usize) -> usize {
    if rows == 0 {
        return 0;
    }
    cursor
        .saturating_sub(rows.saturating_sub(SCROLL_MARGIN + 1))
        .min(len.saturating_sub(rows))
}

fn entry_line(entry: &FileEntry, width: usize) -> Line<'static> {
    let name = entry.name.to_string_lossy();
    let name = truncate_to_width(&name, width.saturating_sub(1));
    let pad = width.saturating_sub(1 + display_width(&name));
    Line::from(vec![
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

// ---- Path ----

fn path_line(cwd: &Path, entry: Option<&FileEntry>, home: Option<&Path>) -> Line<'static> {
    let mut dir = abbreviate_home(cwd, home);
    if !dir.ends_with('/') {
        dir.push('/');
    }
    let mut spans = vec![
        Span::raw(" "),
        Span::styled(user_host().to_owned(), Style::new().fg(Color::LightGreen)),
        Span::raw(":"),
        Span::styled(dir, Style::new().fg(Color::LightBlue)),
    ];
    if let Some(entry) = entry {
        spans.push(Span::raw(entry.name.to_string_lossy().into_owned()));
    }
    Line::from(spans)
}

fn abbreviate_home(path: &Path, home: Option<&Path>) -> String {
    if let Some(home) = home {
        if let Ok(rest) = path.strip_prefix(home) {
            if rest.as_os_str().is_empty() {
                return "~".to_owned();
            }
            return format!("~/{}", rest.display());
        }
    }
    path.display().to_string()
}

fn user_host() -> &'static str {
    USER_HOST.get_or_init(|| {
        let user = whoami::username();
        let host = whoami::fallible::hostname().unwrap_or_else(|_| "localhost".to_owned());
        format!("{user}@{host}")
    })
}

// ---- Help ----

fn render_help(frame: &mut Frame, area: Rect) {
    frame.render_widget(ratatui::widgets::Clear, area);
    let mut lines = vec![Line::from(" keys").bold()];
    for (keys, what) in HELP {
        lines.push(Line::from(vec![
            Span::raw(format!(" {keys:<14}")),
            Span::styled((*what).to_owned(), Style::new().dim()),
        ]));
    }
    frame.render_widget(Text::from(lines), area);
}

// ---- Status ----

fn input_line(input: &InputState) -> Line<'static> {
    let prompt = match input.kind {
        InputKind::Filter => " filter: ",
        InputKind::Search => " /",
    };
    Line::from(vec![
        Span::styled(prompt, Style::new().dim()),
        Span::raw(input.text.clone()),
        Span::styled(" ", Style::new().add_modifier(Modifier::REVERSED)),
    ])
}

fn status_line(app: &App) -> Line<'static> {
    let len = app.visible_entries().len();
    let position = if len == 0 { 0 } else { app.cursor() + 1 };
    let mut spans = vec![Span::raw(format!(" {position}/{len}"))];
    let mut fragment = app.sort().by.label().to_owned();
    if app.sort().reverse {
        fragment.push_str(" rev");
    }
    if app.show_hidden() {
        fragment.push_str(" +hidden");
    }
    if let Some(pattern) = app.filter() {
        fragment.push_str(&format!(" \u{b7} f:{pattern}"));
    }
    spans.push(Span::raw("  "));
    spans.push(Span::styled(fragment, Style::new().dim()));
    if let Some(err) = app.status() {
        spans.push(Span::raw("  "));
        spans.push(Span::styled(err.to_owned(), Style::new().fg(Color::Red)));
    }
    Line::from(spans)
}

// ---- Text ----

fn truncate_to_width(s: &str, max: usize) -> String {
    if display_width(s) <= max {
        return s.to_owned();
    }
    if max == 0 {
        return String::new();
    }
    let mut out: String = s.chars().take(max - 1).collect();
    out.push('~');
    out
}

fn display_width(s: &str) -> usize {
    s.chars().count()
}

fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KiB", "MiB", "GiB", "TiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    loop {
        value /= 1024.0;
        if value < 1024.0 || unit == UNITS.len() - 1 {
            break;
        }
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

// ---- Paging ----

pub fn page_rows(height: u16) -> usize {
    (height as usize).saturating_sub(2)
}
