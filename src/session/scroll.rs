const SCROLL_MARGIN: usize = 3;

pub fn scroll_offset(offset: usize, selected: usize, len: usize, rows: usize) -> usize {
    if rows == 0 {
        return 0;
    }
    let padding = SCROLL_MARGIN.min(rows.saturating_sub(1) / 2);
    let top = selected.saturating_sub(padding);
    let bottom = selected.saturating_add(padding).min(len.saturating_sub(1));
    let offset = offset.min(len.saturating_sub(rows));
    if bottom >= offset + rows {
        bottom + 1 - rows
    } else if top < offset {
        top
    } else {
        offset
    }
}
