use std::io;
use std::path::PathBuf;

use super::tab::Tab;
use crate::files::ListOptions;

pub struct Tabs {
    tabs: Vec<Tab>,
    active: usize,
}

impl Tabs {
    pub fn new(cwd: PathBuf, options: ListOptions) -> io::Result<Tabs> {
        let tab = Tab::new(cwd, options)?;
        Ok(Tabs {
            tabs: vec![tab],
            active: 0,
        })
    }

    pub fn active(&self) -> &Tab {
        &self.tabs[self.active]
    }

    pub fn active_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    pub fn set_options(&mut self, options: &ListOptions) {
        for tab in &mut self.tabs {
            tab.set_options(options.clone());
        }
        let _ = self.active_mut().reload(None);
    }
}
