use std::io;
use std::panic;
use std::thread;
use std::time::Duration;

use crossterm::event::{
    self, DisableBracketedPaste, EnableBracketedPaste, Event as TermEvent, KeyCode, KeyEvent,
    KeyEventKind, KeyModifiers,
};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::{cursor, execute};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::key::{Code, Event, Key, Modifiers};

pub struct TerminalGuard;

impl TerminalGuard {
    pub fn new() -> io::Result<TerminalGuard> {
        let default_hook = panic::take_hook();
        let ui_thread = thread::current().id();
        panic::set_hook(Box::new(move |info| {
            if thread::current().id() == ui_thread {
                restore();
                default_hook(info);
            }
        }));
        setup()?;
        Ok(TerminalGuard)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        restore();
    }
}

pub type Term = Terminal<CrosstermBackend<io::Stdout>>;

pub fn open() -> io::Result<Term> {
    Terminal::new(CrosstermBackend::new(io::stdout()))
}

pub fn next_event(timeout: Option<Duration>) -> io::Result<Option<Event>> {
    if let Some(timeout) = timeout {
        if !event::poll(timeout)? {
            return Ok(None);
        }
    }
    match event::read()? {
        TermEvent::Key(event) => Ok(key_from_event(event).map(Event::Key)),
        TermEvent::Paste(text) => Ok(Some(Event::Paste(text))),
        _ => Ok(None),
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
        KeyCode::Esc => Code::Esc,
        KeyCode::Backspace => Code::Backspace,
        KeyCode::Delete => Code::Delete,
        KeyCode::Tab => Code::Tab,
        KeyCode::BackTab => Code::BackTab,
        KeyCode::Home => Code::Home,
        KeyCode::End => Code::End,
        KeyCode::PageUp => Code::PageUp,
        KeyCode::PageDown => Code::PageDown,
        KeyCode::F(n) => Code::F(n),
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

pub fn with_suspended<T>(terminal: &mut Term, body: impl FnOnce() -> T) -> io::Result<T> {
    restore();
    let out = body();
    setup()?;
    terminal.clear()?;
    Ok(out)
}

pub fn restore() {
    let _ = disable_raw_mode();
    let _ = execute!(
        io::stdout(),
        DisableBracketedPaste,
        LeaveAlternateScreen,
        cursor::Show
    );
}

fn setup() -> io::Result<()> {
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen, EnableBracketedPaste)?;
    Ok(())
}
