use std::fmt;

const NAMES: &[(Code, &str)] = &[
    (Code::Up, "Up"),
    (Code::Down, "Down"),
    (Code::Left, "Left"),
    (Code::Right, "Right"),
    (Code::Enter, "Enter"),
    (Code::Esc, "Esc"),
    (Code::Backspace, "BackSp"),
    (Code::Delete, "Del"),
    (Code::Tab, "Tab"),
    (Code::BackTab, "BackTab"),
    (Code::Home, "Home"),
    (Code::End, "End"),
    (Code::PageUp, "PgUp"),
    (Code::PageDown, "PgDn"),
    (Code::Char(' '), "Space"),
];

const ALIASES: &[(Code, &str)] = &[
    (Code::Enter, "return"),
    (Code::Esc, "escape"),
    (Code::Backspace, "backspace"),
    (Code::Delete, "delete"),
    (Code::PageUp, "pageup"),
    (Code::PageDown, "pagedown"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub code: Code,
    pub mods: Modifiers,
}

impl Key {
    pub fn parse(s: &str) -> Result<Key, String> {
        let mut mods = Modifiers::default();
        let mut code = None;
        for part in s.split('+').map(str::trim) {
            if part.is_empty() {
                return Err("empty component".into());
            }
            if apply_modifier(&mut mods, part) {
                continue;
            }
            if code.is_some() {
                return Err(format!("more than one key: {part:?}"));
            }
            code = Some(parse_code(part)?);
        }
        let code = code.ok_or("no key, only modifiers")?;
        Ok(Key { mods, code }.normalized())
    }

    pub fn normalized(self) -> Key {
        let mut key = self;
        match self.code {
            Code::Char(c) if c.is_ascii_uppercase() => {
                key.mods.shift = true;
                key.code = Code::Char(c.to_ascii_lowercase());
            }
            Code::Char(c) if !c.is_ascii_alphabetic() => key.mods.shift = false,
            Code::Tab | Code::BackTab if self.mods.shift => {
                key.mods.shift = false;
                key.code = Code::BackTab;
            }
            _ => {}
        }
        key
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.mods.ctrl {
            write!(f, "Ctrl+")?;
        }
        if self.mods.alt {
            write!(f, "Alt+")?;
        }
        if self.mods.meta {
            write!(f, "Super+")?;
        }
        match self.code {
            Code::Char(c) if self.mods.shift && c.is_ascii_alphabetic() => {
                write!(f, "{}", c.to_ascii_uppercase())
            }
            code => {
                if self.mods.shift {
                    write!(f, "Shift+")?;
                }
                match (NAMES.iter().find(|(named, _)| *named == code), code) {
                    (Some((_, name)), _) => f.write_str(name),
                    (None, Code::F(n)) => write!(f, "F{n}"),
                    (None, Code::Char(c)) => write!(f, "{c}"),
                    (None, code) => write!(f, "{code:?}"),
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Char(char),
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Backspace,
    Delete,
    Tab,
    BackTab,
    Home,
    End,
    PageUp,
    PageDown,
    F(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

fn apply_modifier(mods: &mut Modifiers, part: &str) -> bool {
    match part.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => mods.ctrl = true,
        "alt" | "option" | "opt" => mods.alt = true,
        "shift" => mods.shift = true,
        "cmd" | "command" | "super" | "meta" => mods.meta = true,
        _ => return false,
    }
    true
}

fn parse_code(part: &str) -> Result<Code, String> {
    let named = NAMES
        .iter()
        .chain(ALIASES)
        .find(|(_, name)| name.eq_ignore_ascii_case(part));
    let function = part
        .strip_prefix(['f', 'F'])
        .and_then(|digits| digits.parse::<u8>().ok());
    let mut chars = part.chars();
    match (named, function, chars.next(), chars.next()) {
        (Some((code, _)), ..) => Ok(*code),
        (None, Some(n), ..) if (1..=12).contains(&n) => Ok(Code::F(n)),
        (None, _, Some(c), None) if !c.is_whitespace() => Ok(Code::Char(c)),
        _ => Err(format!("unknown key {part:?}")),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Key(Key),
    Paste(String),
}
