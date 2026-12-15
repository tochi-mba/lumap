//! The names of the cameras met so far, kept so that no log line holds one: a phone used as a
//! webcam is often called after its owner.

use super::{is_actioncam_key, lock};
use std::sync::{Mutex, OnceLock};

/// What a name is replaced by.
const STAND_IN: &str = "(camera)";
/// A shorter name than this is in no way personal, and would be found inside ordinary words.
const SHORTEST: usize = 3;

fn names() -> &'static Mutex<Vec<String>> {
    static NAMES: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    NAMES.get_or_init(Mutex::default)
}

/// Remembers `name` as one to keep out of the log. An action camera's address is not one.
pub(super) fn remember(name: &str) {
    if name.chars().count() < SHORTEST || is_actioncam_key(name) {
        return;
    }
    let mut known = lock(names());
    if !known.iter().any(|n| n == name) {
        known.push(name.to_string());
        // Longest first: one camera's name may begin another's ("Phone", "Phone 2").
        known.sort_by_key(|n| std::cmp::Reverse(n.len()));
    }
}

/// `text` with the name of every camera lumap has listed or opened taken out of it. Every log
/// line goes through this.
#[must_use]
pub fn without_names(text: &str) -> String {
    lock(names())
        .iter()
        .fold(text.to_string(), |text, name| text.replace(name, STAND_IN))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_s_name_is_taken_out_and_the_rest_stays() {
        remember("Names test phone");
        remember("Names test phone 2");
        remember("me");
        remember("actioncam://10.1.2.3:8080");
        assert_eq!(
            without_names("cannot play video (Names test phone 2): some reason"),
            "cannot play video ((camera)): some reason"
        );
        assert_eq!(
            without_names("Names test phone at actioncam://10.1.2.3:8080"),
            "(camera) at actioncam://10.1.2.3:8080"
        );
    }
}
