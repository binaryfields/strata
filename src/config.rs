use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::files::{ListOptions, PreviewOptions, Sort};

pub const TEMPLATE: &[u8] = include_bytes!("../assets/config-template.toml");

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub ui: Ui,
    pub sort: Sort,
    pub preview: PreviewConfig,
    pub ops: Ops,
    pub open: Open,
    pub keys: BTreeMap<String, String>,
}

impl Config {
    pub fn validate(&self) -> Result<(), String> {
        if self.ui.ratio.iter().any(|&r| r < 1) {
            return Err("ui.ratio entries must be >= 1".into());
        }
        if self.preview.max_bytes < 1024 {
            return Err("preview.max_bytes must be >= 1024".into());
        }
        if self.preview.tab_width < 1 {
            return Err("preview.tab_width must be >= 1".into());
        }
        Ok(())
    }

    pub fn list_options(&self) -> ListOptions {
        ListOptions {
            show_hidden: self.ui.show_hidden,
            sort: self.sort.clone(),
        }
    }

    pub fn preview_options(&self) -> Option<PreviewOptions> {
        self.preview.enabled.then(|| PreviewOptions {
            list: self.list_options(),
            max_bytes: self.preview.max_bytes,
            tab_width: self.preview.tab_width,
            markdown: self.preview.markdown,
        })
    }

    pub fn set(&mut self, name: &str, value: &str) -> Result<(), String> {
        match self.field(name)? {
            Field::Toggle(on) => *on = parse_toggle(name, value, *on)?,
            Field::Count(count) => *count = parse_count(name, value)?,
            Field::Ratio(ratio) => *ratio = parse_ratio(value)?,
            Field::Text(text) => *text = value.to_owned(),
        }
        self.validate()
    }

    pub fn get(&self, name: &str) -> Result<String, String> {
        let value = match self.clone().field(name)? {
            Field::Toggle(on) => toggle_label(*on),
            Field::Count(count) => count.to_string(),
            Field::Ratio([a, b, c]) => format!("{a} {b} {c}"),
            Field::Text(text) => text.clone(),
        };
        Ok(value)
    }

    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        match name {
            "hidden" => Ok(Field::Toggle(&mut self.ui.show_hidden)),
            "dirs-first" => Ok(Field::Toggle(&mut self.sort.dirs_first)),
            "reverse" => Ok(Field::Toggle(&mut self.sort.reverse)),
            "preview" => Ok(Field::Toggle(&mut self.preview.enabled)),
            "confirm-trash" => Ok(Field::Toggle(&mut self.ops.confirm_trash)),
            "preview-bytes" => Ok(Field::Count(&mut self.preview.max_bytes)),
            "tab-width" => Ok(Field::Count(&mut self.preview.tab_width)),
            "ratio" => Ok(Field::Ratio(&mut self.ui.ratio)),
            "editor" => Ok(Field::Text(&mut self.open.editor)),
            _ => Err(format!("set: unknown setting {name:?}")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ui {
    pub show_hidden: bool,
    pub ratio: [u32; 3],
}

impl Default for Ui {
    fn default() -> Ui {
        Ui {
            show_hidden: false,
            ratio: [1, 3, 4],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PreviewConfig {
    pub enabled: bool,
    pub max_bytes: usize,
    pub tab_width: usize,
    pub markdown: bool,
}

impl Default for PreviewConfig {
    fn default() -> PreviewConfig {
        PreviewConfig {
            enabled: true,
            max_bytes: 64 * 1024,
            tab_width: 4,
            markdown: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ops {
    pub confirm_trash: bool,
}

impl Default for Ops {
    fn default() -> Ops {
        Ops {
            confirm_trash: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Open {
    pub editor: String,
}

enum Field<'a> {
    Toggle(&'a mut bool),
    Count(&'a mut usize),
    Ratio(&'a mut [u32; 3]),
    Text(&'a mut String),
}

pub fn path() -> PathBuf {
    match std::env::home_dir() {
        Some(home) => home.join(".config/strata/config.toml"),
        None => PathBuf::from(".config/strata/config.toml"),
    }
}

pub fn load(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        return Ok(Config::default());
    }
    let text = fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    parse(&text)
}

pub fn parse(text: &str) -> Result<Config, String> {
    toml::from_str(text).map_err(|e| e.message().to_owned())
}

fn parse_toggle(name: &str, value: &str, current: bool) -> Result<bool, String> {
    match value {
        "" => Ok(!current),
        "on" | "true" | "yes" | "1" => Ok(true),
        "off" | "false" | "no" | "0" => Ok(false),
        _ => Err(format!("set {name}: expected on|off, got {value:?}")),
    }
}

fn parse_count(name: &str, value: &str) -> Result<usize, String> {
    value
        .parse()
        .map_err(|_| format!("set {name}: expected a number"))
}

fn parse_ratio(value: &str) -> Result<[u32; 3], String> {
    value
        .split(|c: char| c.is_whitespace() || "[],".contains(c))
        .filter(|part| !part.is_empty())
        .map(str::parse)
        .collect::<Result<Vec<u32>, _>>()
        .ok()
        .and_then(|parts| parts.try_into().ok())
        .ok_or_else(|| "set ratio: expected three integers".to_owned())
}

fn toggle_label(value: bool) -> String {
    if value { "on" } else { "off" }.to_owned()
}
