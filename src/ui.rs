use std::ffi::OsStr;
use std::path::Path;

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span, Text};
use ratatui::Frame;

use crate::app::{App, InputKind, InputState, Mode};
use crate::files::{Body, EntryKind, FileContent, FileEntry, LinkState};
use crate::session::{Clipboard, Selection};

const PARENT_HIGHLIGHT: Modifier = Modifier::REVERSED.union(Modifier::DIM);
const CURSOR_HIGHLIGHT: Modifier = Modifier::REVERSED;
const THREE_PANE_MIN_WIDTH: u16 = 80;
const SCROLL_MARGIN: usize = 3;
const GUTTER_WIDTH: usize = 2;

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
    let (parent, current, preview) = pane_areas(panes, app.session().config().ui.ratio);

    frame.render_widget(
        path_line(
            app.session().tab.cwd(),
            app.current(),
            app.session().home(),
            app.session().user_host(),
        ),
        path_row,
    );
    if let (Some(area), Some(entries), Some(dir)) = (
        parent,
        app.session().tab.parent(),
        app.session().tab.cwd().parent(),
    ) {
        render_list(
            frame,
            area,
            FileList {
                entries,
                rows: None,
                dir,
                cursor: app.session().tab.parent_cursor(),
                highlight: PARENT_HIGHLIGHT,
                markers: Markers {
                    selection: &app.session().selection,
                    clipboard: app.session().clipboard(),
                },
            },
        );
    }
    render_list(
        frame,
        current,
        FileList {
            entries: app.session().tab.listing().entries(),
            rows: Some(app.session().tab.listing().rows()),
            dir: app.session().tab.cwd(),
            cursor: Some(app.session().tab.listing().cursor()),
            highlight: CURSOR_HIGHLIGHT,
            markers: Markers {
                selection: &app.session().selection,
                clipboard: app.session().clipboard(),
            },
        },
    );
    render_preview(frame, preview, app);
    if app.is_help_open() {
        render_help(frame, panes);
    }
    match app.mode() {
        Mode::Input(input) => frame.render_widget(input_line(input), status_row),
        Mode::Normal => frame.render_widget(status_line(app), status_row),
    }
}

struct FileList<'a> {
    entries: &'a [FileEntry],
    rows: Option<&'a [usize]>,
    dir: &'a Path,
    cursor: Option<usize>,
    highlight: Modifier,
    markers: Markers<'a>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Selected,
    Copied,
    Cut,
}

#[derive(Clone, Copy)]
pub struct Markers<'a> {
    pub selection: &'a Selection,
    pub clipboard: Option<&'a Clipboard>,
}

impl Markers<'_> {
    pub fn get(&self, dir: &Path, name: &OsStr) -> Option<Marker> {
        let path = dir.join(name);
        match self.clipboard.filter(|clipboard| clipboard.contains(&path)) {
            Some(clipboard) if clipboard.is_cut() => Some(Marker::Cut),
            Some(_) => Some(Marker::Copied),
            None => self.selection.contains(&path).then_some(Marker::Selected),
        }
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

fn render_preview(frame: &mut Frame, area: Rect, app: &App) {
    let preview = app.session().preview();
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
        Body::None => {}
        Body::Dir(snapshot) => render_list(
            frame,
            body_area,
            FileList {
                entries: &snapshot.entries,
                rows: None,
                dir: &preview.path,
                cursor: None,
                highlight: CURSOR_HIGHLIGHT,
                markers: Markers {
                    selection: &app.session().selection,
                    clipboard: app.session().clipboard(),
                },
            },
        ),
        Body::File(content) => render_file(frame, body_area, content),
        Body::Error(msg) => {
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

fn render_list(frame: &mut Frame, area: Rect, view: FileList) {
    let len = view.len();
    if len == 0 {
        frame.render_widget(Line::from(" empty").dim(), area);
        return;
    }
    let rows = area.height as usize;
    let offset = view.cursor.map_or(0, |c| scroll_offset(c, len, rows));
    let lines: Vec<Line> = (offset..len.min(offset + rows))
        .map(|i| {
            let entry = view.at(i);
            let gutter = view.markers.get(view.dir, &entry.name).map(marker_color);
            let line = entry_line(entry, area.width as usize, gutter);
            if Some(i) == view.cursor {
                line.style(entry_style(entry).add_modifier(view.highlight))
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

fn marker_color(marker: Marker) -> Color {
    match marker {
        Marker::Selected => Color::Yellow,
        Marker::Copied => Color::LightMagenta,
        Marker::Cut => Color::LightRed,
    }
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

// ---- Path ----

fn path_line(
    cwd: &Path,
    entry: Option<&FileEntry>,
    home: Option<&Path>,
    user_host: &str,
) -> Line<'static> {
    let mut dir = abbreviate_home(cwd, home);
    if !dir.ends_with('/') {
        dir.push('/');
    }
    let mut spans = vec![
        Span::raw(" "),
        Span::styled(user_host.to_owned(), Style::new().fg(Color::LightGreen)),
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
    let len = app.session().tab.listing().len();
    let position = if len == 0 {
        0
    } else {
        app.session().tab.listing().cursor() + 1
    };
    let mut spans = vec![Span::raw(format!(" {position}/{len}"))];
    let mut fragment = app.session().config().sort.by.label().to_owned();
    if app.session().config().sort.reverse {
        fragment.push_str(" rev");
    }
    if app.session().config().ui.show_hidden {
        fragment.push_str(" +hidden");
    }
    if let Some(pattern) = app.session().tab.listing().filter() {
        fragment.push_str(&format!(" \u{b7} f:{pattern}"));
    }
    let selected = app.session().selection.len();
    if selected > 0 {
        fragment.push_str(&format!(" \u{b7} {selected} selected"));
    }
    if let Some(clipboard) = app.session().clipboard() {
        let verb = if clipboard.is_cut() { "cut" } else { "copied" };
        fragment.push_str(&format!(" \u{b7} {} {verb}", clipboard.len()));
    }
    spans.push(Span::raw("  "));
    spans.push(Span::styled(fragment, Style::new().dim()));
    if let Some(err) = app.session().status() {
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
