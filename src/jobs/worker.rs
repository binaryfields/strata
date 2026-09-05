use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{Action, JobOutcome, JobProgress, JobRequest};
use crate::ops::{self, Failure, Fault};
use crate::path;

pub struct Worker {
    request: JobRequest,
    cancel: AtomicBool,
    tally: Mutex<Tally>,
}

impl Worker {
    pub fn new(request: JobRequest) -> Worker {
        Worker {
            request,
            cancel: AtomicBool::new(false),
            tally: Mutex::default(),
        }
    }

    // ---- Running ----

    pub fn run(&self) -> JobOutcome {
        let mut outcome = self.outcome();
        if self.measure().is_err() {
            outcome.cancelled = true;
            return outcome;
        }
        for src in &self.request.sources {
            match self.item(src) {
                Ok(()) => outcome.done += 1,
                Err(Fault::Failed(failures)) => outcome.failures.extend(failures),
                Err(Fault::Cancelled) => {
                    outcome.cancelled = true;
                    break;
                }
            }
            self.tally().items += 1;
        }
        outcome
    }

    fn measure(&self) -> Result<(), Fault> {
        self.tally().measuring = true;
        let mut total = 0;
        for src in &self.request.sources {
            let copied = match &self.request.action {
                Action::Copy { .. } => true,
                Action::Move { into } => ops::needs_copy(src, into),
                Action::Trash | Action::Delete => false,
            };
            if copied {
                total += ops::size(src, &mut |_| self.step(0))?;
            }
        }
        let mut tally = self.tally();
        tally.bytes_total = total;
        tally.measuring = false;
        Ok(())
    }

    fn item(&self, src: &Path) -> Result<(), Fault> {
        self.step(0)?;
        let step = &mut |bytes| self.step(bytes);
        match &self.request.action {
            Action::Copy { into } => ops::copy(src, into, step),
            Action::Move { into } => ops::move_to(src, into, step),
            Action::Trash => ops::trash(src),
            Action::Delete => ops::delete(src, step),
        }
    }

    fn step(&self, bytes: u64) -> Result<(), Fault> {
        if self.cancel.load(Relaxed) {
            return Err(Fault::Cancelled);
        }
        if bytes > 0 {
            self.tally().bytes += bytes;
        }
        Ok(())
    }

    // ---- Watching ----

    pub fn cancel(&self) {
        self.cancel.store(true, Relaxed);
    }

    pub fn progress(&self, queued: usize) -> JobProgress {
        let tally = self.tally();
        let total = self.request.sources.len();
        let current = self.request.sources.get(tally.items);
        JobProgress {
            label: self.request.action.label(),
            position: (tally.items + 1).min(total.max(1)),
            total,
            item: (!tally.measuring)
                .then(|| current.map(|src| path::file_name(src)).unwrap_or_default()),
            percent: tally.percent(total),
            queued,
        }
    }

    pub fn crashed(&self) -> JobOutcome {
        let mut outcome = self.outcome();
        outcome.failures.push(Failure {
            name: self.request.action.label().to_owned(),
            message: "stopped unexpectedly".to_owned(),
        });
        outcome
    }

    fn outcome(&self) -> JobOutcome {
        JobOutcome {
            verb: self.request.action.past_tense(),
            done: 0,
            total: self.request.sources.len(),
            cancelled: false,
            failures: Vec::new(),
        }
    }

    fn tally(&self) -> MutexGuard<'_, Tally> {
        self.tally.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Default)]
struct Tally {
    items: usize,
    bytes: u64,
    bytes_total: u64,
    measuring: bool,
}

impl Tally {
    fn percent(&self, items_total: usize) -> u8 {
        let (done, total) = match self.bytes_total {
            0 => (self.items as u64, items_total as u64),
            total => (self.bytes, total),
        };
        (done * 100 / total.max(1)).min(100) as u8
    }
}
