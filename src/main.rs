use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

mod app;
mod commands;
mod config;
mod error;
mod files;
mod job;
mod key;
mod open;
mod ops;
mod path;
mod session;
mod terminal;
mod text;
mod ui;

const USAGE: &str = "usage: strata [<dir>] [--init-config]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match dispatch(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("strata: {err}");
            ExitCode::FAILURE
        }
    }
}

fn dispatch(args: &[String]) -> Result<(), String> {
    match args {
        [] => run_tui(None),
        [flag] if flag == "--init-config" => init_config(),
        [dir] if !dir.starts_with('-') => run_tui(Some(dir)),
        [other, ..] => Err(format!("unknown argument {other}\n{USAGE}")),
    }
}

fn run_tui(dir: Option<&str>) -> Result<(), String> {
    let (config, notice) = match config::load(&config::path()) {
        Ok(config) => (config, None),
        Err(err) => (
            config::Config::default(),
            Some(format!("config: {err} - using defaults")),
        ),
    };
    let cwd = start_dir(dir)?;
    app::run(cwd, config, notice).map_err(|err| err.to_string())
}

fn start_dir(dir: Option<&str>) -> Result<PathBuf, String> {
    let cwd = std::env::current_dir().map_err(|err| err.to_string())?;
    match dir {
        None => Ok(cwd),
        Some(raw) => {
            let path = cwd.join(raw);
            let real =
                fs::canonicalize(&path).map_err(|err| format!("{}: {err}", path.display()))?;
            match real.is_dir() {
                true => Ok(real),
                false => Err(format!("{} is not a directory", real.display())),
            }
        }
    }
}

fn init_config() -> Result<(), String> {
    let path = config::path();
    if path.exists() {
        println!("config already exists: {}", path.display());
        return Ok(());
    }
    path.parent()
        .map(fs::create_dir_all)
        .unwrap_or(Ok(()))
        .and_then(|()| fs::write(&path, config::TEMPLATE))
        .map_err(|err| format!("cannot write {}: {err}", path.display()))?;
    println!("wrote {}", path.display());
    Ok(())
}
