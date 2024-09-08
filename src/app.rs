use std::io;
use std::path::PathBuf;
use std::time::Duration;

use crate::commands::{self, prompt, Control, Cx, Keymap};
use crate::config::Config;
use crate::error::Error;
use crate::key::{Event, Key};
use crate::open;
use crate::session::{Session, Status};
use crate::terminal::{self, TerminalGuard};
use crate::ui::{Layer, Screen};

const TICK: Duration = Duration::from_millis(50);

pub fn run(cwd: PathBuf, config: Config, keymap: Keymap, notice: Option<String>) -> io::Result<()> {
    let _guard = TerminalGuard::new()?;
    let mut terminal = terminal::open()?;
    let mut app = App::new(cwd, config, keymap)?;
    if let Some(notice) = notice {
        app.session.notify(Status::Error(Error::Other(notice)));
    }
    loop {
        app.session.settle();
        terminal.draw(|frame| app.screen.draw(frame, &mut app.session))?;

        let timeout = app.session.busy().then_some(TICK);
        let event = match terminal::next_event(timeout)? {
            Some(event) => event,
            None => continue,
        };
        match app.handle_event(event) {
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
    keymap: Keymap,
}

impl App {
    fn new(cwd: PathBuf, config: Config, keymap: Keymap) -> io::Result<App> {
        let session = Session::new(cwd, config)?;
        Ok(App {
            session,
            screen: Screen::default(),
            keymap,
        })
    }

    fn handle_event(&mut self, event: Event) -> Control {
        if !self.screen.has_prompt() {
            self.session.clear_status();
        }
        match event {
            Event::Key(key) => self.resolve(key),
            Event::Paste(text) => self.run(|cx| prompt::paste(cx, &text)),
        }
    }

    fn resolve(&mut self, key: Key) -> Control {
        match self.screen.layer() {
            Layer::Browse => match self.keymap.command_for(key.normalized()) {
                Some(spec) => self.run(|cx| spec.invoke(cx, "")),
                None => Control::Continue,
            },
            Layer::Help => self.run(|cx| commands::help_key(cx, key)),
            Layer::Prompt => self.run(|cx| prompt::key(cx, key)),
        }
    }

    fn run(&mut self, command: impl FnOnce(&mut Cx) -> Result<(), Error>) -> Control {
        let mut cx = Cx::new(&mut self.session, &mut self.screen, &self.keymap);
        let result = command(&mut cx);
        cx.session.report(result);
        cx.control
    }
}
