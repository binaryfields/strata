use std::fmt;

use crate::error::Error;
use crate::job::JobOutcome;

pub enum Status {
    ClipboardCleared,
    JobFinished(JobOutcome),
    Error(Error),
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Status::ClipboardCleared => f.write_str("clipboard cleared"),
            Status::JobFinished(outcome) => write!(f, "{outcome}"),
            Status::Error(error) => write!(f, "{error}"),
        }
    }
}
