//! One worked example for every command, shown at the end of `lumap <command> --help` and on
//! `docs/reference/cli.md`, which `docs_reference.rs` writes from the same clap command.

use clap::{Command, CommandFactory};

/// `command path`, the example, and what it does.
pub const EXAMPLES: &[(&str, &str, &str)] = &[
    ("", "lumap show.lumap.toml", "Open a show in the editor."),
    (
        "show",
        "lumap show show.lumap.toml --remote-port 8080 --restart-on-stall 30",
        "Start the show locked, with the phone remote on, and start again if the picture stops for 30 seconds.",
    ),
    (
        "render",
        "lumap render show.lumap.toml --out frames",
        "Write one picture per projector into the folder frames.",
    ),
    (
        "validate",
        "lumap validate show.lumap.toml",
        "Say what is wrong with a show, before the audience does.",
    ),
    (
        "migrate",
        "lumap migrate old.lumap.toml --out new.lumap.toml",
        "Bring a show from an older lumap up to date, in a new file.",
    ),
    (
        "new",
        "lumap new party.lumap.toml --look Campfire",
        "Start a show with the Campfire look on every surface.",
    ),
    ("looks", "lumap looks", "List the names --look takes."),
    (
        "icon",
        "lumap icon assets/lumap.ico",
        "Draw the app's icon again (for people building lumap).",
    ),
    (
        "crop-recording",
        "lumap crop-recording take.mp4 show.lumap.toml",
        "Cut a recording of the wall down to where the projectors shine.",
    ),
    (
        "export-mapping",
        "lumap export-mapping show.lumap.toml -o hall.lumap-map.toml --name Hall",
        "Keep how the projectors fit this room, without what they show.",
    ),
    (
        "import-mapping",
        "lumap import-mapping party.lumap.toml hall.lumap-map.toml",
        "Put another show on the same walls.",
    ),
    ("mappings", "lumap mappings", "List the rooms you saved."),
    (
        "pack",
        "lumap pack show.lumap.toml -o portable-show.zip --zip",
        "Bundle a show and its media into one portable zip with relative paths.",
    ),
    (
        "scans",
        "lumap scans --clean show.lumap.toml",
        "List the room scans the show no longer uses, with their sizes; add --yes to move them away.",
    ),
    (
        "logs why",
        "lumap logs why",
        "lumap failed: read what its last run left behind, and how it ended.",
    ),
    (
        "logs list",
        "lumap logs list",
        "See which runs still have their logs, and which of them died.",
    ),
    (
        "logs report",
        "lumap logs report --out Desktop",
        "Put the last run's logs and the verdict in one folder to send, your name taken out.",
    ),
    (
        "export-stage",
        "lumap export-stage show.lumap.toml --out stage-kit --complete",
        "Write everything a Unity or Godot game needs to know about the room.",
    ),
    (
        "mcp-companion",
        "lumap mcp-companion --remote 127.0.0.1:8080 --token <key> --profile show",
        "Let an AI app on this computer use lumap's tools, through a running phone remote. Copy the key from Companion studio > Connect AI; better than --token (which other programs on this computer can read), put the key in the variable LUMAP_REMOTE_TOKEN and leave --token out.",
    ),
    (
        "assistant fix-scan",
        "lumap assistant fix-scan --project show.lumap.toml --read-only",
        "Ask the Co-Pilot what is wrong with a scan, without letting it change anything.",
    ),
    (
        "assistant chat",
        "lumap assistant chat \"dim the logo\" --project show.lumap.toml",
        "Ask for a change; the Co-Pilot asks before it makes it.",
    ),
    (
        "assistant eval",
        "lumap assistant eval",
        "Run the Co-Pilot's built-in tests, without the internet (for people building lumap).",
    ),
    (
        "assistant prompts",
        "lumap assistant prompts --check",
        "Check that the Co-Pilot's instructions are current (for people building lumap).",
    ),
];

/// The whole command line, each command's help ending in its example.
pub fn command<C: CommandFactory>() -> Command {
    with_example(C::command(), "")
}

fn with_example(mut command: Command, path: &str) -> Command {
    if let Some((_, example, what)) = EXAMPLES.iter().find(|(p, ..)| *p == path) {
        command = command.after_help(format!("Example:\n  {example}\n      {what}"));
    }
    let names: Vec<String> = command
        .get_subcommands()
        .map(|c| c.get_name().to_string())
        .collect();
    for name in names {
        let path = format!("{path} {name}").trim().to_string();
        command = command.mut_subcommand(&name, |c| with_example(c, &path));
    }
    command
}
