use std::fs;
use std::io;
use std::panic;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use crossterm::cursor;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::app::{App, Control};
use crate::key::{Code, Key, Modifiers};

mod app;
mod dir;
mod key;
mod preview;
mod ui;

fn main() -> ExitCode {
    match try_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("strata: {err}");
            ExitCode::FAILURE
        }
    }
}

struct TerminalGuard;

impl TerminalGuard {
    fn new() -> io::Result<TerminalGuard> {
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen)?;
        Ok(TerminalGuard)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        restore_terminal();
    }
}

fn try_main() -> io::Result<()> {
    let mut app = App::new(start_dir()?)?;
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        restore_terminal();
        default_hook(info);
    }));
    let _guard = TerminalGuard::new()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    run(&mut terminal, &mut app)
}

fn start_dir() -> io::Result<PathBuf> {
    let cwd = std::env::current_dir()?;
    match std::env::args().nth(1) {
        None => Ok(cwd),
        Some(raw) => fs::canonicalize(cwd.join(raw)),
    }
}

fn run(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut App) -> io::Result<()> {
    let perf = std::env::var_os("STRATA_PERF").is_some();
    loop {
        let start = std::time::Instant::now();
        terminal.draw(|frame| ui::draw(frame, app))?;
        if perf {
            eprintln!("draw {}us", start.elapsed().as_micros());
        }
        app.set_page_rows(ui::page_rows(terminal.size()?.height));
        if let Event::Key(event) = event::read()? {
            let combo = match key_from_event(event) {
                Some(combo) => combo,
                None => continue,
            };
            let start = std::time::Instant::now();
            let outcome = app.handle_key(combo);
            if perf {
                eprintln!("key {}us", start.elapsed().as_micros());
            }
            match outcome {
                Control::Continue => {}
                Control::OpenEditor(path) => {
                    if let Some(err) = open_editor(terminal, &path)? {
                        app.set_status(err);
                    }
                    app.refresh();
                }
                Control::OpenExternal(path) => {
                    if let Some(err) = open_external(&path) {
                        app.set_status(err);
                    }
                }
                Control::Quit => return Ok(()),
            }
        }
    }
}

fn key_from_event(event: KeyEvent) -> Option<Key> {
    if event.kind != KeyEventKind::Press {
        return None;
    }
    let code = match event.code {
        KeyCode::Char(c) => Code::Char(c),
        KeyCode::Up => Code::Up,
        KeyCode::Down => Code::Down,
        KeyCode::Left => Code::Left,
        KeyCode::Right => Code::Right,
        KeyCode::Enter => Code::Enter,
        KeyCode::PageUp => Code::PageUp,
        KeyCode::PageDown => Code::PageDown,
        _ => return None,
    };
    Some(Key {
        mods: Modifiers {
            ctrl: event.modifiers.contains(KeyModifiers::CONTROL),
            alt: event.modifiers.contains(KeyModifiers::ALT),
            shift: event.modifiers.contains(KeyModifiers::SHIFT),
            meta: event.modifiers.contains(KeyModifiers::SUPER),
        },
        code,
    })
}

fn open_editor(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    path: &Path,
) -> io::Result<Option<String>> {
    execute!(io::stdout(), LeaveAlternateScreen)?;
    disable_raw_mode()?;
    let (program, args) = editor_command();
    let result = Command::new(&program).args(&args).arg(path).status();
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    terminal.clear()?;
    Ok(match result {
        Ok(status) if status.success() => None,
        Ok(status) => Some(format!("{program} exited with {status}")),
        Err(err) => Some(format!("cannot run {program}: {err}")),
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

fn open_external(path: &Path) -> Option<String> {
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
        Ok(status) if status.success() => None,
        Ok(status) => Some(format!("{OPENER} exited with {status}")),
        Err(err) => Some(format!("cannot run {OPENER}: {err}")),
    }
}

fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen, cursor::Show);
}
