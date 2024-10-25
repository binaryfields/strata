use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::widgets::Widget;

use self::list::FileList;
use self::marker::Markers;
use self::preview::PreviewPane;
use crate::session::{scroll_offset, Session};
use crate::ui::theme;

pub use marker::Marker;

mod list;
mod marker;
mod preview;

const THREE_PANE_MIN_WIDTH: u16 = 80;

pub struct Browse<'a> {
    pub session: &'a Session,
}

impl Widget for Browse<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let session = self.session;
        let tab = session.tab();
        let listing = tab.listing();
        let markers = Markers {
            selection: &session.selection,
            clipboard: session.clipboard(),
        };
        let (parent_area, current_area, preview_area) = pane_areas(area, session.config().ui.ratio);
        if let (Some(area), Some(entries), Some(dir)) =
            (parent_area, tab.parent(), tab.cwd().parent())
        {
            let rows = area.height as usize;
            let parent_cursor = tab.parent_cursor();
            let offset = parent_cursor.map_or(0, |parent_cursor| {
                scroll_offset(0, parent_cursor, entries.len(), rows)
            });
            FileList {
                entries,
                rows: None,
                dir,
                cursor: parent_cursor,
                offset,
                highlight: theme::PARENT_CURSOR,
                markers,
                details: false,
            }
            .render(area, buf);
        }
        FileList {
            entries: listing.entries(),
            rows: Some(listing.visible()),
            dir: tab.cwd(),
            cursor: listing.cursor(),
            offset: listing.offset(),
            highlight: theme::CURSOR,
            markers,
            details: false,
        }
        .render(current_area, buf);
        PreviewPane {
            preview: session.preview(),
            markers,
        }
        .render(preview_area, buf);
    }
}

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
