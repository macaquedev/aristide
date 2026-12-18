//! Local keyboard assignments feed per-instrument connections. Compile them
//! to the same control-side routes as direct inputs, without copying devices
//! into the organ file.
use super::State;
use crate::bindings::{channels_overlap, normalize_input};
use crate::config::{self, Input};

#[derive(serde::Serialize)]
pub(crate) struct Connection {
    pub manual: usize,
    pub keyboards: Vec<usize>,
    pub custom: bool,
    pub direct: bool,
}

impl State {
    pub(crate) fn keyboard_count(&self) -> usize {
        self.midi_config.keyboard_count.unwrap_or(3).clamp(1, 128)
    }

    pub(crate) fn connections(&self) -> Vec<Connection> {
        let Some(console) = self.console() else {
            return vec![];
        };
        let direct = self.saved_assignments();
        let organ = self.midi_config.organ(&self.organ_key);
        let mut hand = 0;
        console
            .manual_states()
            .into_iter()
            .map(|(manual, name, ..)| {
                let default = if console.manual_pedal(manual) {
                    0
                } else {
                    hand += 1;
                    hand
                };
                let saved = organ.and_then(|o| o.connections.get(name));
                let direct = saved.is_none()
                    && direct
                        .iter()
                        .any(|(m, inputs)| *m == manual && !inputs.is_empty());
                Connection {
                    manual,
                    direct,
                    custom: saved.is_some(),
                    keyboards: saved.cloned().unwrap_or_else(|| {
                        if direct || default > self.keyboard_count() {
                            vec![]
                        } else {
                            vec![default]
                        }
                    }),
                }
            })
            .collect()
    }

    pub(crate) fn connected_inputs(&self) -> Vec<(usize, Vec<Input>)> {
        let mut inputs = self.saved_assignments();
        for row in self.connections() {
            if row.direct {
                continue;
            }
            inputs.retain(|(m, _)| *m != row.manual);
            let devices: Vec<_> = row
                .keyboards
                .iter()
                .filter_map(|id| self.midi_config.keyboards.get(&id.to_string()).cloned())
                .collect();
            if !devices.is_empty() {
                inputs.push((row.manual, devices));
            }
        }
        inputs
    }

    pub(crate) fn set_connections(
        &mut self,
        name: &str,
        ids: Option<Vec<usize>>,
    ) -> Result<(), String> {
        if !self.manual_names().iter().any(|n| n == name) {
            return Err("unknown division".into());
        }
        let mut organ = self
            .midi_config
            .organ(&self.organ_key)
            .cloned()
            .unwrap_or_default();
        if let Some(mut ids) = ids {
            // A console with fewer keyboards must still be able to edit a
            // layer made on a larger console without losing its connections.
            if ids.iter().any(|id| {
                *id > self.keyboard_count()
                    && !organ
                        .connections
                        .get(name)
                        .is_some_and(|old| old.contains(id))
            }) {
                return Err("unknown keyboard".into());
            }
            ids.sort_unstable();
            ids.dedup();
            organ.connections.insert(name.to_owned(), ids);
        } else {
            organ.connections.remove(name);
        }
        if let Some(path) = &self.composite_path {
            config::write_composite_midi(path, Some(&organ))?;
        }
        self.midi_config
            .organs
            .insert(self.organ_key.clone(), organ);
        self.resolve_routes();
        if self.composite_path.is_none() {
            self.persist();
        }
        Ok(())
    }

    pub(crate) fn assign_keyboard(
        &mut self,
        id: usize,
        input: Option<Input>,
    ) -> Result<(), String> {
        if id > self.keyboard_count() {
            return Err("unknown keyboard".into());
        }
        let mut config = self.midi_config.clone();
        config.keyboards.remove(&id.to_string());
        if let Some(mut input) = input {
            normalize_input(&mut input);
            config.keyboards.retain(|_, old| {
                old.device != input.device || !channels_overlap(old.channel, input.channel)
            });
            config.keyboards.insert(id.to_string(), input);
        }
        self.save_keyboards(config)
    }

    pub(crate) fn save_keyboards(&mut self, config: config::MidiConfig) -> Result<(), String> {
        if let Some(path) = &self.config_path {
            config::save(path, &config)?;
        }
        self.midi_config = config;
        self.resolve_routes();
        Ok(())
    }
}
