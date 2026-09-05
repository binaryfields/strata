use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{Action, JobOutcome, JobProgress, JobRequest};
use crate::ops::{self, Failure, Fault};
use crate::path;

const TRASH_BATCH: usize = 25;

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
        let batch_size = match self.request.action {
            Action::Trash => TRASH_BATCH,
            Action::Copy { .. } | Action::Move { .. } | Action::Delete => 1,
        };
        for batch in self.request.sources.chunks(batch_size) {
            for result in self.batch(batch) {
                match result {
                    Ok(()) => outcome.done += 1,
                    Err(Fault::Failed(failures)) => outcome.failures.extend(failures),
                    Err(Fault::Cancelled) => {
                        outcome.cancelled = true;
                        return outcome;
                    }
                }
                self.tally().items += 1;
            }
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

    fn batch(&self, sources: &[PathBuf]) -> Vec<Result<(), Fault>> {
        if let Err(cancelled) = self.step(0) {
            return vec![Err(cancelled)];
        }
        let step = &mut |bytes| self.step(bytes);
        let each = |run: &mut dyn FnMut(&Path) -> Result<(), Fault>| {
            sources.iter().map(|src| run(src)).collect()
        };
        match &self.request.action {
            Action::Copy { into } => each(&mut |src| ops::copy(src, into, step)),
            Action::Move { into } => each(&mut |src| ops::move_to(src, into, step)),
            Action::Trash => ops::trash(sources, step),
            Action::Delete => each(&mut |src| ops::delete(src, step)),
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

    pub fn crashed(&self, panic: &(dyn Any + Send)) -> JobOutcome {
        let reason = match (panic.downcast_ref::<&str>(), panic.downcast_ref::<String>()) {
            (Some(reason), _) => reason,
            (None, Some(reason)) => reason.as_str(),
            (None, None) => "unknown",
        };
        let mut outcome = self.outcome();
        outcome.failures.push(Failure {
            name: self.request.action.label().to_owned(),
            message: format!("stopped unexpectedly: {reason}"),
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
