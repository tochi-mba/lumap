//! Parameter addresses and values in the words a person uses. `/surface/logo/opacity` is for
//! OSC; the screen says "logo opacity".

use crate::state::big_moment::is_moment;
use crate::Editor;
use lumap_core::cues::capture;
use lumap_core::params::ParamValue;

/// What `address` is called on the screen: the thing first, then what changes about it.
pub fn address(address: &str) -> String {
    let parts: Vec<&str> = address.split('/').filter(|p| !p.is_empty()).collect();
    let plain = |words: &[&str]| {
        words
            .iter()
            .map(|w| w.replace('_', " "))
            .collect::<Vec<_>>()
            .join(" ")
    };
    match parts.as_slice() {
        ["show", "master"] => "Master".into(),
        ["show", "blackout"] => "Blackout".into(),
        ["show", "moment"] => "Big moment now".into(),
        ["source", id, "moment"] => format!("{id} big moment"),
        ["show", rest @ ..] if !rest.is_empty() => plain(rest),
        ["cue", "go"] => "GO the next cue".into(),
        ["cue", "stop"] => "Stop the show".into(),
        ["cue", id, "go"] => format!("GO cue {id}"),
        ["music", "volume"] => "Music level".into(),
        ["ambient", "level"] => "Ambient brightness".into(),
        ["ambient", "sound_level"] => "Ambient sound level".into(),
        ["ambient", "toggle"] => "Ambient on or away".into(),
        ["ambient", "on"] => "Ambient".into(),
        ["record", "toggle"] => "Record on or off".into(),
        ["lightbar", rest @ ..] => format!("lamp {}", colour(&plain(rest))),
        ["game", "lamp", number, "rgb"] => format!("lamp {number} colour"),
        ["game", "lamp", number, rest @ ..] if !rest.is_empty() => {
            format!("lamp {number} {}", plain(rest))
        }
        ["surface" | "output" | "source", id, rest @ ..] if !rest.is_empty() => {
            format!("{id} {}", plain(rest))
        }
        _ => plain(&parts),
    }
}

fn colour(part: &str) -> String {
    match part {
        "r" => "red".into(),
        "g" => "green".into(),
        "b" => "blue".into(),
        other => other.into(),
    }
}

/// A value as the screen says it: a share in per cent, a switch as on or off.
pub fn value(value: &ParamValue) -> String {
    match value {
        ParamValue::Bool(on) => if *on { "on" } else { "off" }.into(),
        ParamValue::Number(n) if (0.0..=1.0).contains(n) => format!("{:.0} %", n * 100.0),
        ParamValue::Number(n) => format!("{n:.2}"),
        ParamValue::Text(text) => text.clone(),
    }
}

/// What saving the live look into cue `index` would change, one line each, in the order of the
/// show's addresses. Empty when it would change nothing.
pub fn cue_changes(editor: &Editor, index: usize) -> Vec<String> {
    let Some(cue) = editor.project.cues.get(index) else {
        return Vec::new();
    };
    let now = capture(&editor.project);
    let mut out: Vec<String> = now
        .iter()
        .filter_map(|(at, new)| match cue.values.get(at) {
            Some(old) if old == new => None,
            Some(old) => Some(format!("{}: {} to {}", address(at), value(old), value(new))),
            None => Some(format!("{}: {} (new in this cue)", address(at), value(new))),
        })
        .collect();
    out.extend(
        cue.values
            .keys()
            .filter(|at| !now.contains_key(*at) && !is_moment(at))
            .map(|at| format!("{}: no longer in the show", address(at))),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn addresses_and_values_read_like_the_screen() {
        assert_eq!(address("/surface/logo/opacity"), "logo opacity");
        assert_eq!(address("/show/master"), "Master");
        assert_eq!(address("/lightbar/g"), "lamp green");
        assert_eq!(address("/game/lamp/2/rgb"), "lamp 2 colour");
        assert_eq!(address("/game/lamp/2/brightness"), "lamp 2 brightness");
        assert_eq!(address("/cue/go"), "GO the next cue");
        // What the MIDI card offers by name is called the same here.
        for preset in lumap_core::midimap::learn_presets(&demo_project()) {
            let words = address(&preset.address);
            assert!(!words.contains('/'), "{words}");
            if preset.address.split('/').count() == 3 {
                assert_eq!(words, preset.label);
            }
        }
        assert_eq!(address("/output/left/color_gain"), "left color gain");
        assert_eq!(value(&ParamValue::Number(0.8)), "80 %");
        assert_eq!(value(&ParamValue::Number(2.2)), "2.20");
        assert_eq!(value(&ParamValue::Bool(false)), "off");
    }

    #[test]
    fn a_cue_says_what_the_live_look_would_change_in_it() {
        let mut e = Editor::new(demo_project(), None);
        e.store_cue("A look", 1.0);
        assert!(cue_changes(&e, 0).is_empty());
        e.edit(|p| p.surfaces[0].opacity = 0.5);
        let id = e.project.surfaces[0].id.clone();
        assert_eq!(cue_changes(&e, 0), [format!("{id} opacity: 100 % to 50 %")]);
        assert!(e.update_cue(0));
        assert!(cue_changes(&e, 0).is_empty());
        assert!(cue_changes(&e, 9).is_empty());
    }
}
