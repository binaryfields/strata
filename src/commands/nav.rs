use std::ffi::OsString;
use std::path::Path;

use super::{programs, prompt, Cx};
use crate::error::Error;
use crate::files::{EntryKind, LinkState};
use crate::path;
use crate::session::Status;
use crate::ui::InputKind;

// ---- Cursor ----

pub fn move_by(cx: &mut Cx, delta: isize) -> Result<(), Error> {
    cx.session.tab_mut().listing_mut().move_by(delta);
    Ok(())
}

pub fn move_halves(cx: &mut Cx, halves: isize) -> Result<(), Error> {
    let half = cx.screen.half_page();
    cx.session.tab_mut().listing_mut().move_by(halves * half);
    Ok(())
}

pub fn top(cx: &mut Cx) -> Result<(), Error> {
    cx.session.tab_mut().listing_mut().move_to(0);
    Ok(())
}

pub fn bottom(cx: &mut Cx) -> Result<(), Error> {
    cx.session.tab_mut().listing_mut().move_to(usize::MAX);
    Ok(())
}

pub fn goto(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    let row = rest
        .parse::<usize>()
        .map_err(|_| Error::Other("goto: expected a row number".to_owned()))?;
    cx.session
        .tab_mut()
        .listing_mut()
        .move_to(row.saturating_sub(1));
    Ok(())
}

// ---- Directories ----

pub fn parent(cx: &mut Cx) -> Result<(), Error> {
    let cwd = cx.session.tab().cwd();
    let parent = match cwd.parent() {
        Some(parent) => parent.to_path_buf(),
        None => return Ok(()),
    };
    let child = cwd.file_name().map(OsString::from);
    cx.session.tab_mut().enter(parent, child)
}

pub fn activate(cx: &mut Cx) -> Result<(), Error> {
    let kind = match cx.session.tab().listing().cursor_entry() {
        Some(entry) if entry.link != LinkState::Broken => entry.stat.kind,
        _ => return Ok(()),
    };
    match kind {
        EntryKind::Dir => match cx.session.tab().cursor_path() {
            Some(target) => cx.session.tab_mut().enter(target, None),
            None => Ok(()),
        },
        EntryKind::File => programs::open_file(cx),
    }
}

pub fn back(cx: &mut Cx) -> Result<(), Error> {
    cx.session.tab_mut().back()
}

pub fn home(cx: &mut Cx) -> Result<(), Error> {
    match cx.session.home().map(Path::to_path_buf) {
        Some(home) => cx.session.tab_mut().enter(home, None),
        None => Ok(()),
    }
}

pub fn refresh(cx: &mut Cx) -> Result<(), Error> {
    cx.session.tab_mut().reload(None)
}

pub fn cd(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    match rest {
        "" | "~" => home(cx),
        "-" => back(cx),
        raw => {
            let target = path::resolve(cx.session.tab().cwd(), cx.session.home(), raw);
            cx.session.tab_mut().enter(target, None)
        }
    }
}

pub fn pwd(cx: &mut Cx) -> Result<(), Error> {
    let cwd = cx.session.tab().cwd().display().to_string();
    cx.session.notify(Status::Message(cwd));
    Ok(())
}

// ---- Tabs ----

pub fn tab_new(cx: &mut Cx) -> Result<(), Error> {
    cx.session.tabs.open()
}

pub fn tab_close(cx: &mut Cx) -> Result<(), Error> {
    cx.session.tabs.close()
}

pub fn switch_tab(cx: &mut Cx, delta: isize) -> Result<(), Error> {
    cx.session.tabs.switch_by(delta)
}

pub fn tab(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    let count = cx.session.tabs.len();
    match rest.parse::<usize>() {
        Ok(number) if (1..=count).contains(&number) => cx.session.tabs.switch_to(number - 1),
        _ => Err(Error::Other(format!("tab: expected 1-{count}"))),
    }
}

// ---- Search ----

pub fn filter(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    prompt::open_or_submit(cx, InputKind::Filter, String::new(), rest)
}

pub fn search(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    prompt::open_or_submit(cx, InputKind::Search, String::new(), rest)
}

pub fn repeat_search(cx: &mut Cx, step: isize) -> Result<(), Error> {
    cx.session.tab_mut().listing_mut().repeat_search(step)
}
