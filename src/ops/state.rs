use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

use crate::job::JobFailure;
use crate::path;

#[derive(Default)]
pub struct JobState {
    pub items_total: AtomicUsize,
    pub items_done: AtomicUsize,
    pub bytes_total: AtomicU64,
    pub bytes_done: AtomicU64,
    pub measuring: AtomicBool,
    pub cancel: AtomicBool,
    pub failures: Mutex<Vec<JobFailure>>,
}

impl JobState {
    pub fn new(items_total: usize) -> JobState {
        JobState {
            items_total: AtomicUsize::new(items_total),
            ..JobState::default()
        }
    }

    pub fn check_cancelled(&self) -> Result<(), Cancelled> {
        if self.is_cancelled() {
            Err(Cancelled)
        } else {
            Ok(())
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }

    pub fn set_measuring(&self, measuring: bool) {
        self.measuring.store(measuring, Relaxed);
    }

    pub fn add_total_bytes(&self, n: u64) {
        self.bytes_total.fetch_add(n, Relaxed);
    }

    pub fn add_done_bytes(&self, n: u64) {
        self.bytes_done.fetch_add(n, Relaxed);
    }

    pub fn finish_item(&self) {
        self.items_done.fetch_add(1, Relaxed);
    }

    pub fn percent(&self) -> u8 {
        let bytes_total = self.bytes_total.load(Relaxed);
        let items_total = self.items_total.load(Relaxed);
        let ratio = if bytes_total > 0 {
            self.bytes_done.load(Relaxed) as f64 / bytes_total as f64
        } else if items_total > 0 {
            self.items_done.load(Relaxed) as f64 / items_total as f64
        } else {
            0.0
        };
        (ratio * 100.0).clamp(0.0, 100.0) as u8
    }

    pub fn fail(&self, path: &Path, err: impl fmt::Display) {
        if let Ok(mut list) = self.failures.lock() {
            list.push(JobFailure {
                name: path::file_name(path),
                message: err.to_string(),
            });
        }
    }

    pub fn failure_count(&self) -> usize {
        self.failures.lock().map_or(0, |failures| failures.len())
    }
}

#[derive(Debug)]
pub struct Cancelled;
