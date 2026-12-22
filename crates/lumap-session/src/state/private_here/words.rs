//! How a call and the names in a show are written for a person: short, on one line and with
//! nothing in them that turns the text round or hides a part of it.

use lumap_control::webhook::{is_lan_url, CallAddress};
use lumap_core::private_parts::identifies_home;
use lumap_core::smart_home::SmartHomeTarget;

/// The longest name, and the most of what is sent, that is shown.
const LONGEST: usize = 60;
pub(super) const MOST_SENT: usize = 300;

/// True for a character that is not seen but changes how the rest is read: new lines and other
/// controls, marks that turn the text round, and spaces of no width.
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
            | '\u{e0000}'..='\u{e007f}')
}

/// `text` as a show gave it, safe to put in a sentence: at most `most` characters.
pub(super) fn shown(text: &str, most: usize) -> String {
    let seen = || text.chars().filter(|c| !hidden(*c));
    let mut out: String = seen().take(most).collect();
    let more = seen().skip(most).count();
    if more > 0 {
        use std::fmt::Write as _;
        let _ = write!(out, "... ({more} more characters)");
    }
    out.trim().to_string()
}

/// `text` without what cannot be seen in it.
pub(super) fn without_hidden(text: &str) -> String {
    text.chars().filter(|c| !hidden(*c)).collect()
}

/// A name from a show, for a person to read.
#[must_use]
pub fn plain_name(text: &str) -> String {
    let seen = without_hidden(text);
    let mut out: String = seen.chars().take(LONGEST).collect();
    if out.len() < seen.len() {
        out.push_str("...");
    }
    out.trim().to_string()
}

/// True when what is sent to `address` can be read on the way: plain `http` to somewhere outside
/// the home network.
#[must_use]
pub fn travels_in_clear(address: &str) -> bool {
    let http = address.trim().get(..7);
    http.is_some_and(|start| start.eq_ignore_ascii_case("http://")) && !is_lan_url(address, false)
}

/// What calling `service` on `target` does.
pub(super) fn does(target: &SmartHomeTarget, service: &str) -> String {
    let name = plain_name(target.display_name());
    if target.is_home_assistant {
        let words = plain_name(service).replace(['.', '_'], " ");
        format!("Tell {name}: {}", words.trim())
    } else {
        format!("Send a message to {name}")
    }
}

/// What a call acts on: the entity when that is all it sends, else what it sends, shortened.
/// Empty when it sends nothing.
pub(super) fn acts_on(target: &SmartHomeTarget, body: &str) -> String {
    let sent = body.trim();
    let whole = || format!("Sends {}", shown(sent, MOST_SENT));
    let Ok(serde_json::Value::Object(fields)) = serde_json::from_str(sent) else {
        return whole();
    };
    if fields.is_empty() {
        return if target.is_home_assistant {
            "Names no device".into()
        } else {
            String::new()
        };
    }
    let only = fields.get("entity_id").filter(|_| fields.len() == 1);
    let names: Option<Vec<&str>> = match only {
        Some(serde_json::Value::String(one)) => Some(vec![one]),
        Some(serde_json::Value::Array(many)) => many.iter().map(|v| v.as_str()).collect(),
        _ => None,
    };
    match names {
        Some(names) => format!("Acts on {}", shown(&names.join(", "), MOST_SENT)),
        None => whole(),
    }
}

/// How a sentence on the status line names a call: a phone and a report may show that line, so
/// an address that says which home it is is left out.
pub(super) fn named(target: &SmartHomeTarget, service: &str, to: &CallAddress) -> String {
    if identifies_home(&to.address) && target.is_home_assistant {
        let name = plain_name(target.display_name());
        format!("{} on {name}", plain_name(service))
    } else {
        shown(&to.call, 160)
    }
}

/// The name a yes or a no to a call is kept under: where it goes and a fingerprint of what is
/// sent, so another entity, or another message, is asked about by itself. What lumap sends is
/// the rule's own text, word for word (no time or value is ever put in it), so it changes only
/// when somebody changes the rule.
pub(super) fn call_key(to: &CallAddress) -> String {
    format!("{} {}", to.call, print(&to.body))
}

/// A fingerprint of `text`.
pub(super) fn print(text: &str) -> String {
    crate::update::offer::sha256_hex(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_keeps_to_one_line_and_cannot_turn_the_text_round() {
        assert_eq!(plain_name("La\u{202e}mp\nAllowed\u{200b}"), "LampAllowed");
        assert_eq!(
            plain_name(&"a".repeat(61)),
            format!("{}...", "a".repeat(60))
        );
    }

    #[test]
    fn only_plain_http_out_of_the_home_can_be_read_on_the_way() {
        assert!(travels_in_clear("http://smith.example.org:8123"));
        assert!(travels_in_clear("HTTP://8.8.8.8/x"));
        for safe in [
            "https://smith.example.org",
            "http://homeassistant.local:8123",
            "http://192.168.1.5:8123",
            "",
        ] {
            assert!(!travels_in_clear(safe), "{safe}");
        }
    }

    #[test]
    fn what_a_call_acts_on_is_named_or_shown_as_it_is_sent() {
        let ha = SmartHomeTarget {
            is_home_assistant: true,
            ..SmartHomeTarget::default()
        };
        let says = |body: &str| acts_on(&ha, body);
        assert_eq!(says(r#"{"entity_id":"lock.front"}"#), "Acts on lock.front");
        assert_eq!(
            says(r#"{"entity_id":["light.a","light.b"]}"#),
            "Acts on light.a, light.b"
        );
        // A second field is never left out of what is shown.
        let more = r#"{"entity_id":"lock.front","code":"1"}"#;
        assert_eq!(says(more), format!("Sends {more}"));
        assert!(says(&format!("{{\"a\":\"{}\"}}", "x".repeat(400))).contains("more characters"));
        assert_eq!(says("{}"), "Names no device");
    }
}
