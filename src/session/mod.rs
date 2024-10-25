use std::io;
use std::path::{Path, PathBuf};

use self::inspector::Inspector;
use crate::config::Config;
use crate::error::Error;
use crate::files::{Ownership, Preview};
use crate::ops::Jobs;

pub use clipboard::Clipboard;
pub use history::History;
pub use scroll::scroll_offset;
pub use selection::{Scope, Selection, Targets};
pub use status::Status;
pub use tab::Tab;
pub use tabs::Tabs;

mod clipboard;
mod history;
mod inspector;
mod listing;
mod pattern;
mod scroll;
mod selection;
mod status;
mod tab;
mod tabs;

pub struct Session {
    config: Config,
    pub tabs: Tabs,
    pub selection: Selection,
    pub jobs: Jobs,
    pub history: History,
    status: Option<Status>,
    user_host: String,
    home: Option<PathBuf>,
    clipboard: Option<Clipboard>,
    inspector: Inspector,
    pruned_at: u64,
}

impl Session {
    pub fn new(cwd: PathBuf, config: Config) -> io::Result<Session> {
        let tabs = Tabs::new(cwd, config.list_options())?;
        Ok(Session {
            config,
            tabs,
            selection: Selection::default(),
            jobs: Jobs::default(),
            history: History::default(),
            status: None,
            user_host: user_host(),
            home: std::env::home_dir(),
            clipboard: None,
            inspector: Inspector::default(),
            pruned_at: 0,
        })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn tab(&self) -> &Tab {
        self.tabs.active()
    }

    pub fn tab_mut(&mut self) -> &mut Tab {
        self.tabs.active_mut()
    }

    pub fn status(&self) -> Option<&Status> {
        self.status.as_ref()
    }

    pub fn user_host(&self) -> &str {
        &self.user_host
    }

    pub fn home(&self) -> Option<&Path> {
        self.home.as_deref()
    }

    pub fn clipboard(&self) -> Option<&Clipboard> {
        self.clipboard.as_ref()
    }

    pub fn preview(&self) -> &Preview {
        self.inspector.preview()
    }

    pub fn ownership(&self) -> Option<&Ownership> {
        self.inspector.ownership()
    }

    pub fn settle(&mut self) {
        for outcome in self.jobs.drain_finished() {
            let _ = self.tabs.active_mut().reload(None);
            self.notify(Status::JobFinished(outcome));
        }
        self.prune_selection();
        self.inspector
            .refresh(self.tabs.active(), self.config.preview_options());
    }

    pub fn busy(&self) -> bool {
        !self.jobs.is_empty()
    }

    pub fn resumed(&mut self, result: Result<(), String>) {
        self.report(result.map_err(Error::Other));
        let reloaded = self.tabs.active_mut().reload(None);
        self.report(reloaded);
    }

    pub fn shutdown(&mut self) {
        self.jobs.shutdown();
    }

    pub fn report(&mut self, result: Result<(), Error>) {
        if let Err(error) = result {
            self.notify(Status::Error(error));
        }
    }

    pub fn notify(&mut self, status: Status) {
        self.status = Some(status);
    }

    pub fn clear_status(&mut self) {
        self.status = None;
    }

    pub fn update_config(&mut self, change: impl FnOnce(&mut Config)) {
        let mut next = self.config.clone();
        change(&mut next);
        self.apply_config(next);
    }

    pub fn try_update_config(
        &mut self,
        change: impl FnOnce(&mut Config) -> Result<(), String>,
    ) -> Result<(), Error> {
        let mut next = self.config.clone();
        change(&mut next).map_err(Error::Other)?;
        self.apply_config(next);
        Ok(())
    }

    fn apply_config(&mut self, next: Config) {
        let status = if next.ui.show_hidden != self.config.ui.show_hidden {
            Some(Status::HiddenFiles {
                shown: next.ui.show_hidden,
            })
        } else if next.sort != self.config.sort {
            Some(Status::sorted(&next.sort))
        } else {
            None
        };
        let relist = next.list_options() != self.config.list_options();
        self.config = next;
        self.inspector.invalidate();
        if relist {
            self.tabs.set_options(&self.config.list_options());
        }
        if let Some(status) = status {
            self.notify(status);
        }
    }

    pub fn targets(&self) -> Targets {
        let paths = self.selection.roots();
        let tab = self.tabs.active();
        match tab.listing().cursor_entry() {
            Some(entry) if paths.is_empty() => Targets {
                paths: tab.cursor_path().into_iter().collect(),
                scope: Scope::Entry(entry.name.clone()),
            },
            _ => Targets {
                paths,
                scope: Scope::Selected,
            },
        }
    }

    fn prune_selection(&mut self) {
        let generation = self.tabs.active().generation();
        if self.pruned_at != generation {
            self.selection.prune_missing();
            self.pruned_at = generation;
        }
    }

    pub fn set_clipboard(&mut self, paths: Vec<PathBuf>, cut: bool) {
        if paths.is_empty() {
            return;
        }
        self.clipboard = Some(Clipboard::new(paths, cut));
    }

    pub fn paste(&mut self) -> Result<(), Error> {
        let dest = self.tabs.active().cwd().to_path_buf();
        let (request, cut) = match &self.clipboard {
            Some(clipboard) => (clipboard.request(dest), clipboard.is_cut()),
            None => return Err(Error::ClipboardEmpty),
        };
        if cut {
            self.clipboard = None;
        }
        self.jobs.start(request);
        Ok(())
    }

    pub fn clear_clipboard(&mut self) {
        self.clipboard = None;
    }
}

fn user_host() -> String {
    let user = whoami::username();
    let host = whoami::fallible::hostname().unwrap_or_else(|_| "localhost".to_owned());
    format!("{user}@{host}")
}
