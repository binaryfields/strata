use std::collections::BTreeMap;

use super::registry::{CommandSpec, Run, COMMANDS};
use crate::key::Key;

#[derive(Clone, Debug)]
pub struct Keymap {
    bindings: Vec<(Key, &'static CommandSpec)>,
}

impl Keymap {
    pub fn merge(&mut self, keys: &BTreeMap<String, String>) -> Result<(), String> {
        let mut added = Vec::new();
        for (name, value) in keys {
            let spec = COMMANDS
                .iter()
                .find(|spec| spec.name == name)
                .ok_or_else(|| format!("[keys] unknown action {name:?}"))?;
            self.bindings.retain(|(_, held)| held.name != spec.name);
            for part in value.split_whitespace() {
                let key =
                    Key::parse(part).map_err(|err| format!("[keys] {name} = {value:?}: {err}"))?;
                added.push((key, spec));
            }
        }
        added
            .into_iter()
            .try_for_each(|(key, spec)| self.bind(key, spec))
    }

    pub fn command_for(&self, pressed: Key) -> Option<&'static CommandSpec> {
        self.bindings
            .iter()
            .find(|(key, _)| *key == pressed)
            .map(|(_, spec)| *spec)
    }

    pub fn help_rows(&self) -> Vec<(String, String)> {
        let mut rows: Vec<(String, String)> = COMMANDS
            .iter()
            .filter_map(|spec| {
                let keys: Vec<String> = self
                    .bindings
                    .iter()
                    .filter(|(_, held)| held.name == spec.name)
                    .map(|(key, _)| key.to_string())
                    .collect();
                (!keys.is_empty()).then(|| (keys.join(" "), spec.label.to_owned()))
            })
            .collect();
        rows.extend(
            COMMANDS
                .iter()
                .filter(|spec| spec.has_typed_form())
                .map(|spec| {
                    let mut label = match spec.run {
                        Run::Plain(_) => spec.label.to_owned(),
                        Run::Args(usage, _) => format!("{usage} {}", spec.label),
                    };
                    for alias in spec.aliases {
                        label.push_str(&format!(" (:{alias})"));
                    }
                    (format!(":{}", spec.name), label)
                }),
        );
        rows
    }

    fn bind(&mut self, key: Key, spec: &'static CommandSpec) -> Result<(), String> {
        if let Some(held) = self.command_for(key) {
            return Err(format!(
                "[keys] {} and {} are both bound to {key}",
                held.name, spec.name
            ));
        }
        self.bindings.push((key, spec));
        Ok(())
    }
}

impl Default for Keymap {
    fn default() -> Keymap {
        let mut keymap = Keymap {
            bindings: Vec::new(),
        };
        for spec in COMMANDS {
            for part in spec.binding.split_whitespace() {
                let key = Key::parse(part).expect("default bindings parse");
                keymap.bind(key, spec).expect("default bindings are unique");
            }
        }
        keymap
    }
}
