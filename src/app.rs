use std::io;
use std::path::PathBuf;
use std::time::Duration;

use crate::commands::{self, files, nav, programs, prompt, view, Control, Cx};
use crate::config::Config;
use crate::error::Error;
use crate::key::{Code, Key, Modifiers};
use crate::open;
use crate::session::{Session, Status};
use crate::terminal::{self, TerminalGuard};
use crate::ui::{Pane, Screen};

const TICK: Duration = Duration::from_millis(50);

pub fn run(cwd: PathBuf, config: Config, notice: Option<String>) -> io::Result<()> {
    let _guard = TerminalGuard::new()?;
    let mut terminal = terminal::open()?;
    let mut app = App::new(cwd, config)?;
    if let Some(notice) = notice {
        app.session.notify(Status::Error(Error::Other(notice)));
    }
    loop {
        app.session.settle();
        terminal.draw(|frame| app.screen.draw(frame, &mut app.session))?;

        let timeout = app.session.busy().then_some(TICK);
        let combo = match terminal::next_key(timeout)? {
            Some(combo) => combo,
            None => continue,
        };
        match app.handle_key(combo) {
            Control::Continue => {}
            Control::Suspend(command) => {
                let result = open::in_foreground(&mut terminal, command)?;
                app.session.resumed(result);
            }
            Control::Quit => {
                app.session.shutdown();
                return Ok(());
            }
        }
    }
}

struct App {
    session: Session,
    screen: Screen,
}

impl App {
    fn new(cwd: PathBuf, config: Config) -> io::Result<App> {
        let session = Session::new(cwd, config)?;
        Ok(App {
            session,
            screen: Screen::default(),
        })
    }

    fn handle_key(&mut self, key: Key) -> Control {
        if self.screen.prompt.is_none() {
            self.session.clear_status();
        }
        match (&self.screen.prompt, &self.screen.pane) {
            (Some(_), _) => self.run(|cx| prompt::key(cx, key)),
            (None, Pane::Help(_)) => self.run(commands::close_help),
            (None, Pane::Browse) => match resolve_key(key) {
                Some(command) => self.run(command),
                None => Control::Continue,
            },
        }
    }

    fn run(&mut self, command: impl FnOnce(&mut Cx) -> Result<(), Error>) -> Control {
        let mut cx = Cx::new(&mut self.session, &mut self.screen);
        let result = command(&mut cx);
        cx.session.report(result);
        cx.control
    }
}

type Action = fn(&mut Cx) -> Result<(), Error>;

fn resolve_key(key: Key) -> Option<Action> {
    let mods = key.mods;
    let plain = mods == Modifiers::default();
    let shifted = !mods.ctrl && !mods.alt && !mods.meta;
    let command: Action = match key.code {
        Code::Up if plain => |cx| nav::move_by(cx, -1),
        Code::Down if plain => |cx| nav::move_by(cx, 1),
        Code::Char('u') if mods.ctrl => |cx| nav::move_halves(cx, -1),
        Code::Char('d') if mods.ctrl => |cx| nav::move_halves(cx, 1),
        Code::PageUp if plain => |cx| nav::move_halves(cx, -2),
        Code::PageDown if plain => |cx| nav::move_halves(cx, 2),
        Code::Home if plain => nav::top,
        Code::End if plain => nav::bottom,
        Code::Left if plain => nav::parent,
        Code::Right | Code::Enter if plain => nav::activate,
        Code::Char('-') if plain => nav::back,
        Code::Char('~') if shifted => nav::home,
        Code::Char('f') if plain => nav::filter,
        Code::Char('/') if plain => nav::search,
        Code::Char('n') if plain => |cx| nav::repeat_search(cx, 1),
        Code::Char('N') if shifted => |cx| nav::repeat_search(cx, -1),
        Code::Char('.') if plain => view::toggle_hidden,
        Code::Char('s') if plain => view::cycle_sort,
        Code::Char('S') if shifted => view::reverse_sort,
        Code::Char('r') if mods.ctrl => nav::refresh,
        Code::Char(' ') if plain => files::toggle_selection,
        Code::Char('a') if mods.ctrl => files::select_all,
        Code::Char('i') if plain => files::invert_selection,
        Code::Char('u') if plain => files::clear_selection,
        Code::Char('c') if plain => files::copy,
        Code::Char('x') if plain => files::cut,
        Code::Char('v') if plain => files::paste,
        Code::Char('B') if shifted => files::clear_clipboard,
        Code::Char('o') if plain => programs::open_external,
        Code::Char('d') if plain => files::trash,
        Code::Char('D') if shifted => files::delete,
        Code::Char('r') if plain => files::rename,
        Code::Char('a') if plain => files::create,
        Code::Char('?') if shifted => commands::help,
        Code::Char('q') if plain => commands::quit,
        Code::Char('c') if mods.ctrl => commands::quit,
        Code::Esc if plain => commands::cancel,
        _ => return None,
    };
    Some(command)
}
