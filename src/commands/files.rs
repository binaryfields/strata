use std::ffi::OsStr;
use std::path::PathBuf;

use super::{prompt, Cx};
use crate::error::Error;
use crate::jobs::{Action, JobRequest};
use crate::session::Status;
use crate::ui::{InputKind, Proposal};
use crate::{ops, path};

// ---- Selection ----

pub fn toggle_selection(cx: &mut Cx) -> Result<(), Error> {
    let tab = cx.session.tab_mut();
    tab.toggle_selection();
    tab.listing_mut().move_by(1);
    Ok(())
}

pub fn select_all(cx: &mut Cx) -> Result<(), Error> {
    cx.session.tab_mut().select_all();
    Ok(())
}

pub fn invert_selection(cx: &mut Cx) -> Result<(), Error> {
    cx.session.tab_mut().invert_selection();
    Ok(())
}

pub fn clear_selection(cx: &mut Cx) -> Result<(), Error> {
    cx.session.tab_mut().clear_selection();
    Ok(())
}

pub fn select(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    cx.session.tab_mut().select_matching(rest)
}

pub fn unselect(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    cx.session.tab_mut().unselect_matching(rest)
}

// ---- Transfer ----

pub fn copy(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    let sources = cx.session.tab().targets().paths;
    if rest.is_empty() {
        cx.session.set_clipboard(sources, false);
        return Ok(());
    }
    let dest = destination(cx, "copy", rest)?;
    if !sources.is_empty() {
        cx.session.jobs.start(JobRequest {
            action: Action::Copy { into: dest },
            sources,
        });
    }
    Ok(())
}

pub fn cut(cx: &mut Cx) -> Result<(), Error> {
    let paths = cx.session.tab().targets().paths;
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
    let sources = cx.session.tab().targets().paths;
    if !sources.is_empty() {
        cx.session.jobs.start(JobRequest {
            action: Action::Move { into: dest },
            sources,
        });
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
    let targets = cx.session.tab().targets();
    if targets.paths.is_empty() {
        return Ok(());
    }
    let question = format!("trash {targets}");
    let request = JobRequest {
        action: Action::Trash,
        sources: targets.paths,
    };
    if cx.session.config().ops.confirm_trash {
        cx.screen
            .open_confirm(question, "? y/n", Proposal::Start(request));
    } else {
        cx.session.jobs.start(request);
    }
    Ok(())
}

pub fn delete(cx: &mut Cx) -> Result<(), Error> {
    let targets = cx.session.tab().targets();
    if targets.paths.is_empty() {
        return Ok(());
    }
    let question = format!("delete {targets}");
    let request = JobRequest {
        action: Action::Delete,
        sources: targets.paths,
    };
    cx.screen
        .open_confirm(question, " permanently? y/n", Proposal::Start(request));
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
