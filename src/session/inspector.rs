use std::path::PathBuf;

use super::Tab;
use crate::files::{Ownership, Preview, PreviewOptions};

#[derive(Default)]
pub struct Inspector {
    key: Option<(PathBuf, u64)>,
    preview: Preview,
    ownership: Option<Ownership>,
}

impl Inspector {
    pub fn preview(&self) -> &Preview {
        &self.preview
    }

    pub fn ownership(&self) -> Option<&Ownership> {
        self.ownership.as_ref()
    }

    pub fn refresh(&mut self, tab: &Tab, options: Option<PreviewOptions>) {
        let (entry, path) = match (tab.listing().cursor_entry(), tab.cursor_path()) {
            (Some(entry), Some(path)) => (entry, path),
            _ => {
                *self = Inspector::default();
                return;
            }
        };
        let key = (path, tab.generation());
        if self.key.as_ref() == Some(&key) {
            return;
        }
        self.preview = match &options {
            Some(options) => Preview::read(key.0.clone(), entry, options),
            None => Preview::default(),
        };
        self.ownership = Some(Ownership::lookup(entry.stat.uid, entry.stat.gid));
        self.key = Some(key);
    }

    pub fn invalidate(&mut self) {
        self.key = None;
    }
}
