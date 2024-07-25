use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::Widget;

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

pub struct Help;

impl Help {
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let mut lines = vec![Line::from(" keys").bold()];
        for (keys, what) in HELP {
            lines.push(Line::from(vec![
                Span::raw(format!(" {keys:<14}")),
                Span::styled((*what).to_owned(), Style::new().dim()),
            ]));
        }
        Text::from(lines).render(area, buf);
    }
}
