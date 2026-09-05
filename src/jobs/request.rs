use std::path::PathBuf;

pub struct JobRequest {
    pub action: Action,
    pub sources: Vec<PathBuf>,
}

pub enum Action {
    Copy { into: PathBuf },
    Move { into: PathBuf },
    Trash,
    Delete,
}

impl Action {
    pub fn label(&self) -> &'static str {
        match self {
            Action::Copy { .. } => "copy",
            Action::Move { .. } => "move",
            Action::Trash => "trash",
            Action::Delete => "delete",
        }
    }

    pub fn past_tense(&self) -> &'static str {
        match self {
            Action::Copy { .. } => "copied",
            Action::Move { .. } => "moved",
            Action::Trash => "trashed",
            Action::Delete => "deleted",
        }
    }
}
