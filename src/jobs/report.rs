use std::fmt;

use crate::ops::Failure;

pub struct JobProgress {
    pub label: &'static str,
    pub position: usize,
    pub total: usize,
    pub item: Option<String>,
    pub percent: u8,
    pub queued: usize,
}

impl fmt::Display for JobProgress {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let label = match &self.item {
            Some(item) => item.as_str(),
            None => "measuring",
        };
        write!(
            f,
            "{} {}/{} \u{b7} {label} \u{b7} :cancel stops",
            self.label, self.position, self.total
        )?;
        if self.queued > 0 {
            write!(f, " \u{b7} +{}", self.queued)?;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct JobOutcome {
    pub verb: &'static str,
    pub done: usize,
    pub total: usize,
    pub cancelled: bool,
    pub failures: Vec<Failure>,
}

impl fmt::Display for JobOutcome {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.cancelled {
            write!(f, "cancelled - {} {}/{}", self.verb, self.done, self.total)?;
        } else {
            write!(f, "{} {}", self.verb, self.done)?;
        }
        if let Some(first) = self.failures.first() {
            write!(
                f,
                " \u{b7} {} failed: {}: {}",
                self.failures.len(),
                first.name,
                first.message
            )?;
        }
        Ok(())
    }
}
