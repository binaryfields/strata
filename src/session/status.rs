use std::fmt;

use crate::error::Error;
use crate::files::{Sort, SortKey};
use crate::jobs::JobOutcome;

pub enum Status {
    HiddenFiles { shown: bool },
    Sorted { by: SortKey, reverse: bool },
    ClipboardCleared,
    JobFinished(JobOutcome),
    Message(String),
    Error(Error),
}

impl Status {
    pub fn sorted(sort: &Sort) -> Status {
        Status::Sorted {
            by: sort.by,
            reverse: sort.reverse,
        }
    }

    pub fn is_error(&self) -> bool {
        match self {
            Status::HiddenFiles { .. }
            | Status::Sorted { .. }
            | Status::ClipboardCleared
            | Status::Message(_) => false,
            Status::JobFinished(outcome) => outcome.cancelled || !outcome.failures.is_empty(),
            Status::Error(_) => true,
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Status::HiddenFiles { shown: true } => f.write_str("hidden files shown"),
            Status::HiddenFiles { shown: false } => f.write_str("hidden files hidden"),
            Status::Sorted { by, reverse } => {
                write!(f, "sort {}", by.label())?;
                if *reverse {
                    f.write_str(" rev")?;
                }
                Ok(())
            }
            Status::ClipboardCleared => f.write_str("clipboard cleared"),
            Status::JobFinished(outcome) => write!(f, "{outcome}"),
            Status::Message(text) => f.write_str(text),
            Status::Error(error) => write!(f, "{error}"),
        }
    }
}
