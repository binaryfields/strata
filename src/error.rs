use std::fmt;
use std::path::PathBuf;

pub enum Error {
    BinaryFile,
    ClipboardEmpty,
    NoMatch(String),
    NameTaken(String),
    CannotOpen { path: PathBuf, error: String },
    Failed { action: &'static str, error: String },
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::BinaryFile => f.write_str("binary - o opens it"),
            Error::ClipboardEmpty => f.write_str("clipboard empty - c copies, x cuts"),
            Error::NoMatch(pattern) => write!(f, "no match: {pattern}"),
            Error::NameTaken(name) => write!(f, "exists: {name}"),
            Error::CannotOpen { path, error } => {
                write!(f, "cannot open {}: {error}", path.display())
            }
            Error::Failed { action, error } => write!(f, "{action}: {error}"),
            Error::Other(text) => f.write_str(text),
        }
    }
}
