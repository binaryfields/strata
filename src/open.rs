use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::terminal::{self, Term};

pub fn in_editor(terminal: &mut Term, path: &Path) -> io::Result<Result<(), String>> {
    let (program, args) = editor_command();
    let result = terminal::with_suspended(terminal, || {
        Command::new(&program).args(&args).arg(path).status()
    })?;
    Ok(match result {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{program} exited with {status}")),
        Err(err) => Err(format!("cannot run {program}: {err}")),
    })
}

fn editor_command() -> (String, Vec<String>) {
    for var in ["VISUAL", "EDITOR"] {
        if let Some(value) = std::env::var_os(var) {
            let value = value.to_string_lossy();
            let mut parts = value.split_whitespace().map(str::to_owned);
            if let Some(program) = parts.next() {
                return (program, parts.collect());
            }
        }
    }
    ("vi".to_owned(), Vec::new())
}

pub fn in_desktop(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    const OPENER: &str = "open";
    #[cfg(not(target_os = "macos"))]
    const OPENER: &str = "xdg-open";

    let result = Command::new(OPENER)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match result {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{OPENER} exited with {status}")),
        Err(err) => Err(format!("cannot run {OPENER}: {err}")),
    }
}
