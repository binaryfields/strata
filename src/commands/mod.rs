use std::process::Command;

use crate::error::Error;
use crate::key::{Code, Key, Modifiers};
use crate::session::Session;
use crate::ui::{InputKind, Proposal, Screen};

pub use keymap::Keymap;

pub mod prompt;

mod files;
mod keymap;
mod nav;
mod programs;
mod registry;
mod view;

#[derive(Debug)]
pub enum Control {
    Continue,
    Suspend(Command),
    Quit,
}

pub struct Cx<'a> {
    pub session: &'a mut Session,
    pub screen: &'a mut Screen,
    pub keymap: &'a Keymap,
    pub control: Control,
}

impl<'a> Cx<'a> {
    pub fn new(session: &'a mut Session, screen: &'a mut Screen, keymap: &'a Keymap) -> Cx<'a> {
        Cx {
            session,
            screen,
            keymap,
            control: Control::Continue,
        }
    }
}

pub fn cancel(cx: &mut Cx) -> Result<(), Error> {
    let session = &mut *cx.session;
    if session.busy() {
        session.jobs.cancel_all();
        return Ok(());
    }
    let tab = session.tab_mut();
    if tab.listing().filter().is_some() {
        tab.listing_mut().set_filter("");
    } else if tab.listing().search().is_some() {
        tab.listing_mut().set_search("");
    } else {
        tab.clear_selection();
    }
    Ok(())
}

pub fn help(cx: &mut Cx) -> Result<(), Error> {
    let rows = cx.keymap.help_rows();
    cx.screen.open_help(rows);
    Ok(())
}

pub fn help_key(cx: &mut Cx, key: Key) -> Result<(), Error> {
    let plain = key.mods == Modifiers::default();
    match key.code {
        Code::Up if plain => cx.screen.scroll_help(-1),
        Code::Down if plain => cx.screen.scroll_help(1),
        Code::PageUp if plain => cx.screen.page_help(-1),
        Code::PageDown if plain => cx.screen.page_help(1),
        _ => cx.screen.close_help(),
    }
    Ok(())
}

pub fn command_line(cx: &mut Cx) -> Result<(), Error> {
    cx.screen.open_input(InputKind::Command, String::new());
    Ok(())
}

pub fn quit(cx: &mut Cx) -> Result<(), Error> {
    match cx.session.jobs.len() {
        0 => cx.control = Control::Quit,
        1 => cx
            .screen
            .open_confirm("cancel 1 job and quit".to_owned(), "? y/n", Proposal::Quit),
        n => cx
            .screen
            .open_confirm(format!("cancel {n} jobs and quit"), "? y/n", Proposal::Quit),
    }
    Ok(())
}

fn split_name(line: &str) -> (&str, &str) {
    match line.find(char::is_whitespace) {
        Some(index) => (&line[..index], line[index..].trim()),
        None => (line, ""),
    }
}
