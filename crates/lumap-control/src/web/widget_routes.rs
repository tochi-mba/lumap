//! The wall widgets' own routes, for Home Assistant, a webhook or a phone shortcut:
//!
//! - `POST /api/widget/tile` `{"source"?: id, "tile": 0..5, "text": "Door: Open"}` (or
//!   `"label"` and `"value"` in place of `"text"`) sets one badge of a Status tiles widget;
//! - `POST /api/widget/habit` `{"source"?: id, "date"?: "YYYY-MM-DD", "undo"?: true}` checks a
//!   Habit grid in for a day (today where the show is, when no date is sent), or takes it back;
//! - `POST /api/widget/message` `{"source"?: id, "text": "Back at six"}` says what a Message
//!   board widget shows (up to 400 characters, line breaks kept; empty clears it).
//!
//! Each becomes the widget's parameter (`/source/<id>/tile/<n>`, `/source/<id>/checkin`,
//! `/source/<id>/text`), so
//! undo, OSC feedback and the role rules work as for any parameter. With no `source` the first
//! widget of the kind the app published is meant.

use super::{RemoteCommand, RemoteState};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{is_date, is_valid_id, MAX_TILES};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TileBody {
    #[serde(default)]
    source: Option<String>,
    tile: usize,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    value: Option<String>,
    #[serde(default, rename = "id")]
    _id: Option<String>,
    #[serde(default, rename = "action_id")]
    _action_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct HabitBody {
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    undo: bool,
    #[serde(default, rename = "id")]
    _id: Option<String>,
    #[serde(default, rename = "action_id")]
    _action_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MessageBody {
    #[serde(default)]
    source: Option<String>,
    text: String,
    #[serde(default, rename = "id")]
    _id: Option<String>,
    #[serde(default, rename = "action_id")]
    _action_id: Option<String>,
}

/// The most a Message board is sent at once, as the page's own box allows.
pub(super) const MAX_MESSAGE_CHARS: usize = 400;

/// The widget meant: the one named, or the first whose published parameter ends in `marker`.
fn widget_id(named: Option<String>, state: &RemoteState, marker: &str) -> Result<String, String> {
    if let Some(id) = named
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        if !is_valid_id(&id) {
            return Err("invalid widget source id".to_string());
        }
        return Ok(id);
    }
    state
        .params
        .keys()
        .find_map(|k| {
            k.strip_prefix("/source/")
                .and_then(|rest| rest.strip_suffix(marker))
                .filter(|id| !id.is_empty() && !id.contains('/'))
        })
        .map(str::to_string)
        .ok_or_else(|| "no widget of that kind is in the show".to_string())
}

fn patch(address: &str, text: String) -> Result<Vec<RemoteCommand>, String> {
    let address = ParamAddress::parse(address).map_err(|e| e.to_string())?;
    Ok(vec![RemoteCommand::Param(ParamPatch {
        address,
        value: ParamValue::Text(text),
    })])
}

/// The commands `POST /api/widget/tile` sends, or why it cannot.
pub(super) fn tile(body: &str, state: &RemoteState) -> Result<Vec<RemoteCommand>, String> {
    let b: TileBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
    if b.tile >= MAX_TILES {
        return Err(format!("tile must be 0 to {}", MAX_TILES - 1));
    }
    let text = match (b.text, b.label, b.value) {
        (Some(t), None, None) => t,
        (None, label, Some(v)) => match label.filter(|l| !l.trim().is_empty()) {
            Some(l) => format!("{}: {}", l.trim(), v.trim()),
            None => v,
        },
        _ => return Err("give text, or a value (and maybe a label)".into()),
    };
    if text.contains(['\n', '\r']) || text.chars().count() > 80 {
        return Err("a badge is one line of at most 80 characters".into());
    }
    let id = widget_id(b.source, state, "/tile/0")?;
    patch(
        &format!("/source/{id}/tile/{}", b.tile),
        text.trim().to_string(),
    )
}

/// The commands `POST /api/widget/habit` sends, or why it cannot.
pub(super) fn habit(body: &str, state: &RemoteState) -> Result<Vec<RemoteCommand>, String> {
    let body = if body.trim().is_empty() { "{}" } else { body };
    let b: HabitBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let date = b
        .date
        .map_or_else(|| state.today.clone(), |d| d.trim().to_string());
    if date.is_empty() {
        return Err("lumap does not know today's date yet: send one as YYYY-MM-DD".into());
    }
    if !is_date(&date) {
        return Err("date must be YYYY-MM-DD".into());
    }
    let id = widget_id(b.source, state, "/checkin")?;
    let value = if b.undo { format!("-{date}") } else { date };
    patch(&format!("/source/{id}/checkin"), value)
}

/// The commands `POST /api/widget/message` sends, or why it cannot.
pub(super) fn message(body: &str, state: &RemoteState) -> Result<Vec<RemoteCommand>, String> {
    let b: MessageBody = serde_json::from_str(body).map_err(|e| e.to_string())?;
    if b.text.chars().count() > MAX_MESSAGE_CHARS {
        return Err(format!(
            "a message is at most {MAX_MESSAGE_CHARS} characters"
        ));
    }
    let id = widget_id(b.source, state, "/text")?;
    patch(&format!("/source/{id}/text"), b.text.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_source_id_is_validated() {
        let state = RemoteState::default();
        assert!(message(r#"{"source":"../bad","text":"hi"}"#, &state).is_err());
        assert!(message(r#"{"source":"a/b","text":"hi"}"#, &state).is_err());
        assert!(message(r#"{"source":"good_1-id","text":"hi"}"#, &state).is_ok());
    }
}
