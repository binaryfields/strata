use std::ffi::OsStr;

use super::Cx;
use crate::error::Error;
use crate::job::JobRequest;
use crate::ops;
use crate::session::Status;
use crate::ui::InputKind;

// ---- Selection ----

pub fn toggle_selection(cx: &mut Cx) -> Result<(), Error> {
    let name = match cx.session.tab.listing().cursor_entry() {
        Some(entry) => entry.name.clone(),
        None => return Ok(()),
    };
    cx.session.selection.toggle(cx.session.tab.cwd(), [&name]);
    cx.session.tab.listing_mut().move_by(1);
    Ok(())
}

pub fn select_all(cx: &mut Cx) -> Result<(), Error> {
    let names = cx.session.tab.listing().visible_names();
    cx.session.selection.insert_all(cx.session.tab.cwd(), names);
    Ok(())
}

pub fn invert_selection(cx: &mut Cx) -> Result<(), Error> {
    let names = cx.session.tab.listing().visible_names();
    cx.session.selection.toggle(cx.session.tab.cwd(), names);
    Ok(())
}

pub fn clear_selection(cx: &mut Cx) -> Result<(), Error> {
    cx.session.selection.clear();
    Ok(())
}

// ---- Transfer ----

pub fn copy(cx: &mut Cx) -> Result<(), Error> {
    let paths = cx.session.targets().paths;
    cx.session.set_clipboard(paths, false);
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

pub fn rename(cx: &mut Cx) -> Result<(), Error> {
    let name = match cx.session.tab.listing().cursor_entry() {
        Some(entry) => entry.name.clone(),
        None => return Ok(()),
    };
    let text = name.to_string_lossy().into_owned();
    cx.screen.open_input(InputKind::Rename(name), text);
    Ok(())
}

pub fn create(cx: &mut Cx) -> Result<(), Error> {
    cx.screen.open_input(InputKind::Create, String::new());
    Ok(())
}

pub fn rename_entry(cx: &mut Cx, from: &OsStr, to: &str) -> Result<(), Error> {
    if to.is_empty() || to == from.to_string_lossy() {
        return Ok(());
    }
    let focus = ops::rename(cx.session.tab.cwd(), from, to)?;
    cx.session.tab.reload(Some(focus))
}

pub fn create_entry(cx: &mut Cx, text: &str) -> Result<(), Error> {
    if text.is_empty() {
        return Ok(());
    }
    let focus = ops::create(cx.session.tab.cwd(), text)?;
    cx.session.tab.reload(focus)
}
