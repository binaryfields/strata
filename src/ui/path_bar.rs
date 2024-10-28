use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::path;
use crate::session::Session;
use crate::text::{display_width, truncate_to_width};
use crate::ui::theme;

const TAB_NAME_WIDTH: usize = 12;
const CUT_DIR: &str = "...";

pub struct PathBar<'a> {
    pub session: &'a Session,
}

impl Widget for PathBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let strip = tab_strip(self.session, area.width as usize / 2);
        let strip_width: usize = strip.iter().map(|span| display_width(&span.content)).sum();
        let [path_area, strip_area] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(strip_width as u16)])
                .areas(area);
        let tab = self.session.tab();
        let mut dir = abbreviate_home(tab.cwd(), self.session.home());
        if !dir.ends_with('/') {
            dir.push('/');
        }
        let name = match tab.listing().cursor_entry() {
            Some(entry) => entry.name.to_string_lossy(),
            None => "".into(),
        };
        let user_host = self.session.user_host();
        let room = (path_area.width as usize).saturating_sub(display_width(user_host) + 2);
        let name = truncate_to_width(&name, room.saturating_sub(CUT_DIR.len() + 1));
        let dir = shorten_dir(dir, room.saturating_sub(display_width(&name)));
        Line::from(vec![
            Span::raw(" "),
            Span::styled(user_host, Style::new().fg(theme::HOST)),
            Span::raw(":"),
            Span::styled(dir, Style::new().fg(theme::PATH)),
            Span::raw(name),
        ])
        .render(path_area, buf);
        Line::from(strip).right_aligned().render(strip_area, buf);
    }
}

fn tab_strip(session: &Session, max: usize) -> Vec<Span<'static>> {
    if session.tabs.len() < 2 {
        return Vec::new();
    }
    let mut labels = tab_labels(session, true);
    let named_width: usize = labels.iter().map(|label| display_width(label)).sum();
    if named_width > max {
        labels = tab_labels(session, false);
    }
    let active = session.tabs.active_index();
    let (first, last) = visible_labels(&labels, active, max);
    labels
        .into_iter()
        .enumerate()
        .take(last + 1)
        .skip(first)
        .map(|(index, label)| {
            let style = match index == active {
                true => theme::TAB_ACTIVE,
                false => theme::TAB,
            };
            Span::styled(label, Style::new().add_modifier(style))
        })
        .collect()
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

fn shorten_dir(dir: String, max: usize) -> String {
    if display_width(&dir) <= max {
        return dir;
    }
    let tail = dir
        .match_indices('/')
        .map(|(i, _)| &dir[i..])
        .find(|tail| CUT_DIR.len() + display_width(tail) <= max);
    format!("{CUT_DIR}{}", tail.unwrap_or("/"))
}

fn tab_labels(session: &Session, named: bool) -> Vec<String> {
    session
        .tabs
        .iter()
        .enumerate()
        .map(|(index, tab)| {
            if !named {
                return format!(" {} ", index + 1);
            }
            let name = match Some(tab.cwd()) == session.home() {
                true => "~".to_owned(),
                false => path::file_name(tab.cwd()),
            };
            format!(
                " {} {} ",
                index + 1,
                truncate_to_width(&name, TAB_NAME_WIDTH)
            )
        })
        .collect()
}

fn visible_labels(labels: &[String], active: usize, max: usize) -> (usize, usize) {
    let (mut first, mut last) = (active, active);
    let mut used = display_width(&labels[active]);
    loop {
        let before = (first, last);
        if last + 1 < labels.len() && used + display_width(&labels[last + 1]) <= max {
            last += 1;
            used += display_width(&labels[last]);
        }
        if first > 0 && used + display_width(&labels[first - 1]) <= max {
            first -= 1;
            used += display_width(&labels[first]);
        }
        if (first, last) == before {
            return (first, last);
        }
    }
}
