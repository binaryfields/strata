use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use super::{prompt, Cx};
use crate::error::Error;
use crate::job::JobRequest;
use crate::session::Status;
use crate::ui::InputKind;
use crate::{ops, path};

// ---- Selection ----

pub fn toggle_selection(cx: &mut Cx) -> Result<(), Error> {
    let name = match cx.session.tabs.active().listing().cursor_entry() {
        Some(entry) => entry.name.clone(),
        None => return Ok(()),
    };
    cx.session
        .selection
        .toggle(cx.session.tabs.active().cwd(), [&name]);
    cx.session.tabs.active_mut().listing_mut().move_by(1);
    Ok(())
}

pub fn select_all(cx: &mut Cx) -> Result<(), Error> {
    let names = cx.session.tabs.active().listing().visible_names();
    cx.session
        .selection
        .insert_all(cx.session.tabs.active().cwd(), names);
    Ok(())
}

pub fn invert_selection(cx: &mut Cx) -> Result<(), Error> {
    let names = cx.session.tabs.active().listing().visible_names();
    cx.session
        .selection
        .toggle(cx.session.tabs.active().cwd(), names);
    Ok(())
}

pub fn clear_selection(cx: &mut Cx) -> Result<(), Error> {
    cx.session.selection.clear();
    Ok(())
}

pub fn select(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    let names = matching_names(cx, rest)?;
    cx.session
        .selection
        .insert_all(cx.session.tabs.active().cwd(), names);
    Ok(())
}

pub fn unselect(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    let names = matching_names(cx, rest)?;
    cx.session
        .selection
        .remove_all(cx.session.tabs.active().cwd(), names);
    Ok(())
}

fn matching_names(cx: &Cx, pattern: &str) -> Result<Vec<OsString>, Error> {
    let names = cx.session.tabs.active().listing().matching_names(pattern);
    if names.is_empty() {
        return Err(Error::NoMatch(pattern.to_owned()));
    }
    Ok(names)
}

// ---- Transfer ----

pub fn copy(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    let sources = cx.session.targets().paths;
    if rest.is_empty() {
        cx.session.set_clipboard(sources, false);
        return Ok(());
    }
    let dest = destination(cx, "copy", rest)?;
    if !sources.is_empty() {
        cx.session.jobs.start(JobRequest::Copy { sources, dest });
    }
    Ok(())
}

pub fn cut(cx: &mut Cx) -> Result<(), Error> {
    let paths = cx.session.targets().paths;
    cx.session.set_clipboard(paths, true);
    Ok(())
}

pub fn paste(cx: &mut Cx) -> Result<(), Error> {
    cx.session.paste()
}

pub fn clear_clipboard(cx: &mut Cx) -> Result<(), Error> {
    cx.session.clear_clipboard();
    cx.session.notify(Status::ClipboardCleared);
    Ok(())
}

pub fn move_into(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    let dest = destination(cx, "move", rest)?;
    let sources = cx.session.targets().paths;
    if !sources.is_empty() {
        cx.session.jobs.start(JobRequest::Move { sources, dest });
    }
    Ok(())
}

fn destination(cx: &Cx, verb: &str, raw: &str) -> Result<PathBuf, Error> {
    let dest = path::resolve(cx.session.tab().cwd(), cx.session.home(), raw);
    match dest.is_dir() {
        true => Ok(dest),
        false => Err(Error::Other(format!("{verb}: not a directory: {raw}"))),
    }
}

// ---- Removal ----

pub fn trash(cx: &mut Cx) -> Result<(), Error> {
    let targets = cx.session.targets();
    if targets.paths.is_empty() {
        return Ok(());
    }
    let question = format!("trash {targets}");
    let request = JobRequest::Trash {
        sources: targets.paths,
    };
    if cx.session.config().ops.confirm_trash {
        cx.screen.open_confirm(question, "? y/n", request);
    } else {
        cx.session.jobs.start(request);
    }
    Ok(())
}

pub fn delete(cx: &mut Cx) -> Result<(), Error> {
    let targets = cx.session.targets();
    if targets.paths.is_empty() {
        return Ok(());
    }
    let question = format!("delete {targets}");
    let request = JobRequest::Delete {
        sources: targets.paths,
    };
    cx.screen
        .open_confirm(question, " permanently? y/n", request);
    Ok(())
}

// ---- Naming ----

pub fn rename(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    let name = match cx.session.tab().listing().cursor_entry() {
        Some(entry) => entry.name.clone(),
        None => return Ok(()),
    };
    let text = name.to_string_lossy().into_owned();
    prompt::open_or_submit(cx, InputKind::Rename(name), text, rest)
}

pub fn create(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    prompt::open_or_submit(cx, InputKind::Create, String::new(), rest)
}

pub fn mkdir(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    create_entry(cx, &format!("{}/", rest.trim_end_matches('/')))
}

pub fn touch(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    if rest.ends_with('/') {
        return Err(Error::Other(format!("touch: {rest} names a directory")));
    }
    create_entry(cx, rest)
}

pub fn rename_entry(cx: &mut Cx, from: &OsStr, to: &str) -> Result<(), Error> {
    if to.is_empty() || to == from.to_string_lossy() {
        return Ok(());
    }
    let focus = ops::rename(cx.session.tab().cwd(), from, to)?;
    cx.session.tab_mut().reload(Some(focus))
}

pub fn create_entry(cx: &mut Cx, text: &str) -> Result<(), Error> {
    if text.is_empty() {
        return Ok(());
    }
    let focus = ops::create(cx.session.tab().cwd(), text)?;
    cx.session.tab_mut().reload(focus)
}
