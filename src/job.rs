use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobRequest {
    pub kind: JobKind,
    pub sources: Vec<PathBuf>,
    pub dest: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
    Copy,
}

impl JobKind {
    pub fn label(self) -> &'static str {
        match self {
            JobKind::Copy => "copy",
        }
    }

    pub fn past_tense(self) -> &'static str {
        match self {
            JobKind::Copy => "copied",
        }
    }
}

pub struct JobProgress {
    pub kind: JobKind,
    pub position: usize,
    pub total: usize,
    pub item: Option<String>,
    pub queued: usize,
}

pub struct JobOutcome {
    pub kind: JobKind,
    pub done: usize,
    pub total: usize,
    pub cancelled: bool,
    pub failures: Vec<JobFailure>,
}

#[derive(Clone, Debug)]
pub struct JobFailure {
    pub name: String,
    pub message: String,
}
