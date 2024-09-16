use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::terminal::{self, Term};

const SHELL_LINE: &str = r#"strata_line=$1 strata_file=$2 strata_dir=$3
shift 3
eval "$strata_line"
strata_status=$?
printf '\npress enter to return'
read -r strata_line
exit "$strata_status"
"#;

pub fn editor(path: &Path, configured_editor: &str) -> Command {
    let (program, args) = editor_command(configured_editor);
    let mut command = Command::new(program);
    command.args(args).arg(path);
    command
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

pub fn shell(dir: &Path) -> Command {
    let program = std::env::var_os("SHELL").unwrap_or_else(|| OsString::from("sh"));
    let mut command = Command::new(program);
    command.current_dir(dir);
    command
}

pub fn shell_line(line: &str, dir: &Path, file: &Path, targets: &[PathBuf]) -> Command {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(SHELL_LINE)
        .arg("strata")
        .arg(expand(line))
        .arg(file)
        .arg(dir)
        .args(targets)
        .current_dir(dir);
    command
}

fn expand(line: &str) -> String {
    let mut script = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            script.push(c);
            continue;
        }
        match chars.next() {
            Some('f') => script.push_str("\"$strata_file\""),
            Some('s') => script.push_str("\"$@\""),
            Some('d') => script.push_str("\"$strata_dir\""),
            Some('%') | None => script.push('%'),
            Some(other) => {
                script.push('%');
                script.push(other);
            }
        }
    }
    script
}

pub fn in_foreground(terminal: &mut Term, mut command: Command) -> io::Result<Result<(), String>> {
    let program = command.get_program().to_string_lossy().into_owned();
    let result = terminal::with_suspended(terminal, || command.status())?;
    Ok(match result {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{program} exited with {status}")),
        Err(err) => Err(format!("cannot run {program}: {err}")),
    })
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
