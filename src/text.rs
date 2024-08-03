use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub fn display_width(s: &str) -> usize {
    s.graphemes(true).map(UnicodeWidthStr::width).sum()
}

pub fn truncate_to_width(s: &str, max: usize) -> String {
    if display_width(s) <= max {
        return s.to_owned();
    }
    if max == 0 {
        return String::new();
    }
    format!("{}~", &s[..fitting_len(s, max - 1)])
}

fn fitting_len(s: &str, max: usize) -> usize {
    let mut used = 0;
    s.grapheme_indices(true)
        .find(|(_, grapheme)| {
            used += grapheme.width();
            used > max
        })
        .map_or(s.len(), |(i, _)| i)
}

pub fn format_size(bytes: u64) -> String {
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
