use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::terminal::{self, Term};

pub fn in_editor(
    terminal: &mut Term,
    path: &Path,
    configured_editor: &str,
) -> io::Result<Result<(), String>> {
    let (program, args) = editor_command(configured_editor);
    let result = terminal::with_suspended(terminal, || {
        Command::new(&program).args(&args).arg(path).status()
    })?;
    Ok(match result {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{program} exited with {status}")),
        Err(err) => Err(format!("cannot run {program}: {err}")),
    })
}

fn editor_command(configured_editor: &str) -> (String, Vec<String>) {
    let from_env = ["VISUAL", "EDITOR"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|value| value.to_string_lossy().into_owned());
    for line in std::iter::once(configured_editor.to_owned()).chain(from_env) {
        let mut parts = line.split_whitespace().map(str::to_owned);
        if let Some(program) = parts.next() {
            return (program, parts.collect());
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
