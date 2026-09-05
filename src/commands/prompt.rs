use super::{files, registry, Control, Cx};
use crate::error::Error;
use crate::key::Key;
use crate::session::Session;
use crate::ui::{InputKind, PromptEvent, Proposal};

pub fn open_or_submit(cx: &mut Cx, kind: InputKind, text: String, rest: &str) -> Result<(), Error> {
    if rest.is_empty() {
        cx.screen.open_input(kind, text);
        return Ok(());
    }
    update(cx.session, &kind, rest);
    finish(cx, kind, rest.to_owned())
}

pub fn key(cx: &mut Cx, key: Key) -> Result<(), Error> {
    match cx.screen.prompt_key(key, &cx.session.history) {
        Some(event) => react(cx, event),
        None => Ok(()),
    }
}

pub fn paste(cx: &mut Cx, text: &str) -> Result<(), Error> {
    match cx.screen.paste(text) {
        Some(event) => react(cx, event),
        None => Ok(()),
    }
}

fn react(cx: &mut Cx, event: PromptEvent) -> Result<(), Error> {
    match event {
        PromptEvent::Edited(kind, text) => update(cx.session, &kind, &text),
        PromptEvent::Moved(kind, delta) => steer(cx.session, &kind, delta),
        PromptEvent::Submitted(kind, text) => return finish(cx, kind, text),
        PromptEvent::Cancelled(kind) => update(cx.session, &kind, ""),
        PromptEvent::Accepted(Proposal::Start(request)) => cx.session.jobs.start(request),
        PromptEvent::Accepted(Proposal::Quit) => cx.control = Control::Quit,
    }
    Ok(())
}

fn steer(session: &mut Session, kind: &InputKind, delta: isize) {
    match kind {
        InputKind::Filter | InputKind::Search => session.tab_mut().listing_mut().move_by(delta),
        InputKind::Rename(_) | InputKind::Create | InputKind::Command => {}
    }
}

fn finish(cx: &mut Cx, kind: InputKind, text: String) -> Result<(), Error> {
    match kind {
        InputKind::Filter | InputKind::Search => {
            if text.is_empty() {
                update(cx.session, &kind, "");
            }
            Ok(())
        }
        InputKind::Rename(from) => files::rename_entry(cx, &from, &text),
        InputKind::Create => files::create_entry(cx, &text),
        InputKind::Command if text.is_empty() => Ok(()),
        InputKind::Command => registry::run_line(cx, &text),
    }
}

fn update(session: &mut Session, kind: &InputKind, text: &str) {
    match kind {
        InputKind::Filter => session.tab_mut().listing_mut().set_filter(text),
        InputKind::Search => session.tab_mut().listing_mut().set_search(text),
        InputKind::Rename(_) | InputKind::Create | InputKind::Command => {}
    }
}
