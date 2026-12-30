//! Checked deserialisation helpers for `Project::extra` tables.

use super::Project;
use serde::de::DeserializeOwned;

/// Deserialises `key` from `table`, logging a warning when the key is present but malformed.
#[must_use]
pub fn read_extra_from_table<T: DeserializeOwned>(table: &toml::Table, key: &str) -> Option<T> {
    let val = table.get(key)?;
    match val.clone().try_into::<T>() {
        Ok(parsed) => Some(parsed),
        Err(err) => {
            log::warn!("ignoring unreadable extra setting {key:?}: {err}");
            None
        }
    }
}

impl Project {
    /// Deserialises `key` from [`Self::extra`], logging a warning when the key is present but
    /// fails to deserialise.
    #[must_use]
    pub fn read_extra<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        read_extra_from_table(&self.extra, key)
    }
}
