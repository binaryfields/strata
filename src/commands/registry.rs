use super::{cancel, command_line, files, help, nav, programs, quit, split_name, view, Cx};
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
    plain("tab-new", "t", "new tab here", nav::tab_new),
    plain("tab-close", "ctrl+w", "close the tab", nav::tab_close),
    plain("tab-next", "tab", "next tab", |cx| nav::switch_tab(cx, 1)),
    plain("tab-prev", "backtab", "previous tab", |cx| nav::switch_tab(cx, -1)),
    args("filter", "f", "[pattern]", "filter the listing", nav::filter),
    args("search", "/", "[pattern]", "incremental search", nav::search),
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
    args("copy", "c", "[dir]", "copy", files::copy),
    plain("cut", "x", "cut", files::cut),
    plain("paste", "v", "paste the clipboard", files::paste),
    plain("clear-clipboard", "B", "empty the clipboard", files::clear_clipboard),
    plain("open-external", "o", "open with the system opener", programs::open_external),
    plain("trash", "d", "move to trash", files::trash),
    plain("delete", "D", "delete permanently", files::delete),
    args("rename", "r", "[name]", "rename inline", files::rename),
    args("create", "a", "[path]", "create (trailing / = dir)", files::create),
    plain("cancel", "esc", "cancel / clear", cancel),
    plain("help", "?", "this help", help).alias(&["h"]),
    plain("command", ":", "command line", command_line),
    plain("quit", "q ctrl+c", "quit", quit).alias(&["q"]),
    args("cd", "", "[path|-]", "change directory", nav::cd),
    args("goto", "", "<n>", "jump to a row (:<n>)", nav::goto),
    args("tab", "", "<n>", "go to tab n", nav::tab),
    args("sort", "", "<name|size|mtime|ext> [reverse]", "set sort", view::sort),
    args("set", "", "<name>[?] [value]", "set or show an option", view::set),
    args("edit", "", "[path]", "open in the editor", programs::edit_file),
    plain("shell", "", "open a shell here", programs::shell).alias(&["sh"]),
    args("!", "", "<cmd>", "run in sh (%f %s %d)", programs::run_in_shell),
    args("move", "", "<dir>", "move to a directory", files::move_into),
    args("mkdir", "", "<path>", "make a directory", files::mkdir),
    args("touch", "", "<path>", "make a file", files::touch),
    args("select", "", "<pattern>", "select matching names (* ?)", files::select),
    args("unselect", "", "<pattern>", "unselect matching names", files::unselect),
    plain("pwd", "", "print the directory", nav::pwd),
];

#[derive(Debug)]
pub struct CommandSpec {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub label: &'static str,
    pub binding: &'static str,
    pub run: Run,
}

impl CommandSpec {
    const fn alias(mut self, aliases: &'static [&'static str]) -> CommandSpec {
        self.aliases = aliases;
        self
    }

    pub fn has_typed_form(&self) -> bool {
        matches!(self.run, Run::Args(..)) || !self.aliases.is_empty() || self.binding.is_empty()
    }

    pub fn invoke(&self, cx: &mut Cx, rest: &str) -> Result<(), Error> {
        match self.run {
            Run::Plain(_) if !rest.is_empty() => Err(takes_no_arguments(self.name)),
            Run::Plain(run) => run(cx),
            Run::Args(usage, _) if rest.is_empty() && usage.starts_with('<') => {
                Err(Error::Other(format!("{}: expected {usage}", self.name)))
            }
            Run::Args(_, run) => run(cx, rest),
        }
    }
}

#[derive(Debug)]
pub enum Run {
    Plain(fn(&mut Cx) -> Result<(), Error>),
    Args(&'static str, fn(&mut Cx, &str) -> Result<(), Error>),
}

const fn plain(
    name: &'static str,
    binding: &'static str,
    label: &'static str,
    run: fn(&mut Cx) -> Result<(), Error>,
) -> CommandSpec {
    CommandSpec {
        name,
        aliases: &[],
        label,
        binding,
        run: Run::Plain(run),
    }
}

const fn args(
    name: &'static str,
    binding: &'static str,
    usage: &'static str,
    label: &'static str,
    run: fn(&mut Cx, &str) -> Result<(), Error>,
) -> CommandSpec {
    CommandSpec {
        name,
        aliases: &[],
        label,
        binding,
        run: Run::Args(usage, run),
    }
}

pub fn run_line(cx: &mut Cx, line: &str) -> Result<(), Error> {
    cx.session.history.push(line);
    let line = line.trim();
    if line.is_empty() {
        return Err(Error::Other("empty command".to_owned()));
    }
    let (name, rest) = match line.strip_prefix('!') {
        Some(command) => ("!", command.trim()),
        None => {
            let (name, rest) = split_name(line);
            (name.strip_suffix('!').unwrap_or(name), rest)
        }
    };
    if name.is_empty() {
        return Err(Error::Other(format!("unknown command: {line}")));
    }
    if name.parse::<usize>().is_ok() {
        return match rest {
            "" => nav::goto(cx, name),
            _ => Err(takes_no_arguments(name)),
        };
    }
    match spec(name) {
        Some(spec) => spec.invoke(cx, rest),
        None => Err(Error::Other(format!("unknown command: {name}"))),
    }
}

fn takes_no_arguments(name: &str) -> Error {
    Error::Other(format!("{name} takes no arguments"))
}

fn spec(name: &str) -> Option<&'static CommandSpec> {
    COMMANDS
        .iter()
        .find(|spec| spec.name == name || spec.aliases.contains(&name))
}
