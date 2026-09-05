use std::time::SystemTime;

use chrono::{DateTime, Local};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const UNITS: [&str; 4] = ["K", "M", "G", "T"];
const TIME_FORMAT: &str = "%Y-%m-%d %H:%M";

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

pub fn split_at_width(s: &str, max: usize) -> (&str, &str) {
    let first = s.graphemes(true).next().map_or(0, str::len);
    s.split_at(fitting_len(s, max).max(first))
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
    match scale(bytes) {
        Some((value, unit)) => format!("{value:.1} {unit}iB"),
        None => format!("{bytes} B"),
    }
}

pub fn format_size_compact(bytes: u64) -> String {
    match scale(bytes) {
        Some((value, unit)) if value < 10.0 => format!("{value:.1}{unit}"),
        Some((value, unit)) => format!("{}{unit}", value.round()),
        None => format!("{bytes}B"),
    }
}

fn scale(bytes: u64) -> Option<(f64, &'static str)> {
    if bytes < 1024 {
        return None;
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    Some((value, UNITS[unit]))
}

pub fn format_time(time: SystemTime) -> String {
    let stamp: DateTime<Local> = time.into();
    stamp.format(TIME_FORMAT).to_string()
}
