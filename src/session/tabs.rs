use std::io;
use std::path::PathBuf;

use super::tab::Tab;
use crate::error::Error;
use crate::files::ListOptions;

pub struct Tabs {
    tabs: Vec<Tab>,
    active: usize,
}

impl Tabs {
    pub fn new(cwd: PathBuf, options: ListOptions) -> io::Result<Tabs> {
        let tab = Tab::new(cwd, options, None)?;
        Ok(Tabs {
            tabs: vec![tab],
            active: 0,
        })
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active(&self) -> &Tab {
        &self.tabs[self.active]
    }

    pub fn active_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Tab> {
        self.tabs.iter()
    }

    pub fn open(&mut self) -> Result<(), Error> {
        let tab = self.active().duplicate()?;
        self.active += 1;
        self.tabs.insert(self.active, tab);
        Ok(())
    }

    pub fn close(&mut self) -> Result<(), Error> {
        if self.tabs.len() == 1 {
            return Err(Error::LastTab);
        }
        self.tabs.remove(self.active);
        self.active = self.active.min(self.tabs.len() - 1);
        self.active_mut().reload(None)
    }

    pub fn switch_by(&mut self, delta: isize) -> Result<(), Error> {
        let len = self.tabs.len() as isize;
        let index = (self.active as isize + delta).rem_euclid(len);
        self.switch_to(index as usize)
    }

    pub fn switch_to(&mut self, index: usize) -> Result<(), Error> {
        if index >= self.tabs.len() || index == self.active {
            return Ok(());
        }
        self.active = index;
        self.active_mut().reload(None)
    }

    pub fn set_options(&mut self, options: &ListOptions) {
        for tab in &mut self.tabs {
            tab.set_options(options.clone());
        }
        let _ = self.active_mut().reload(None);
    }
}
