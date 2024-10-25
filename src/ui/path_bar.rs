use std::path::Path;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::session::Session;
use crate::text::{display_width, truncate_to_width};
use crate::ui::theme;

const CUT_DIR: &str = "...";

pub struct PathBar<'a> {
    pub session: &'a Session,
}

impl Widget for PathBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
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
        let room = (area.width as usize).saturating_sub(display_width(user_host) + 2);
        let name = truncate_to_width(&name, room.saturating_sub(CUT_DIR.len() + 1));
        let dir = shorten_dir(dir, room.saturating_sub(display_width(&name)));
        Line::from(vec![
            Span::raw(" "),
            Span::styled(user_host, Style::new().fg(theme::HOST)),
            Span::raw(":"),
            Span::styled(dir, Style::new().fg(theme::PATH)),
            Span::raw(name),
        ])
        .render(area, buf);
    }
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
