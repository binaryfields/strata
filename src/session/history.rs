use std::collections::VecDeque;

const HISTORY_LIMIT: usize = 64;

#[derive(Default)]
pub struct History {
    lines: VecDeque<String>,
}

impl History {
    pub fn push(&mut self, line: &str) {
        if self.lines.back().map(String::as_str) == Some(line) {
            return;
        }
        self.lines.push_back(line.to_owned());
        if self.lines.len() > HISTORY_LIMIT {
            self.lines.pop_front();
        }
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn nth_back(&self, n: usize) -> Option<&str> {
        self.lines.iter().rev().nth(n).map(String::as_str)
    }
}
