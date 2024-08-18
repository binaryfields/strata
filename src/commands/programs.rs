use super::{Control, Cx};
use crate::error::Error;
use crate::files::is_binary;
use crate::open;

pub fn open_external(cx: &mut Cx) -> Result<(), Error> {
    match cx.session.tab.cursor_path() {
        Some(path) => open::in_desktop(&path).map_err(Error::Other),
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
