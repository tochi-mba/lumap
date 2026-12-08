//! Camera names stay on the machine: a phone streamed as a webcam is often named after its
//! owner ("Sam's phone"), and lab answers are read by scripts and agents that pass them on. Every
//! answer the lab sends has each camera's name put as its alias, `camera 1`, `camera 2`, in the
//! order the system lists them; an action may name a camera by its alias.

use std::sync::RwLock;

/// Real names (and device ids) with their aliases, longest first so that a name inside another
/// is not put first.
static ALIASES: RwLock<Vec<(String, String)>> = RwLock::new(Vec::new());

/// The alias of the `index`th camera the system lists (from 0).
pub fn alias(index: usize) -> String {
    format!("camera {}", index + 1)
}

/// Sets the cameras whose names are hidden: each one's name and id, in the order listed.
pub fn set_cameras<'a>(cameras: impl IntoIterator<Item = (&'a str, &'a str)>) {
    let mut all: Vec<(String, String)> = Vec::new();
    for (i, (name, id)) in cameras.into_iter().enumerate() {
        for real in [name, id] {
            // Too short to hide safely: "a" would rewrite every word.
            if real.chars().count() >= 3 && !all.iter().any(|(r, _)| r == real) {
                all.push((real.to_string(), alias(i)));
            }
        }
    }
    all.sort_by_key(|(real, _)| std::cmp::Reverse(real.len()));
    if let Ok(mut aliases) = ALIASES.write() {
        *aliases = all;
    }
}

/// `text` with every camera name in it put as its alias, as it is written plainly and as JSON
/// writes it inside a string.
pub fn hide(text: &str) -> String {
    let Ok(aliases) = ALIASES.read() else {
        return text.to_string();
    };
    let mut out = text.to_string();
    for (real, alias) in aliases.iter() {
        let escaped = serde_json::to_string(real).unwrap_or_default();
        let escaped = escaped.trim_matches('"');
        if escaped != real {
            out = out.replace(escaped, alias);
        }
        out = out.replace(real.as_str(), alias);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_names_are_put_as_their_aliases() {
        set_cameras([
            ("Alias Test Webcam", "@device_pnp_x"),
            ("Sam's \"Pro\" phone", "Sam's \"Pro\" phone"),
            ("Test Webcam", "w"),
        ]);
        let json = serde_json::json!({
            "devices": ["Alias Test Webcam", "Sam's \"Pro\" phone", "Test Webcam"],
            "error": "Sam's \"Pro\" phone has sent no picture",
            "id": "@device_pnp_x",
        })
        .to_string();
        let hidden = hide(&json);
        assert!(!hidden.contains("Sam"), "{hidden}");
        let back: serde_json::Value = serde_json::from_str(&hidden).unwrap_or_default();
        assert_eq!(
            back["devices"],
            serde_json::json!(["camera 1", "camera 2", "camera 3"])
        );
        assert_eq!(back["error"], "camera 2 has sent no picture");
        assert_eq!(back["id"], "camera 1");
        assert_eq!(hide("Sam's \"Pro\" phone"), "camera 2");
        // A name too short to hide is left alone.
        assert_eq!(hide("w"), "w");
        set_cameras([]);
        assert_eq!(hide("Test Webcam"), "Test Webcam");
    }
}
