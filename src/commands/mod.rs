use std::process::Command;

use crate::error::Error;
use crate::session::Session;
use crate::ui::Screen;

pub mod files;
pub mod nav;
pub mod programs;
pub mod prompt;
pub mod view;

#[derive(Debug)]
pub enum Control {
    Continue,
    Suspend(Command),
    Quit,
}

pub struct Cx<'a> {
    pub session: &'a mut Session,
    pub screen: &'a mut Screen,
    pub control: Control,
}

impl<'a> Cx<'a> {
    pub fn new(session: &'a mut Session, screen: &'a mut Screen) -> Cx<'a> {
        Cx {
            session,
            screen,
            control: Control::Continue,
        }
    }
}

pub fn cancel(cx: &mut Cx) -> Result<(), Error> {
    let session = &mut *cx.session;
    if session.busy() {
        session.jobs.cancel_all();
    } else if session.tab.listing().filter().is_some() {
        session.tab.listing_mut().set_filter("");
    } else if session.tab.listing().search().is_some() {
        session.tab.listing_mut().set_search("");
    } else if !session.selection.is_empty() {
        session.selection.clear();
    }
    Ok(())
}

pub fn help(cx: &mut Cx) -> Result<(), Error> {
    cx.screen.open_help();
    Ok(())
}

pub fn close_help(cx: &mut Cx) -> Result<(), Error> {
    cx.screen.close_help();
    Ok(())
}

pub fn quit(cx: &mut Cx) -> Result<(), Error> {
    cx.control = Control::Quit;
    Ok(())
}
