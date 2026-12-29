//! The reference pages `docs/reference/shortcuts.md`, `osc.md` and `cli.md`, written from the
//! app's own tables, so they cannot say anything else. `cargo xtask reference` writes them (it
//! runs the hidden `lumap reference docs/reference`), and a test fails when a committed page is
//! not what the code makes.

use super::panels::steps::osc_addresses::{Osc, OSC_ADDRESSES, VISION_OSC};
use super::panels::{KEYS_WHILE_TYPING, SHORTCUTS};
use crate::cli_help::{self, EXAMPLES};
use anyhow::Context as _;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::Project;
use std::fmt::Write as _;
use std::path::Path;

/// Every page: its file name and its text.
fn pages() -> anyhow::Result<[(&'static str, String); 3]> {
    Ok([
        ("shortcuts.md", shortcuts_page()),
        ("osc.md", osc_page()?),
        ("cli.md", cli_page()?),
    ])
}

/// Writes the pages into `dir`.
///
/// # Errors
///
/// When a table names something the app does not have, or a file cannot be written.
pub fn write(dir: &Path) -> anyhow::Result<std::process::ExitCode> {
    std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    for (name, text) in pages()? {
        let path = dir.join(name);
        std::fs::write(&path, with_front(&path, &text))
            .with_context(|| format!("writing {}", path.display()))?;
    }
    Ok(std::process::ExitCode::SUCCESS)
}

/// The page with the front matter the committed one has: its date and related pages are a
/// person's to set.
fn with_front(path: &Path, text: &str) -> String {
    let old = std::fs::read_to_string(path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    let front = old
        .strip_prefix("---\n")
        .and_then(|rest| rest.find("\n---\n"))
        .map_or("", |end| &old[..end + "---\n\n---\n".len()]);
    format!("{front}{text}")
}

/// Text for a table cell.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// A cheat-sheet key in backticks, each of several by itself: `G / S` is two keys. What is read
/// and not pressed as written (a click, a drag, "Right or A") stays plain, with its neighbours.
fn keys(text: &str) -> String {
    if text == "Escape twice" {
        return "`Escape` twice".to_string();
    }
    let read = ["click", "drag", " or "];
    if read.iter().any(|w| text.to_lowercase().contains(w)) {
        return text.replace('\u{2013}', "-");
    }
    text.split(" / ")
        .map(|k| format!("`{}`", k.replace('\u{2013}', "-")))
        .collect::<Vec<_>>()
        .join(" / ")
}

fn shortcuts_page() -> String {
    let mut out = String::from(
        "# Keyboard shortcuts\n\nEvery key lumap knows, grouped by where it works. The same list is in the app: press `?` or `F1`.\n",
    );
    for (group, rows) in SHORTCUTS {
        let _ = write!(out, "\n## {group}\n\n| Key | What it does |\n|---|---|\n");
        for (key, what) in *rows {
            let what = what.replace('\u{d7}', "x");
            let _ = writeln!(out, "| {} | {} |", keys(key), cell(&what));
        }
    }
    let typing: Vec<String> = KEYS_WHILE_TYPING.iter().map(|k| keys(k)).collect();
    let _ = write!(
        out,
        "\n## While you type\n\nWhile a text field has the keyboard, keys go to the field: `Space`, `B`, `Delete`, the arrows and `Ctrl+Z` edit the text. These still act: {}. Click away from the field to use the others.\n",
        typing.join(", ")
    );
    out
}

/// A show with one of everything an address can name.
fn sample() -> anyhow::Result<Project> {
    Project::from_toml(
        r#"
schema_version = 2
name = "Sample"
[[sources]]
id = "clip"
kind = "video"
path = "clip.mp4"
[[sources]]
id = "look"
kind = "generator"
pattern = "plasma"
[[sources]]
id = "sky"
kind = "generator"
pattern = "stars"
[[sources]]
id = "lamplight"
kind = "solid"
color = [1.0, 1.0, 1.0, 1.0]
[[outputs]]
id = "left"
width = 1920
height = 1080
[[surfaces]]
id = "wall"
output = "left"
source = "clip"
warp = { kind = "quad", corners = [{ x = 0.1, y = 0.1 }, { x = 0.9, y = 0.1 }, { x = 0.9, y = 0.9 }, { x = 0.1, y = 0.9 }] }
[[game.lamps]]
id = "shelf"
[[ambient.pieces]]
id = "moon"
surface = "wall"
source = "look"
[[ambient.pieces.layers]]
id = "glow"
source = "look"
[solid_light.lamplight]
shape = "lamplight"
warmth_k = 2700.0
soft_edge_pct = 20.0
"#,
    )
    .context("the sample show")
}

/// The address of [`sample`] that `pattern` names.
fn concrete(pattern: &str) -> anyhow::Result<ParamAddress> {
    let source = if pattern.ends_with("audio_reactive") || pattern.ends_with("beats_per_cycle") {
        "look"
    } else if pattern.ends_with("/dial") {
        "sky"
    } else if [
        "brightness",
        "warmth",
        "softness",
        "match_controllers",
        "color/r",
        "color/g",
        "color/b",
        "color/a",
    ]
    .iter()
    .any(|p| pattern.ends_with(p))
    {
        "lamplight"
    } else {
        "clip"
    };
    let filled = pattern
        .replace("/surface/<id>", "/surface/wall")
        .replace("/output/<id>", "/output/left")
        .replace("/piece/<id>", "/piece/moon")
        .replace("/layer/<lid>", "/layer/glow")
        .replace("/source/<id>", &format!("/source/{source}"))
        .replace("<number>", "1")
        .replace("<n>", "0")
        .replace("<edge>", "right");
    ParamAddress::parse(&filled).with_context(|| format!("the address {pattern}"))
}

/// What the project keeps after `value` is sent to `address`; `None` when it refuses it.
fn kept(show: &Project, address: &ParamAddress, value: f64) -> Option<f64> {
    let mut project = show.clone();
    project
        .apply_patch(&ParamPatch {
            address: address.clone(),
            value: ParamValue::Number(value),
        })
        .ok()?;
    project.get_param(address)?.as_f64()
}

fn number(value: f64) -> String {
    format!("{}", (value * 1000.0).round() / 1000.0)
}

/// The type and range of an address, found by asking the project.
fn takes(show: &Project, osc: &Osc) -> anyhow::Result<String> {
    if !osc.takes.is_empty() {
        return Ok(osc.takes.to_string());
    }
    let address = concrete(osc.address)?;
    Ok(match show.get_param(&address) {
        Some(ParamValue::Bool(_)) => "0 or 1".into(),
        Some(ParamValue::Text(_)) => "text".into(),
        Some(ParamValue::Number(_)) => {
            match (kept(show, &address, -1e9), kept(show, &address, 1e9)) {
                // Both ends kept as sent: there is no limit to name.
                (Some(low), Some(high)) if low <= -1e9 && high >= 1e9 => "any number".into(),
                (Some(low), Some(high)) => format!("{} to {}", number(low), number(high)),
                _ => "a number".into(),
            }
        }
        None => anyhow::bail!("{} is not a value of the project", osc.address),
    })
}

/// Whether GO changes it: the addresses a cue stores, from the code that stores them.
fn in_cues(osc: &Osc, live: &[String]) -> bool {
    osc.takes.is_empty() && concrete(osc.address).is_ok_and(|a| live.contains(&a.to_string()))
}

fn osc_page() -> anyhow::Result<String> {
    let show = sample()?;
    let live = lumap_core::cues::live_addresses(&show);
    let mut out = String::from(concat!(
        "# OSC addresses\n\n",
        "Every message lumap answers and sends. Switch OSC on in **Perform > Control**, on the ",
        "**Control from other apps (OSC)** card: choose a port (9000 at first) and press ",
        "**Start listening**.\n\n",
        "Each message has one value, the first argument. `<id>` is the name of a surface, ",
        "projector, cue or piece of content, as the app shows it. `<number>` is a lamp's, under ",
        "**More** on its controller's card. A message without a value ",
        "counts as 1. A number past its range is set to the nearest end. Messages may come in ",
        "bundles; bundles inside bundles count up to 8 deep, and a packet that nests them deeper ",
        "than 32 is thrown away whole. \"In cues\" says whether ",
        "a cue stores the value, so GO can fade it.\n\n",
        "A button on a control surface often sends 1 when it is pressed and 0 when it is let ",
        "go. lumap hears the 0 and does nothing with it, so letting go of a GO, Back, Pause or ",
        "Resume button never fires it a second time. A cue message with no argument, or with ",
        "a single Nil argument (some senders bang a trigger that way), is a press. ",
        "A GO of one cue while the pre-show ",
        "countdown runs ends the countdown, and the show stays on that cue.\n\n",
        "To copy the address of something on screen, right-click its slider and choose ",
        "**Copy OSC path**. Widgets, clocks and pets have more addresses than this page lists; ",
        "that menu shows them.\n",
    ));
    let mut group = "";
    for osc in OSC_ADDRESSES {
        let first = osc.address[1..].split('/').next().unwrap_or_default();
        if first != group {
            group = first;
            let _ = write!(
                out,
                "\n## /{group}\n\n| Address | What it does | Value | Example | In cues |\n|---|---|---|---|---|\n"
            );
        }
        let _ = writeln!(
            out,
            "| `{}` | {} | {} | `{}` | {} |",
            cell(osc.address),
            cell(osc.what),
            cell(&takes(&show, osc)?).replace("<name>", "a clip's name"),
            cell(osc.example),
            if in_cues(osc, &live) { "yes" } else { "no" }
        );
    }
    out.push_str(concat!(
        "\n## What lumap sends back\n\n",
        "Type `host:port` into **Send changes to (address:port)** on the OSC card and press ",
        "**Send changes back**. Every change, from the screen, a cue, MIDI or the phone remote, ",
        "then goes out as the same address and value, so the faders on your controller follow ",
        "the app.\n\n",
        "A message lumap refuses is answered there too, on `/lumap/error`: a sentence that says ",
        "why (the address is not one lumap knows, the value is the wrong kind, it cannot be ",
        "done now), then how many messages lumap has refused since it started. It answers at ",
        "most once a second in all, with the newest. The same sentence shows on the status line, ",
        "after what stands there. A game message (`/game/enabled` and the sounds) is answered ",
        "on `/lumap/refused` instead. Sending a value that is set already is not refused.\n\n",
        "## What runs first\n\n",
        "`/show/blackout` runs before anything else that is waiting, in the frame it arrives, ",
        "and is never thrown away; of several in one frame the last sent counts, so on, then ",
        "off, ends lit. GO, Back, stop, pause, resume and seek run in the frame they ",
        "arrive too (64 at most), in the order they were sent; of a run of seeks only the ",
        "newest. Of everything else lumap runs 64 messages a frame, in the order they ",
        "came, and keeps 4,096 waiting; past that the oldest are let go.\n\n",
        "## What lumap sends to a game\n\n",
        "While Game Mode is on, lumap sends what the camera sees, the players and the phone game ",
        "pad to the game, on port 9001 unless Game Mode names another.\n\n",
        "| Address | What it says | Values | Example |\n|---|---|---|---|\n",
    ));
    for osc in VISION_OSC {
        let _ = writeln!(
            out,
            "| `{}` | {} | {} | `{}` |",
            osc.address,
            cell(osc.what),
            cell(osc.takes),
            osc.example
        );
    }
    Ok(out)
}

/// Help text as one line of Markdown.
fn help(text: Option<&clap::builder::StyledStr>) -> String {
    cell(&text.map(ToString::to_string).unwrap_or_default())
}

/// One command: what it is for, its usage, its options and its example.
fn command_section(
    out: &mut String,
    command: &mut clap::Command,
    path: &str,
) -> anyhow::Result<()> {
    let title = format!("lumap {path}").trim_end().to_string();
    let about = help(command.get_long_about().or(command.get_about()));
    let usage = command.render_usage().to_string();
    let usage = usage.trim_start_matches("Usage: ").trim();
    let _ = write!(out, "\n## {title}\n\n{}", about.trim_end_matches('.'));
    let _ = write!(out, ".\n\n```text\n{usage}\n```\n");
    let args: Vec<&clap::Arg> = command
        .get_arguments()
        .filter(|a| !a.is_hide_set() && !matches!(a.get_id().as_str(), "help" | "version"))
        .collect();
    if !args.is_empty() {
        out.push_str("\n| Option | What it does | If you leave it out |\n|---|---|---|\n");
    }
    for arg in args {
        let value = arg
            .get_value_names()
            .filter(|_| arg.get_action().takes_values())
            .map(|n| format!("<{}>", n.join("> <")))
            .unwrap_or_default();
        let name = match (arg.get_short(), arg.get_long()) {
            (Some(s), Some(l)) => format!("-{s}, --{l} {value}"),
            (None, Some(l)) => format!("--{l} {value}"),
            (Some(s), None) => format!("-{s} {value}"),
            (None, None) => value,
        };
        let default = arg
            .get_default_values()
            .iter()
            .map(|v| v.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(", ");
        let default = match (arg.is_required_set(), default.as_str()) {
            (true, _) => "you must give it".to_string(),
            (_, "" | "false") => "-".to_string(),
            (_, d) => format!("`{d}`"),
        };
        let what = help(arg.get_long_help().or(arg.get_help()));
        let _ = writeln!(out, "| `{}` | {what} | {default} |", name.trim());
    }
    let (_, example, what) = EXAMPLES
        .iter()
        .find(|(p, ..)| *p == path)
        .with_context(|| format!("no example for `{title}` in cli_help.rs"))?;
    let _ = write!(out, "\nExample: {what}\n\n```text\n{example}\n```\n");
    Ok(())
}

/// Every command a person can type, with the path to it.
fn commands(command: &clap::Command, path: &str, out: &mut Vec<(String, clap::Command)>) {
    let below: Vec<&clap::Command> = command
        .get_subcommands()
        .filter(|c| c.get_name() != "help" && !c.is_hide_set())
        .collect();
    // `lumap assistant` by itself does nothing but list what is under it.
    if path.is_empty() || below.is_empty() {
        out.push((path.to_string(), command.clone()));
    }
    for sub in below {
        let path = format!("{path} {}", sub.get_name()).trim().to_string();
        commands(sub, &path, out);
    }
}

fn all_commands() -> Vec<(String, clap::Command)> {
    let mut root = cli_help::command::<crate::Args>();
    root.build();
    let mut out = Vec::new();
    commands(&root, "", &mut out);
    out
}

fn cli_page() -> anyhow::Result<String> {
    let mut out = String::from(concat!(
        "# Command line\n\n",
        "Everything lumap does without its window, and the options for starting it. Type ",
        "`lumap --help`, or `lumap <command> --help`, for the same text. On Windows, open a ",
        "terminal in the folder lumap is installed in, or type the whole path to `lumap.exe`.\n",
    ));
    for (path, mut command) in all_commands() {
        command_section(&mut out, &mut command, &path)?;
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_pages_are_what_the_code_says() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference");
        for (name, text) in pages().unwrap() {
            let committed = std::fs::read_to_string(dir.join(name))
                .unwrap_or_default()
                .replace("\r\n", "\n");
            assert!(
                committed == with_front(&dir.join(name), &text),
                "docs/reference/{name} is not what the code says: run `cargo xtask reference` \
                 and commit what it writes"
            );
        }
    }

    #[test]
    fn pages_are_ascii_and_read_their_ranges_from_the_project() {
        for (name, text) in pages().unwrap() {
            assert!(text.is_ascii(), "{name}: the docs are written in ASCII");
        }
        assert!(shortcuts_page().contains("| `1-5` / `Ctrl+1-5` |"));
        let osc = osc_page().unwrap();
        assert!(
            osc.contains("| `/show/master` | Brightness of the whole show | 0 to 1 |"),
            "{osc}"
        );
        assert!(osc.contains("| `/output/<id>/blend/gamma` |"), "{osc}");
    }

    #[test]
    fn front_matter_survives_a_rewrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("osc.md");
        std::fs::write(&path, "---\nupdated: 2026-12-15\n---\n# Old\n").unwrap();
        write(dir.path()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with("---\nupdated: 2026-12-15\n---\n# OSC addresses\n"),
            "{text}"
        );
    }

    #[test]
    fn every_address_a_cue_stores_is_listed() {
        let listed: Vec<String> = OSC_ADDRESSES
            .iter()
            .filter(|o| o.takes.is_empty())
            .map(|o| concrete(o.address).unwrap().to_string())
            .collect();
        for address in lumap_core::cues::live_addresses(&sample().unwrap()) {
            assert!(listed.contains(&address), "{address} is not listed");
        }
    }

    #[test]
    fn every_core_and_control_osc_address_is_in_osc_addresses() {
        let must_exist = [
            "/camera/hands",
            "/screens/cover",
            "/cue/active",
            "/cue/next",
            "/lumap/error",
            "/show/blackout",
            "/show/master",
            "/show/go_guard",
            "/music/volume",
            "/music/outside",
            "/source/<id>/color/r",
            "/source/<id>/color/g",
            "/source/<id>/color/b",
            "/source/<id>/color/a",
            "/game/enabled",
            "/game/stream_vision",
            "/game/fallback_to_ambient",
            "/game/keep_game_focus",
            "/game/tilt",
            "/game/spout_sender",
            "/game/osc_port",
            "/game/difficulty",
            "/game/deadzone",
            "/game/vibration",
            "/game/vibration_percent",
            "/game/rumble",
            "/game/hello",
            "/game/sound/place",
            "/game/lightbar",
            "/ambient/enabled",
            "/ambient/part_cross_minutes",
            "/ambient/check_position",
            "/ambient/level",
            "/ambient/sound",
            "/ambient/sound_level",
            "/ambient/style_pack",
            "/ambient/piece/<id>/opacity",
            "/ambient/piece/<id>/visible",
            "/ambient/piece/<id>/backdrop",
            "/ambient/piece/<id>/blend",
            "/ambient/piece/<id>/style_pack",
            "/ambient/piece/<id>/layer/<lid>/opacity",
            "/ambient/piece/<id>/layer/<lid>/visible",
            "/ambient/piece/<id>/layer/<lid>/blend",
            "/ambient/follower/pin",
            "/ambient/follower/<id>/pin",
            "/ambient/follower/zone",
            "/lumap/follower/pin",
            "/lumap/follower/<id>/pin",
            "/lumap/follower/zone",
        ];
        for addr in must_exist {
            assert!(
                OSC_ADDRESSES.iter().any(|o| o.address == addr),
                "{addr} is missing from OSC_ADDRESSES"
            );
        }
    }

    #[test]
    fn every_example_message_is_for_its_own_address() {
        for osc in OSC_ADDRESSES.iter().chain(VISION_OSC) {
            let sent = osc.example.split(' ').next().unwrap();
            ParamAddress::parse(sent).unwrap();
            let (want, got): (Vec<&str>, Vec<&str>) =
                (osc.address.split('/').collect(), sent.split('/').collect());
            assert_eq!(want.len(), got.len(), "{}", osc.example);
            for (w, g) in want.iter().zip(&got) {
                assert!(w.starts_with('<') || w == g, "{}", osc.example);
            }
        }
    }

    /// The `TouchDesigner` starter's script.
    const TOUCHDESIGNER: &str =
        include_str!("../../../../examples/touchdesigner-starter/lumap_touchdesigner.py");

    #[test]
    fn the_touchdesigner_script_hears_what_lumap_sends_number_for_number() {
        let heard: Vec<(&str, usize)> = TOUCHDESIGNER
            .lines()
            .filter_map(|l| l.trim().strip_prefix("'/lumap/"))
            .filter_map(|l| l.strip_suffix("',")?.split_once("': '"))
            .map(|(address, names)| (address, names.split_whitespace().count()))
            .collect();
        assert!(heard.len() >= 17, "{heard:?}");
        for (address, names) in heard {
            let address = format!("/lumap/{address}");
            let sent = VISION_OSC
                .iter()
                .find(|o| o.address == address)
                .unwrap_or_else(|| panic!("lumap sends no {address}"));
            assert!(!sent.what.starts_with("Planned"), "{address}");
            let numbers = sent.example.split_whitespace().count() - 1;
            assert_eq!(names, numbers, "{address}");
        }
    }

    #[test]
    fn the_touchdesigner_script_and_its_guide_send_what_lumap_answers() {
        let guide = include_str!("../../../../docs/developers/touchdesigner.md");
        for (text, least) in [(TOUCHDESIGNER, 1), (guide, 2)] {
            let sent: Vec<&str> = text
                .split("sendOSC('")
                .skip(1)
                .filter_map(|rest| rest.split('\'').next())
                .collect();
            assert!(sent.len() >= least, "{sent:?}");
            for address in sent {
                assert!(
                    OSC_ADDRESSES.iter().any(|o| o.address == address),
                    "lumap answers no {address}"
                );
            }
        }
    }

    #[test]
    fn the_touchdesigner_script_starts_from_the_same_name_and_ports() {
        use lumap_core::game::{DEFAULT_OSC_PORT, DEFAULT_SPOUT_SENDER};
        for said in [
            format!("or '{DEFAULT_SPOUT_SENDER}'"),
            format!("or {DEFAULT_OSC_PORT})"),
            "port=9000".to_string(),
        ] {
            assert!(TOUCHDESIGNER.contains(&said), "{said}");
        }
    }

    #[test]
    fn every_command_has_an_example_that_parses_and_shows_in_its_help() {
        let all = all_commands();
        assert_eq!(all.len(), EXAMPLES.len(), "one example per command");
        for (path, mut command) in all {
            let (_, example, _) = EXAMPLES.iter().find(|(p, ..)| *p == path).unwrap();
            assert!(
                command.render_help().to_string().contains(example),
                "{path}"
            );
            let words = example
                .split('"')
                .enumerate()
                .flat_map(|(i, part)| {
                    if i % 2 == 1 {
                        vec![part]
                    } else {
                        part.split_whitespace().collect()
                    }
                })
                .collect::<Vec<_>>();
            cli_help::command::<crate::Args>()
                .try_get_matches_from(words)
                .unwrap_or_else(|e| panic!("{example}: {e}"));
        }
    }
}
