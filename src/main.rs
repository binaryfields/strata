use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

mod app;
mod dir;
mod key;
mod open;
mod preview;
mod terminal;
mod ui;

fn main() -> ExitCode {
    match start_dir().and_then(app::run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("strata: {err}");
            ExitCode::FAILURE
        }
    }
}

fn start_dir() -> io::Result<PathBuf> {
    let cwd = std::env::current_dir()?;
    match std::env::args().nth(1) {
        None => Ok(cwd),
        Some(raw) => fs::canonicalize(cwd.join(raw)),
    }
}
