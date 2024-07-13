use std::ffi::OsStr;

pub fn matches_filter(name: &OsStr, lowered: &str) -> bool {
    name.to_string_lossy().to_lowercase().contains(lowered)
}

pub fn matches_search(name: &OsStr, pattern: &str) -> bool {
    let lossy = name.to_string_lossy();
    if pattern.chars().any(char::is_uppercase) {
        lossy.contains(pattern)
    } else {
        lossy.to_lowercase().contains(pattern)
    }
}
