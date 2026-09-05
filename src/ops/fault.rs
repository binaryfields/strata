use std::fmt;
use std::path::Path;

use crate::path;

#[derive(Debug)]
pub enum Fault {
    Cancelled,
    Failed(Vec<Failure>),
}

impl Fault {
    pub fn at(path: &Path, err: impl fmt::Display) -> Fault {
        Fault::Failed(vec![Failure {
            name: path::file_name(path),
            message: err.to_string(),
        }])
    }

    pub fn collect<T>(
        items: impl IntoIterator<Item = T>,
        mut each: impl FnMut(T) -> Result<(), Fault>,
    ) -> Result<(), Fault> {
        let mut failures = Vec::new();
        for item in items {
            match each(item) {
                Ok(()) => {}
                Err(Fault::Failed(more)) => failures.extend(more),
                Err(Fault::Cancelled) => return Err(Fault::Cancelled),
            }
        }
        match failures.is_empty() {
            true => Ok(()),
            false => Err(Fault::Failed(failures)),
        }
    }
}

#[derive(Debug)]
pub struct Failure {
    pub name: String,
    pub message: String,
}
