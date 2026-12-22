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

/// Whether the camera called `name` is a phone, as far as its name tells: Windows' connected
/// camera, or one of the apps that make a phone a webcam. One it does not tell of is not called
/// a phone, so nobody with a webcam is told to wake one.
#[must_use]
pub fn is_phone(name: &str) -> bool {
    const PHONES: [&str; 8] = [
        "phone",
        "iphone",
        "android",
        "droidcam",
        "iriun",
        "camo",
        "epoccam",
        "ivcam",
    ];
    let lower = name.to_lowercase();
    lower.contains("(windows virtual camera")
        || lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| PHONES.contains(&word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_is_told_from_a_webcam_by_its_name() {
        for phone in [
            "Phone",
            "Galaxy S23 (Windows Virtual Camera)",
            "DroidCam Source 3",
            "Iriun Webcam",
            "Reincubate Camo",
            "iPhone Camera",
            "Android Webcam",
        ] {
            assert!(is_phone(phone), "{phone}");
        }
        for other in [
            "HD Pro Webcam C920",
            "USB Camera with Microphone",
            "OBS Virtual Camera",
            "actioncam://192.168.100.1",
            "Camouflage cam",
            "",
        ] {
            assert!(!is_phone(other), "{other}");
        }
    }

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
