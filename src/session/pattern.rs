use std::ffi::OsStr;

pub fn matches_filter(name: &OsStr, lowered: &str) -> bool {
    name.to_string_lossy().to_lowercase().contains(lowered)
}

pub fn matches_search(name: &OsStr, pattern: &str) -> bool {
    smart_case(name, pattern).contains(pattern)
}

pub fn matches_glob(name: &OsStr, pattern: &str) -> bool {
    let name: Vec<char> = smart_case(name, pattern).chars().collect();
    let pattern: Vec<char> = pattern.chars().collect();
    let (mut n, mut p) = (0, 0);
    let mut resume = None;
    while n < name.len() {
        match pattern.get(p) {
            Some('*') => {
                resume = Some((p + 1, n));
                p += 1;
            }
            Some(&c) if c == '?' || c == name[n] => {
                p += 1;
                n += 1;
            }
            _ => match resume {
                Some((star, from)) => {
                    resume = Some((star, from + 1));
                    p = star;
                    n = from + 1;
                }
                None => return false,
            },
        }
    }
    pattern[p..].iter().all(|&c| c == '*')
}

fn smart_case(name: &OsStr, pattern: &str) -> String {
    let lossy = name.to_string_lossy();
    match pattern.chars().any(char::is_uppercase) {
        true => lossy.into_owned(),
        false => lossy.to_lowercase(),
    }
}
