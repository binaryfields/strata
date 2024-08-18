use super::Cx;
use crate::error::Error;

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
