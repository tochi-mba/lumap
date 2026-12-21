//! Copies of sources a show keeps besides its live ones, which a file someone sent could fill
//! with a yes: the owned sources of each saved custom Atmosphere and of each held rule's
//! ambient snapshot, all kept in the show's `extra` table. Opening a show clears every yes in
//! them this computer has not agreed to, so recalling one can never fetch before a tick.
//!
//! A show keeps no other copy of a source or of the companion's settings: cues and the
//! undo-tonight list hold parameter values (no consent is a parameter), saved spots and
//! follower pins hold places, and a playlist's next show is a file of its own, opened through
//! [`super::gate`] like any other.

use super::ShowConsents;
use lumap_core::project::Project;
use toml::Value;

/// The keys that turn a consent on, wherever they are found in a stored copy.
const COMPANION_KEYS: [&str; 1] = ["allow_camera_view"];

/// Clears in `project`'s stored copies (its `extra` table) every widget's internet fetch that
/// `agreed` does not agree to for that widget's id, and any stored camera-view yes this
/// computer has not agreed to. Returns how many were cleared.
pub fn clear_stored_yes(project: &mut Project, agreed: &ShowConsents) -> usize {
    let mut cleared = 0;
    for (_, value) in &mut project.extra {
        cleared += clear(value, None, agreed);
    }
    cleared
}

/// Clears what `value` holds, `id` being the id of the nearest source around it.
fn clear(value: &mut Value, id: Option<&str>, agreed: &ShowConsents) -> usize {
    match value {
        Value::Array(items) => items.iter_mut().map(|v| clear(v, id, agreed)).sum(),
        Value::Table(table) => {
            let own = table.get("id").and_then(Value::as_str).map(str::to_string);
            let id = own.as_deref().or(id);
            let mut cleared = 0;
            if table.get("allow_internet").and_then(Value::as_bool) == Some(true)
                && !id.is_some_and(|id| agreed.internet.contains(id))
            {
                table.insert("allow_internet".into(), Value::Boolean(false));
                cleared += 1;
            }
            for key in COMPANION_KEYS {
                if table.get(key).and_then(Value::as_bool) == Some(true) && !agreed.camera_view {
                    table.insert(key.into(), Value::Boolean(false));
                    cleared += 1;
                }
            }
            for (_, v) in table.iter_mut() {
                cleared += clear(v, id, agreed);
            }
            cleared
        }
        _ => 0,
    }
}
