//! `lumap`: projection mapping for Windows (and anywhere wgpu runs).
//!
//! With no arguments the editor opens. Subcommands cover the headless workflows that make the
//! app scriptable and testable without a window: `render`, `validate`, `migrate`, `new`.

#![forbid(unsafe_code)]
// Normal Windows launches never open a companion console window.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod cli;
mod cli_assistant;
mod cli_help;
mod cli_logs;
mod cli_pack;
mod cli_scans;
mod editor;
mod logging;
mod one_lumap;
mod theme;
pub use lumap_session::mappings;
pub(crate) use lumap_session::{autosave, recover, settings, update, watchdog};

use clap::{FromArgMatches, Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

/// What `lumap --version` says. A build with the test sandbox on (one `cargo test` made, or
/// `--all-features`) keeps its settings in a throwaway folder: it says so, so it never goes to a
/// rig or into an installer by mistake.
const VERSION: &str = if lumap_session::folders::TEST_SANDBOX {
    concat!(env!("CARGO_PKG_VERSION"), " (test sandbox)")
} else {
    env!("CARGO_PKG_VERSION")
};

/// Projection mapping editor and show player.
#[derive(Debug, Parser)]
#[command(name = "lumap", version = VERSION, about, long_about = None)]
#[allow(clippy::struct_excessive_bools)]
struct Args {
    /// Project file to open in the editor.
    project: Option<PathBuf>,

    /// Start with a blank show (Start menu action).
    #[arg(long, conflicts_with = "project")]
    new_show: bool,

    /// Show the native Open dialog at launch.
    #[arg(long, conflicts_with = "project")]
    open_show: bool,

    /// Open updates and look for new releases at launch.
    #[arg(long, conflicts_with = "project")]
    check_updates: bool,

    /// UDP port for OSC control (0 disables; omit to use the saved setting, 9000 by default).
    #[arg(long)]
    osc_port: Option<u16>,

    /// Serve the lab: a local automation API for driving lumap from scripts (see docs/developers/lab.md).
    #[arg(long)]
    lab: bool,

    /// Port for the lab (with --lab).
    #[arg(long, default_value_t = 7414)]
    lab_port: u16,

    /// Set by lumap when it starts itself again after the graphics card stopped answering.
    #[arg(long, hide = true, global = true)]
    resumed_at: Option<u64>,

    /// When it started itself again before that (comma separated), for the cap on restarts.
    #[arg(long, hide = true, global = true)]
    resumed_before: Option<String>,

    /// The show that was open then.
    #[arg(long, hide = true, global = true)]
    resume_project: Option<PathBuf>,

    /// A projector window that was open then.
    #[arg(long, hide = true, global = true)]
    resume_window: Vec<String>,

    /// Show mode was on then.
    #[arg(long, hide = true, global = true)]
    resume_show: bool,

    /// The cue that was on the wall then.
    #[arg(long, hide = true, global = true)]
    resume_cue: Option<String>,

    /// Where the show clock stood then, in seconds.
    #[arg(long, hide = true, global = true)]
    resume_clock: Option<f64>,

    /// Blackout was on then.
    #[arg(long, hide = true, global = true)]
    resume_blackout: bool,

    /// Where Master stood then, 0 to 1.
    #[arg(long, hide = true, global = true)]
    resume_master: Option<f64>,

    /// What lumap was stuck in, when that is why it started again.
    #[arg(long, hide = true, global = true)]
    resume_stuck: Option<String>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Open a project straight into locked show mode with every output window up.
    Show {
        /// Project file; omit it for the show opened last.
        project: Option<PathBuf>,
        /// Started with the computer: the ambient scene goes up at once (see Settings, Start
        /// with Windows, which writes this command).
        #[arg(long)]
        start_up: bool,
        /// UDP port for OSC control (0 disables; omit to use the saved setting, 9000 by default).
        #[arg(long)]
        osc_port: Option<u16>,
        /// Seconds a frame may be stuck before lumap starts again with the show as it was. A
        /// live show does that after 20 seconds without this.
        #[arg(long)]
        restart_on_stall: Option<f64>,
        /// Serve the phone remote on this port (0 disables; omit to use the saved setting).
        #[arg(long)]
        remote_port: Option<u16>,
    },
    /// Render outputs to PNG files without opening a window.
    Render(cli::RenderArgs),
    /// Check a project file and report problems. What opening puts right is a warning. Exit code 1 when there are errors.
    Validate {
        /// Project file.
        project: PathBuf,
        /// Print one JSON object per fault or warning, one per line.
        #[arg(long)]
        json: bool,
    },
    /// Rewrite a project file in the current schema, as lumap opens it, saying what it put right.
    /// A show that holds a smart home access token, a home address or safety alert sources is not
    /// written over: give --out, and they stay out of the new file.
    Migrate {
        /// Project file.
        project: PathBuf,
        /// Write here instead of in place.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Write the two-projector demo project.
    New {
        /// Destination `.lumap.toml`.
        path: PathBuf,
        /// Overwrite an existing file.
        #[arg(long)]
        force: bool,
        /// Put a built-in look (for example "Campfire") on every surface.
        #[arg(long)]
        look: Option<String>,
    },
    /// List the built-in looks.
    Looks,
    /// Write the app icon as a Windows `.ico` (the installer and the executable use it).
    Icon {
        /// Destination `.ico`.
        out: PathBuf,
    },
    /// Write the docs pages made from the app's own tables (`cargo xtask reference`).
    #[command(hide = true)]
    Reference {
        /// Folder to write `shortcuts.md`, `osc.md` and `cli.md` into.
        dir: PathBuf,
    },
    /// Copy a recording of a show cut to where its projectors show, at the video's own shape.
    CropRecording {
        /// The recording.
        video: PathBuf,
        /// The show it is a recording of (its scans say where the projectors show).
        show: PathBuf,
        /// Write the cropped copy again when it is there already.
        #[arg(long)]
        force: bool,
    },
    /// Export a show's projector & surface calibration (plus optional scans) as `.lumap-map.toml`.
    ExportMapping {
        /// Source show `.lumap.toml`.
        project: PathBuf,
        /// Destination `.lumap-map.toml` path.
        #[arg(long, short = 'o')]
        out: PathBuf,
        /// Spot name stored inside the exported mapping.
        #[arg(long)]
        name: Option<String>,
        /// Placement note stored inside the exported mapping.
        #[arg(long)]
        note: Option<String>,
        /// Omit camera scans when exporting.
        #[arg(long)]
        no_scans: bool,
    },
    /// Import a `.lumap-map.toml` room mapping onto a show file while keeping existing content.
    /// A show that holds a smart home access token, a home address or safety alert sources is not
    /// written over: give --out, and they stay out of the new file.
    ImportMapping {
        /// Target show `.lumap.toml`.
        project: PathBuf,
        /// `.lumap-map.toml` mapping to apply.
        mapping: PathBuf,
        /// Write to this show path instead of updating `project` in place.
        #[arg(long, short = 'o')]
        out: Option<PathBuf>,
    },
    /// List saved room spots in the user library.
    Mappings,
    /// Bundle a show with its media into a portable folder or `.zip` with relative paths.
    Pack(cli_pack::PackArgs),
    /// List the room scans in a show's scan folder that nothing names any more, with their
    /// sizes; with `--yes`, move them into `<show>.scan/.lumap-removed`, kept 30 days; with
    /// `--delete-old`, delete for good the ones moved there more than 30 days ago.
    Scans {
        #[command(flatten)]
        asked: cli_scans::Asked,
        /// The show file.
        project: PathBuf,
    },
    /// Read lumap's own logs: why the last run failed, which runs are kept, a report to send.
    Logs {
        /// What to do with them.
        #[command(subcommand)]
        what: cli_logs::LogsCommand,
    },
    /// Export a Game Mode Stage Kit (`stage.json` and `stage_template.png`) for Unity or other engines.
    ExportStage {
        /// Project file.
        project: PathBuf,
        /// Output directory for `stage.json` and `stage_template.png`.
        #[arg(long, default_value = "stage-kit")]
        out: PathBuf,
        /// Also export baked 16-bit UV warp maps, L8 edge-blend masks, and `LumapBakedWarp.shader`.
        #[arg(long)]
        baked_warp: bool,
        /// Export the Complete Game Kit: the baked warps plus the Unity (Built-in, URP, HDRP),
        /// Godot 4 and `TouchDesigner` starter packs.
        #[arg(long)]
        complete: bool,
    },
    /// Run a stdio MCP server forwarding Companion tool calls to a running lumap Remote server.
    McpCompanion {
        /// Host:port (or http:// URL) of the running lumap Phone Remote server.
        #[arg(long, default_value = "127.0.0.1:8080")]
        remote: String,
        /// Key for the MCP server (required; copy from Companion studio > Connect AI). Give it
        /// with `LUMAP_REMOTE_TOKEN` (better: other programs on this computer cannot read it),
        /// `--token`, or `?token=` in the `--remote` URL.
        #[arg(long)]
        token: Option<String>,
        /// Tools offered: `companion` (the companion only), `show` (plus live-safe commands
        /// and queries) or `studio` (every command the MCP client may run).
        #[arg(long, default_value = "companion")]
        profile: String,
    },
    /// Lumap Co-Pilot from the command line (`fix-scan`, `chat`, `eval`, `prompts`).
    Assistant(cli::AssistantArgs),
}

/// Sets this build's finishing tile aside when its key lies beside the settings file.
fn set_tile_aside() {
    let key = settings::settings_path()
        .and_then(|p| std::fs::read_to_string(p.with_file_name("finish.key")).ok());
    if let Some(key) = key {
        lumap_render::tile::set_aside(&update::offer::sha256_hex(key.trim().as_bytes()));
    }
}

/// The log's first lines: which lumap this is, where it runs and how it was started.
fn log_start(log_file: Option<&std::path::Path>, kind: &str) {
    // Nothing here asks the system about itself: that takes half a second, and a command
    // should not wait for it. The app says it from its heartbeat thread (`run.machine`).
    logging::started(&logging::Started {
        kind,
        cpus: std::thread::available_parallelism().map_or(1, std::num::NonZero::get),
    });
    // File names, not whole paths: a path names the person, and a log may be sent to someone.
    log::info!(
        "log file {}",
        log_file
            .and_then(std::path::Path::file_name)
            .map_or_else(|| "none".into(), |n| n.to_string_lossy().into_owned())
    );
    log::debug!(
        "arguments: {:?}",
        logging::safe_args(std::env::args().skip(1))
    );
    if lumap_session::folders::TEST_SANDBOX {
        log::warn!(
            "this lumap was built with the test sandbox on: its settings and \
             data live in a throwaway folder, so it is not for a show; build it again with \
             cargo build -p lumap-app"
        );
    }
}

/// What was open before lumap started itself again, when these arguments say it did.
fn resumed(args: &Args) -> Option<editor::Resumed> {
    if let Some(before) = &args.resumed_before {
        // `recover` reads the times from the arguments again for the cap on restarts.
        log::info!("lumap started itself again; it also did at {before} (seconds since 1970)");
    }
    args.resumed_at.map(|_| {
        recover::note_launch_recovery(recover::LaunchRecovery {
            show: args.resume_show,
            cue: args.resume_cue.clone(),
            clock: args.resume_clock,
            blackout: args.resume_blackout,
            master: args.resume_master,
            stuck: args.resume_stuck.clone(),
        });
        editor::Resumed {
            windows: args.resume_window.clone(),
            show: args.resume_show,
            cue: args.resume_cue.clone(),
            blackout: args.resume_blackout,
            master: args.resume_master,
            stuck: args.resume_stuck.clone(),
        }
    })
}

/// Runs the editor (or `lumap show`) as the only lumap on this computer, or says one is open
/// already and closes. The lock is held until the editor returns, and the system lets go of it
/// however this process ends. A restart that started without it (the lumap before stuck in the
/// graphics driver) gets it in the same guard once the one before ends.
fn editor_alone(launch: &editor::Launch) -> anyhow::Result<ExitCode> {
    let marker = one_lumap::marker();
    let resumed = launch.resumed.is_some();
    let Ok(alone) = one_lumap::guard(marker.as_deref(), resumed, one_lumap::RESTART_WAIT) else {
        let lab = launch.lab.is_some();
        let with_a_box = one_lumap::asks_with_a_box(lab, launch.start_up, resumed);
        // A show double-clicked while lumap is open goes to the open one; a start for a show
        // (`lumap show`) or for the lab is not a double-click.
        if let Some(project) = launch.project.as_deref().filter(|_| !launch.show && !lab) {
            let within = lumap_control::hand_over::SEND_WAIT;
            match one_lumap::hand_to_the_open_one(marker.as_deref(), project, within) {
                Some(lumap_control::hand_over::Answer::Opened) => {
                    log::info!("handed the show to the lumap that is open");
                    return Ok(ExitCode::SUCCESS);
                }
                Some(lumap_control::hand_over::Answer::ShowRunning) => {
                    return Ok(one_lumap::say_show_running(with_a_box));
                }
                Some(lumap_control::hand_over::Answer::Busy) => {
                    return Ok(one_lumap::say_waiting(with_a_box));
                }
                Some(lumap_control::hand_over::Answer::Refused) | None => {}
            }
        }
        return Ok(one_lumap::say_already_open(with_a_box));
    };
    if !alone.holds() {
        log::info!("lumap starts without the one-lumap marker for now");
    }
    // Kept as long as `alone`: a second start hands its show to this one.
    let _listening = one_lumap::listen(marker.as_deref());
    // `alone` lives until the editor returns: the lock, taken now or later, is kept that long.
    editor::run(launch)
}

fn main() -> ExitCode {
    let log_file = logging::init();
    set_tile_aside();
    let matches = cli_help::command::<Args>().get_matches();
    let kind = matches.subcommand_name().unwrap_or("editor").to_string();
    let args = Args::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    log_start(log_file.as_deref(), &kind);
    lumap_session::state::private_here::use_this_computers_password_store();
    let resumed = resumed(&args);
    let came_back = resumed.is_some();
    let result = match args.command {
        None => editor_alone(&editor::Launch {
            project: args.resume_project.clone().or(args.project),
            new_show: args.new_show && !came_back,
            open_show: args.open_show && !came_back,
            check_updates: args.check_updates,
            osc_port: args.osc_port,
            show: false,
            restart_on_stall: None,
            remote_port: None,
            lab: args.lab.then_some(args.lab_port),
            resumed,
            start_up: false,
        }),
        Some(Command::Show {
            project,
            start_up,
            osc_port,
            restart_on_stall,
            remote_port,
        }) => editor_alone(&editor::Launch {
            project: args.resume_project.clone().or(project),
            new_show: false,
            open_show: false,
            check_updates: false,
            osc_port,
            show: true,
            restart_on_stall,
            remote_port,
            lab: args.lab.then_some(args.lab_port),
            start_up: start_up && !came_back,
            resumed,
        }),
        Some(Command::Render(render)) => cli::render(&render),
        Some(Command::Validate { project, json }) => cli::validate(&project, json),
        Some(Command::Migrate { project, out }) => cli::migrate(&project, out.as_deref()),
        Some(Command::New { path, force, look }) => cli::new_project(&path, force, look.as_deref()),
        Some(Command::Looks) => cli::list_looks(),
        Some(Command::Icon { out }) => cli::icon(&out),
        Some(Command::Reference { dir }) => editor::docs_reference::write(&dir),
        Some(Command::CropRecording { video, show, force }) => {
            cli::crop_recording(&video, &show, force)
        }
        Some(Command::ExportMapping {
            project,
            out,
            name,
            note,
            no_scans,
        }) => cli::export_mapping(&project, &out, name.as_deref(), note.as_deref(), no_scans),
        Some(Command::ImportMapping {
            project,
            mapping,
            out,
        }) => cli::import_mapping(&project, &mapping, out.as_deref()),
        Some(Command::Mappings) => Ok(cli::list_mappings()),
        Some(Command::Pack(pack)) => cli_pack::run(&pack),
        Some(Command::Scans { project, asked }) => cli_scans::run(&project, asked),
        Some(Command::Logs { what }) => cli_logs::run(&what),
        Some(Command::ExportStage {
            project,
            out,
            baked_warp,
            complete,
        }) => cli::export_stage(&project, &out, baked_warp, complete),
        Some(Command::McpCompanion {
            remote,
            token,
            profile,
        }) => cli::mcp_companion(&remote, token.as_deref(), &profile),
        Some(Command::Assistant(assistant)) => cli::assistant(&assistant),
    };
    match result {
        Ok(code) => {
            logging::ended(None);
            code
        }
        Err(e) => {
            logging::ended(Some(&format!("{e:#}")));
            failed(&e)
        }
    }
}

/// Says on the console what went wrong, and what that means to whoever started lumap.
#[allow(clippy::print_stderr)]
fn failed(e: &anyhow::Error) -> ExitCode {
    eprintln!("error: {e:#}");
    ExitCode::from(2)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod launch_tests {
    use super::*;

    #[test]
    fn start_menu_launch_actions_parse() {
        let new = Args::try_parse_from(["lumap", "--new-show"]).unwrap();
        assert!(new.new_show && !new.open_show && !new.check_updates);
        let open = Args::try_parse_from(["lumap", "--open-show"]).unwrap();
        assert!(open.open_show && !open.new_show);
        let updates = Args::try_parse_from(["lumap", "--check-updates"]).unwrap();
        assert!(updates.check_updates && !updates.new_show);
        assert!(Args::try_parse_from(["lumap", "example.toml", "--new-show"]).is_err());
    }

    #[test]
    fn a_restart_after_the_graphics_card_went_parses_wherever_it_lands() {
        let again = [
            recover::AT,
            "50",
            recover::PROJECT,
            "room.toml",
            recover::WINDOW,
            "wall",
            recover::WINDOW,
            "floor",
            recover::SHOW,
            recover::CUE,
            "c2",
            recover::STUCK,
            "the panels",
        ];
        let editor =
            Args::try_parse_from(["lumap", "--new-show"].into_iter().chain(again)).unwrap();
        assert_eq!(editor.resumed_at, Some(50));
        assert_eq!(editor.resume_project, Some(PathBuf::from("room.toml")));
        assert_eq!(editor.resume_window, ["wall", "floor"]);
        assert!(editor.resume_show);
        assert_eq!(editor.resume_cue.as_deref(), Some("c2"));
        assert_eq!(editor.resume_stuck.as_deref(), Some("the panels"));
        let show =
            Args::try_parse_from(["lumap", "show", "room.toml"].into_iter().chain(again)).unwrap();
        assert_eq!(show.resumed_at, Some(50));
        assert_eq!(show.resume_window, ["wall", "floor"]);
        // The times of the restarts before, which the cap on restarts counts, parse too, as
        // the third restart writes them.
        let quiet = recover::Resume::default();
        let second = recover::args(&[std::ffi::OsString::from("--new-show")], &quiet, 50);
        let third = recover::args(&second, &quiet, 200);
        let args = Args::try_parse_from(std::iter::once("lumap".into()).chain(third)).unwrap();
        assert_eq!(args.resumed_at, Some(200));
        assert_eq!(args.resumed_before.as_deref(), Some("50"));
    }

    /// Values that start with `-` (a cue id, a window id, a Master below zero from a
    /// hand-edited show) still parse: every value is joined to its flag.
    #[test]
    fn a_restart_parses_values_that_start_with_a_dash() {
        let resume = recover::Resume {
            project: Some(PathBuf::from("-room.toml")),
            windows: vec!["-wall".into()],
            show: true,
            cue: Some("-c1".into()),
            clock: Some(102.0),
            blackout: true,
            master: Some(-0.2),
            stuck: Some("-x".into()),
        };
        let again = recover::args(&[std::ffi::OsString::from("--new-show")], &resume, 50);
        let args =
            Args::try_parse_from(std::iter::once(std::ffi::OsString::from("lumap")).chain(again))
                .unwrap();
        assert_eq!(args.resumed_at, Some(50));
        assert_eq!(args.resume_project, Some(PathBuf::from("-room.toml")));
        assert_eq!(args.resume_window, ["-wall"]);
        assert_eq!(args.resume_cue.as_deref(), Some("-c1"));
        assert_eq!(args.resume_clock, Some(102.0));
        assert_eq!(args.resume_stuck.as_deref(), Some("-x"));
        assert_eq!(args.resume_master, Some(0.0));
        assert!(args.resume_show && args.resume_blackout && args.new_show);
        let negative_zero = recover::Resume {
            master: Some(-0.0),
            ..recover::Resume::default()
        };
        let again = recover::args(&[], &negative_zero, 50);
        let args =
            Args::try_parse_from(std::iter::once(std::ffi::OsString::from("lumap")).chain(again))
                .unwrap();
        assert_eq!(args.resume_master, Some(0.0));
    }

    /// A restart in the middle of a show comes back with Blackout and Master as they were
    /// pressed live, not as the show's file has them.
    #[test]
    fn a_restart_mid_show_keeps_blackout_and_master_as_they_were_live() {
        let start = |file_blackout: bool, resume: &recover::Resume| {
            let mut project = lumap_core::project::demo_project();
            project.blackout = file_blackout;
            project.master = 1.0;
            let mut editor = editor::Editor::new(project, None);
            editor.store_cue("first", 0.0);
            let resume = recover::Resume {
                show: true,
                cue: Some(editor.project.cues[0].id.clone()),
                ..resume.clone()
            };
            let again = recover::args(&[], &resume, 50);
            let args = Args::try_parse_from(
                std::iter::once(std::ffi::OsString::from("lumap")).chain(again),
            )
            .unwrap();
            let resumed = resumed(&args).unwrap();
            resumed.go_live(&mut editor);
            assert!(editor.show_mode);
            editor
        };
        // Blacked out and Master pulled to 20 % live, then stuck: it comes back dark.
        let dark = recover::Resume {
            blackout: true,
            master: Some(0.2),
            ..recover::Resume::default()
        };
        let editor = start(false, &dark);
        assert!(editor.project.blackout, "the wall came back lit");
        assert!((editor.project.master - 0.2).abs() < 1e-9);
        // Blackout was on when it went live (so the autosave has it) and lifted since: it
        // comes back lit, with the cue on the wall.
        let lit = recover::Resume {
            blackout: false,
            master: Some(0.8),
            ..recover::Resume::default()
        };
        let editor = start(true, &lit);
        assert!(!editor.project.blackout, "a lifted Blackout came back on");
        assert!((editor.project.master - 0.8).abs() < 1e-9);
        assert_eq!(
            editor.cue_on_the_wall(),
            Some(editor.project.cues[0].id.as_str())
        );
    }

    #[test]
    fn the_command_that_starts_with_the_computer_parses() {
        let line = lumap_sources::live_input::startup::show_command(
            std::path::Path::new("lumap"),
            std::path::Path::new("room.lumap.toml"),
        );
        let words: Vec<&str> = line.split(' ').map(|w| w.trim_matches('"')).collect();
        let args = Args::try_parse_from(words).unwrap();
        let Some(Command::Show {
            project,
            start_up,
            restart_on_stall,
            ..
        }) = args.command
        else {
            panic!("not a show: {line}")
        };
        assert_eq!(project, Some(PathBuf::from("room.lumap.toml")));
        assert!(start_up);
        assert!(restart_on_stall.is_some_and(|s| (s - 30.0).abs() < 1e-9));
        // what the installer writes: the show opened last
        let bare = Args::try_parse_from(["lumap", "show", "--start-up"]).unwrap();
        assert!(matches!(
            bare.command,
            Some(Command::Show {
                project: None,
                start_up: true,
                ..
            })
        ));
    }

    #[test]
    fn assistant_cli_subcommands_parse_and_check_prompts() {
        let prompts = Args::try_parse_from(["lumap", "assistant", "prompts", "--check"]).unwrap();
        let Some(Command::Assistant(a)) = prompts.command else {
            panic!("expected Assistant command");
        };
        assert_eq!(cli::assistant(&a).unwrap(), ExitCode::SUCCESS);

        let eval = Args::try_parse_from(["lumap", "assistant", "eval"]).unwrap();
        let Some(Command::Assistant(e)) = eval.command else {
            panic!("expected Assistant command");
        };
        assert_eq!(cli::assistant(&e).unwrap(), ExitCode::SUCCESS);
    }
}
