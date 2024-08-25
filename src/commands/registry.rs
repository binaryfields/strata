use super::{cancel, files, help, nav, programs, quit, view, Cx};
use crate::error::Error;

#[rustfmt::skip]
pub const COMMANDS: &[CommandSpec] = &[
    plain("move-up", "up", "move up", |cx| nav::move_by(cx, -1)),
    plain("move-down", "down", "move down", |cx| nav::move_by(cx, 1)),
    plain("half-up", "ctrl+u", "half a page up", |cx| nav::move_halves(cx, -1)),
    plain("half-down", "ctrl+d", "half a page down", |cx| nav::move_halves(cx, 1)),
    plain("page-up", "pageup", "a page up", |cx| nav::move_halves(cx, -2)),
    plain("page-down", "pagedown", "a page down", |cx| nav::move_halves(cx, 2)),
    plain("top", "home", "top of the list", nav::top),
    plain("bottom", "end", "bottom of the list", nav::bottom),
    plain("parent", "left", "parent directory", nav::parent),
    plain("activate", "right enter", "enter directory / open file", nav::activate),
    plain("back", "-", "previous directory", nav::back),
    plain("home", "~", "home directory", nav::home),
    plain("filter", "f", "filter the listing", nav::filter),
    plain("search", "/", "incremental search", nav::search),
    plain("search-next", "n", "next match", |cx| nav::repeat_search(cx, 1)),
    plain("search-prev", "N", "previous match", |cx| nav::repeat_search(cx, -1)),
    plain("toggle-hidden", ".", "toggle hidden files", view::toggle_hidden),
    plain("cycle-sort", "s", "cycle sort key", view::cycle_sort),
    plain("reverse-sort", "S", "reverse sort", view::reverse_sort),
    plain("refresh", "ctrl+r", "refresh the listing", nav::refresh),
    plain("toggle-selection", "space", "select and advance", files::toggle_selection),
    plain("select-all", "ctrl+a", "select all", files::select_all),
    plain("invert-selection", "i", "invert the selection", files::invert_selection),
    plain("clear-selection", "u", "clear the selection", files::clear_selection),
    plain("copy", "c", "copy", files::copy),
    plain("cut", "x", "cut", files::cut),
    plain("paste", "v", "paste the clipboard", files::paste),
    plain("clear-clipboard", "B", "empty the clipboard", files::clear_clipboard),
    plain("open-external", "o", "open with the system opener", programs::open_external),
    plain("trash", "d", "move to trash", files::trash),
    plain("delete", "D", "delete permanently", files::delete),
    plain("rename", "r", "rename inline", files::rename),
    plain("create", "a", "create (trailing / = dir)", files::create),
    plain("cancel", "esc", "cancel / clear", cancel),
    plain("help", "?", "this help", help),
    plain("quit", "q ctrl+c", "quit", quit),
];

#[derive(Debug)]
pub struct CommandSpec {
    pub name: &'static str,
    pub label: &'static str,
    pub binding: &'static str,
    pub run: fn(&mut Cx) -> Result<(), Error>,
}

const fn plain(
    name: &'static str,
    binding: &'static str,
    label: &'static str,
    run: fn(&mut Cx) -> Result<(), Error>,
) -> CommandSpec {
    CommandSpec {
        name,
        label,
        binding,
        run,
    }
}

pub fn spec(name: &str) -> Option<&'static CommandSpec> {
    COMMANDS.iter().find(|spec| spec.name == name)
}
