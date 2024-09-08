use std::fmt;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobRequest {
    Copy {
        sources: Vec<PathBuf>,
        dest: PathBuf,
    },
    Move {
        sources: Vec<PathBuf>,
        dest: PathBuf,
    },
    Trash {
        sources: Vec<PathBuf>,
    },
    Delete {
        sources: Vec<PathBuf>,
    },
}

impl JobRequest {
    pub fn kind(&self) -> JobKind {
        match self {
            JobRequest::Copy { .. } => JobKind::Copy,
            JobRequest::Move { .. } => JobKind::Move,
            JobRequest::Trash { .. } => JobKind::Trash,
            JobRequest::Delete { .. } => JobKind::Delete,
        }
    }

    pub fn sources(&self) -> &[PathBuf] {
        match self {
            JobRequest::Copy { sources, .. }
            | JobRequest::Move { sources, .. }
            | JobRequest::Trash { sources }
            | JobRequest::Delete { sources } => sources,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    Copy,
    Move,
    Trash,
    Delete,
}

impl JobKind {
    pub fn label(self) -> &'static str {
        match self {
            JobKind::Copy => "copy",
            JobKind::Move => "move",
            JobKind::Trash => "trash",
            JobKind::Delete => "delete",
        }
    }

    pub fn past_tense(self) -> &'static str {
        match self {
            JobKind::Copy => "copied",
            JobKind::Move => "moved",
            JobKind::Trash => "trashed",
            JobKind::Delete => "deleted",
        }
    }
}

pub struct JobProgress {
    pub kind: JobKind,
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
            self.kind.label(),
            self.position,
            self.total
        )?;
        if self.queued > 0 {
            write!(f, " \u{b7} +{}", self.queued)?;
        }
        Ok(())
    }
}

pub struct JobOutcome {
    pub kind: JobKind,
    pub done: usize,
    pub total: usize,
    pub cancelled: bool,
    pub failures: Vec<JobFailure>,
}

impl fmt::Display for JobOutcome {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.cancelled && self.done < self.total {
            write!(
                f,
                "cancelled - {} {}/{}",
                self.kind.past_tense(),
                self.done,
                self.total
            )?;
        } else {
            write!(f, "{} {}", self.kind.past_tense(), self.done)?;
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

#[derive(Clone, Debug)]
pub struct JobFailure {
    pub name: String,
    pub message: String,
}
