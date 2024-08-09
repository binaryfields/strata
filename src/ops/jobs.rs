use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use super::state::{Cancelled, JobState};
use super::walk;
use crate::job::{JobKind, JobOutcome, JobProgress, JobRequest};
use crate::path;

#[derive(Default)]
pub struct Jobs {
    running: Vec<Job>,
}

impl Jobs {
    pub fn start(&mut self, request: JobRequest) {
        let kind = request.kind();
        let item_names = request
            .sources()
            .iter()
            .map(|src| path::file_name(src))
            .collect();
        let state = Arc::new(JobState::new(request.sources().len()));
        let ctx = Arc::clone(&state);
        let thread = thread::spawn(move || {
            let _ = run(&request, &ctx);
        });
        self.running.push(Job {
            kind,
            item_names,
            state,
            thread,
        });
    }

    pub fn is_empty(&self) -> bool {
        self.running.is_empty()
    }

    pub fn progress(&self) -> Option<JobProgress> {
        let job = self.running.first()?;
        let state = &job.state;
        let done = state.items_done.load(Relaxed);
        let total = state.items_total.load(Relaxed);
        Some(JobProgress {
            kind: job.kind,
            position: (done + 1).min(total.max(1)),
            total,
            item: (!state.measuring.load(Relaxed)).then(|| job.current_item().to_owned()),
            percent: state.percent(),
            queued: self.running.len() - 1,
        })
    }

    pub fn drain_finished(&mut self) -> Vec<JobOutcome> {
        self.running
            .extract_if(.., |job| job.is_finished())
            .map(Job::join)
            .collect()
    }

    pub fn cancel_all(&mut self) {
        for job in &self.running {
            job.cancel();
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
    kind: JobKind,
    item_names: Vec<String>,
    state: Arc<JobState>,
    thread: JoinHandle<()>,
}

impl Job {
    fn current_item(&self) -> &str {
        self.item_names
            .get(self.state.items_done.load(Relaxed))
            .map(String::as_str)
            .unwrap_or("")
    }

    fn is_finished(&self) -> bool {
        self.thread.is_finished()
    }

    fn cancel(&self) {
        self.state.cancel.store(true, Relaxed);
    }

    fn join(self) -> JobOutcome {
        let _ = self.thread.join();
        JobOutcome {
            kind: self.kind,
            done: self.state.items_done.load(Relaxed),
            total: self.state.items_total.load(Relaxed),
            cancelled: self.state.cancel.load(Relaxed),
            failures: self
                .state
                .failures
                .lock()
                .map(|failures| failures.clone())
                .unwrap_or_default(),
        }
    }
}

fn run(request: &JobRequest, ctx: &JobState) -> Result<(), Cancelled> {
    match request {
        JobRequest::Copy { sources, dest } => copy(sources, dest, ctx),
        JobRequest::Move { sources, dest } => mv(sources, dest, ctx),
        JobRequest::Trash { sources } => trash(sources, ctx),
        JobRequest::Delete { sources } => delete(sources, ctx),
    }
}

fn copy(sources: &[PathBuf], dest: &Path, ctx: &JobState) -> Result<(), Cancelled> {
    ctx.set_measuring(true);
    let mut total = 0;
    for src in sources {
        total += walk::size(src, ctx)?;
    }
    ctx.add_total_bytes(total);
    ctx.set_measuring(false);
    let mut buf = vec![0u8; walk::CHUNK_SIZE];
    for src in sources {
        ctx.check_cancelled()?;
        if let Some(dest) = destination(src, dest, ctx) {
            walk::copy(src, &walk::next_available(&dest), &mut buf, ctx)?;
        }
        ctx.finish_item();
    }
    Ok(())
}

fn mv(sources: &[PathBuf], dest: &Path, ctx: &JobState) -> Result<(), Cancelled> {
    let mut buf = None;
    for src in sources {
        ctx.check_cancelled()?;
        if let Some(dest) = destination(src, dest, ctx) {
            let dest = walk::next_available(&dest);
            match fs::rename(src, &dest) {
                Ok(()) => {}
                Err(err) if err.kind() == ErrorKind::CrossesDevices => copy_then_delete(
                    src,
                    &dest,
                    buf.get_or_insert_with(|| vec![0u8; walk::CHUNK_SIZE]),
                    ctx,
                )?,
                Err(err) => ctx.fail(src, err),
            }
        }
        ctx.finish_item();
    }
    Ok(())
}

fn trash(sources: &[PathBuf], ctx: &JobState) -> Result<(), Cancelled> {
    for src in sources {
        ctx.check_cancelled()?;
        if let Err(err) = ::trash::delete(src) {
            ctx.fail(src, err);
        }
        ctx.finish_item();
    }
    Ok(())
}

fn delete(sources: &[PathBuf], ctx: &JobState) -> Result<(), Cancelled> {
    for src in sources {
        ctx.check_cancelled()?;
        walk::remove(src, ctx);
        ctx.finish_item();
    }
    Ok(())
}

fn destination(src: &Path, dir: &Path, ctx: &JobState) -> Option<PathBuf> {
    let dest = match src.file_name() {
        Some(base) => dir.join(base),
        None => {
            ctx.fail(src, "no file name");
            return None;
        }
    };
    if dest == src {
        ctx.fail(src, "source and destination are the same");
    } else if dest.starts_with(src) {
        ctx.fail(src, "destination is inside the source");
    } else {
        return Some(dest);
    }
    None
}

fn copy_then_delete(
    src: &Path,
    dest: &Path,
    buf: &mut [u8],
    ctx: &JobState,
) -> Result<(), Cancelled> {
    let bytes = walk::size(src, ctx)?;
    ctx.add_total_bytes(bytes);
    let before = ctx.failure_count();
    walk::copy(src, dest, buf, ctx)?;
    if ctx.failure_count() == before {
        walk::remove(src, ctx);
    } else {
        ctx.fail(src, "copy incomplete, source kept");
    }
    Ok(())
}
