use std::sync::Arc;
use std::thread::{self, JoinHandle};

use self::worker::Worker;

pub use report::{JobOutcome, JobProgress};
pub use request::{Action, JobRequest};

mod report;
mod request;
mod worker;

#[derive(Default)]
pub struct Jobs {
    running: Vec<Job>,
}

impl Jobs {
    pub fn start(&mut self, request: JobRequest) {
        let worker = Arc::new(Worker::new(request));
        let thread = thread::spawn({
            let worker = Arc::clone(&worker);
            move || worker.run()
        });
        self.running.push(Job { worker, thread });
    }

    pub fn is_empty(&self) -> bool {
        self.running.is_empty()
    }

    pub fn len(&self) -> usize {
        self.running.len()
    }

    pub fn progress(&self) -> Option<JobProgress> {
        let job = self.running.first()?;
        Some(job.worker.progress(self.running.len() - 1))
    }

    pub fn drain_finished(&mut self) -> Vec<JobOutcome> {
        self.running
            .extract_if(.., |job| job.thread.is_finished())
            .map(Job::join)
            .collect()
    }

    pub fn cancel_all(&mut self) {
        for job in &self.running {
            job.worker.cancel();
        }
    }

    pub fn shutdown(&mut self) {
        self.cancel_all();
        for job in std::mem::take(&mut self.running) {
            job.join();
        }
    }
}

struct Job {
    worker: Arc<Worker>,
    thread: JoinHandle<JobOutcome>,
}

impl Job {
    fn join(self) -> JobOutcome {
        self.thread
            .join()
            .unwrap_or_else(|panic| self.worker.crashed(&*panic))
    }
}
