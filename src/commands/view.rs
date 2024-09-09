use super::{split_name, Cx};
use crate::error::Error;
use crate::files::SortKey;
use crate::session::Status;

pub fn toggle_hidden(cx: &mut Cx) -> Result<(), Error> {
    cx.session
        .update_config(|config| config.ui.show_hidden = !config.ui.show_hidden);
    Ok(())
}

pub fn cycle_sort(cx: &mut Cx) -> Result<(), Error> {
    cx.session
        .update_config(|config| config.sort.by = config.sort.by.next());
    Ok(())
}

pub fn reverse_sort(cx: &mut Cx) -> Result<(), Error> {
    cx.session
        .update_config(|config| config.sort.reverse = !config.sort.reverse);
    Ok(())
}

pub fn sort(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    let (key, tail) = split_name(rest);
    let by = match SortKey::from_label(key) {
        Some(by) => by,
        None => {
            let keys = SortKey::ALL.map(SortKey::label).join("|");
            return Err(Error::Other(format!("sort: expected {keys}")));
        }
    };
    let reverse = match tail {
        "" => None,
        "reverse" | "desc" => Some(true),
        "asc" => Some(false),
        _ => {
            return Err(Error::Other(format!(
                "sort: expected reverse, got {tail:?}"
            )))
        }
    };
    cx.session.update_config(|config| {
        config.sort.by = by;
        if let Some(reverse) = reverse {
            config.sort.reverse = reverse;
        }
    });
    let status = Status::sorted(&cx.session.config().sort);
    cx.session.notify(status);
    Ok(())
}

pub fn set(cx: &mut Cx, rest: &str) -> Result<(), Error> {
    let rest = rest.replacen('=', " ", 1);
    let (name, value) = split_name(rest.trim());
    if name.is_empty() {
        return Err(Error::Other("set: expected a setting name".to_owned()));
    }
    if let Some(name) = name.strip_suffix('?') {
        let value = cx.session.config().get(name).map_err(Error::Other)?;
        cx.session
            .notify(Status::Message(format!("{name}={value}")));
        return Ok(());
    }
    cx.session
        .try_update_config(|config| config.set(name, value))
}
