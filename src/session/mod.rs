use std::io;
use std::path::{Path, PathBuf};

use self::inspector::Inspector;
use crate::config::Config;
use crate::files::Preview;
use crate::ops::Jobs;

pub use clipboard::Clipboard;
pub use listing::SearchOutcome;
pub use selection::{Scope, Selection, Targets};
pub use tab::Tab;

mod clipboard;
mod inspector;
mod listing;
mod pattern;
mod selection;
mod tab;

pub struct Session {
    config: Config,
    pub tab: Tab,
    pub selection: Selection,
    pub jobs: Jobs,
    status: Option<String>,
    user_host: String,
    home: Option<PathBuf>,
    clipboard: Option<Clipboard>,
    inspector: Inspector,
    pruned_at: u64,
}

impl Session {
    pub fn new(cwd: PathBuf, config: Config) -> io::Result<Session> {
        let tab = Tab::new(cwd, config.list_options())?;
        Ok(Session {
            config,
            tab,
            selection: Selection::default(),
            jobs: Jobs::default(),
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

    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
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

    pub fn settle(&mut self) {
        for outcome in self.jobs.drain_finished() {
            let mut summary = if outcome.cancelled && outcome.done < outcome.total {
                format!(
                    "cancelled - {} {}/{}",
                    outcome.kind.past_tense(),
                    outcome.done,
                    outcome.total
                )
            } else {
                format!("{} {}", outcome.kind.past_tense(), outcome.done)
            };
            if let Some(first) = outcome.failures.first() {
                summary.push_str(&format!(
                    " \u{b7} {} failed: {}: {}",
                    outcome.failures.len(),
                    first.name,
                    first.message
                ));
            }
            let _ = self.tab.reload(None);
            self.notify(summary);
        }
        self.prune_selection();
        self.inspector
            .refresh(&self.tab, self.config.preview_options());
    }

    pub fn busy(&self) -> bool {
        !self.jobs.is_empty()
    }

    pub fn resumed(&mut self, result: Result<(), String>) {
        if let Err(err) = result {
            self.notify(err);
        }
        if let Err(err) = self.tab.reload(None) {
            self.notify(err);
        }
    }

    pub fn shutdown(&mut self) {
        self.jobs.shutdown();
    }

    pub fn notify(&mut self, status: String) {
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

    fn apply_config(&mut self, next: Config) {
        let relist = next.list_options() != self.config.list_options();
        self.config = next;
        self.inspector.invalidate();
        if relist {
            if let Err(status) = self.tab.set_options(self.config.list_options()) {
                self.notify(status);
            }
        }
    }

    pub fn targets(&self) -> Targets {
        let paths = self.selection.roots();
        match self.tab.listing().cursor_entry() {
            Some(entry) if paths.is_empty() => Targets {
                paths: self.tab.cursor_path().into_iter().collect(),
                scope: Scope::Entry(entry.name.clone()),
            },
            _ => Targets {
                paths,
                scope: Scope::Selected,
            },
        }
    }

    fn prune_selection(&mut self) {
        let generation = self.tab.generation();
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

    pub fn paste(&mut self) -> Result<(), String> {
        let dest = self.tab.cwd().to_path_buf();
        let (request, cut) = match &self.clipboard {
            Some(clipboard) => (clipboard.request(dest), clipboard.is_cut()),
            None => return Err("clipboard empty - c copies, x cuts".to_owned()),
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
