use super::{Control, Cx};
use crate::error::Error;
use crate::files::{is_binary, EntryKind};
use crate::{open, path};

pub fn open_external(cx: &mut Cx) -> Result<(), Error> {
    match cx.session.tab.cursor_path() {
        Some(path) => open::in_desktop(&path).map_err(Error::Other),
        None => Ok(()),
    }
}

pub fn edit_file(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    if !rest.is_empty() {
        let path = path::resolve(cx.session.tab.cwd(), cx.session.home(), rest);
        if path.is_dir() {
            return Err(Error::Other(format!("edit: {rest} is a directory")));
        }
        cx.control = Control::Suspend(open::editor(&path, &cx.session.config().open.editor));
        return Ok(());
    }
    match cx.session.tab.listing().cursor_entry() {
        Some(entry) if entry.stat.kind == EntryKind::Dir => Err(Error::Other(format!(
            "edit: {} is a directory",
            entry.name.to_string_lossy()
        ))),
        Some(_) => open_file(cx),
        None => Ok(()),
    }
}

pub fn open_file(cx: &mut Cx) -> Result<(), Error> {
    let path = match cx.session.tab.cursor_path() {
        Some(path) => path,
        None => return Ok(()),
    };
    if is_binary(&path).map_err(|err| Error::Other(err.to_string()))? {
        return Err(Error::BinaryFile);
    }
    cx.control = Control::Suspend(open::editor(&path, &cx.session.config().open.editor));
    Ok(())
}
