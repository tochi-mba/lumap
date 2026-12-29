//! `lumap assistant`: the Co-Pilot from the command line. `chat` and `fix-scan` run the same
//! in-process agent loop as the editor, streaming from Claude and acting through the command bus
//! (each change previewed with a dry run and approved at the prompt, or with `--yes`).

#![allow(clippy::print_stdout, clippy::print_stderr)]

use anyhow::Context;
use clap::Args;
use lumap_core::project::{demo_project, Project};
use lumap_core::words::count;
use lumap_session::assistant::AssistantEvent;
use lumap_session::assistant_anthropic::{AnthropicClient, CurlTransport, DEFAULT_MODEL};
use lumap_session::assistant_bus::{AssistantEdit, BusTools};
use lumap_session::assistant_loop::{
    build_system_prompt, check_prompt_sync, run_eval_suite, AgentLoop, Effort, LoopConfig,
    LoopOutcome, ModelClient, ModelTurn, PromptMode, TurnMessage, SKILL_MD,
};
use lumap_session::assistant_tools::notes_path;
use lumap_session::state::Editor;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Arguments for `lumap assistant`.
#[derive(Debug, Args)]
pub struct AssistantArgs {
    /// Assistant action (`fix-scan`, `chat`, `eval`, or `prompts`).
    #[command(subcommand)]
    pub command: AssistantCommand,
}

/// Options shared by `chat` and `fix-scan`.
#[derive(Debug, Args)]
pub struct RunOptions {
    /// Show `.lumap.toml` file to work on (loads `<show>.assistant/notes.md`; saved after
    /// approved changes). Without it the Co-Pilot works on the demo show and saves nothing.
    #[arg(long)]
    pub project: Option<PathBuf>,
    /// Claude model.
    #[arg(long, default_value = DEFAULT_MODEL)]
    pub model: String,
    /// Reasoning effort (`low`, `high`, or `xhigh`).
    #[arg(long, default_value = "high")]
    pub effort: String,
    /// Hard USD budget ceiling.
    #[arg(long, default_value_t = 0.50)]
    pub max_budget_usd: f64,
    /// Allow attaching room photos to model messages.
    #[arg(long)]
    pub allow_photos: bool,
    /// Approve every change without asking (each is still dry-run and checked by the bus).
    #[arg(long)]
    pub yes: bool,
    /// Only look: refuse every change.
    #[arg(long)]
    pub read_only: bool,
}

/// Subcommands under `lumap assistant`.
#[derive(Debug, clap::Subcommand)]
pub enum AssistantCommand {
    /// Diagnose and tighten a room scan using the Co-Pilot.
    FixScan {
        /// Run options.
        #[command(flatten)]
        run: RunOptions,
    },
    /// Ask the Co-Pilot something about, or to change, the show.
    Chat {
        /// Question or instruction.
        prompt: String,
        /// Run options.
        #[command(flatten)]
        run: RunOptions,
    },
    /// Run deterministic offline fake-client assistant evaluations.
    Eval,
    /// Generate or verify the system prompt derived from `.claude/skills/lumap-show/SKILL.md`.
    Prompts {
        /// Verify the generated prompt matches `SKILL.md` without drift (exit 1 on drift).
        #[arg(long)]
        check: bool,
        /// Prompt specialization (`fix-scan`, `chat`, or `eval`).
        #[arg(long, default_value = "fix-scan")]
        mode: String,
    },
}

/// `lumap assistant <fix-scan|chat|eval|prompts>`.
pub fn assistant(args: &AssistantArgs) -> anyhow::Result<ExitCode> {
    match &args.command {
        AssistantCommand::Prompts { check, mode } => prompts(*check, mode),
        AssistantCommand::Eval => Ok(eval()),
        AssistantCommand::FixScan { run } => chat(
            run,
            PromptMode::FixScan,
            "Check the room scan and fix what is wrong.",
        ),
        AssistantCommand::Chat { prompt, run } => chat(run, PromptMode::Chat, prompt),
    }
}

fn prompts(check: bool, mode: &str) -> anyhow::Result<ExitCode> {
    let parsed_mode = PromptMode::parse_mode(mode).map_err(anyhow::Error::msg)?;
    let generated = build_system_prompt(SKILL_MD, parsed_mode);
    if !check {
        println!("{generated}");
        return Ok(ExitCode::SUCCESS);
    }
    match check_prompt_sync(SKILL_MD, &generated) {
        Ok(()) => {
            println!(
                "assistant prompts OK ({}, {} bytes)",
                parsed_mode.as_str(),
                generated.len()
            );
            Ok(ExitCode::SUCCESS)
        }
        Err(errors) => {
            for err in errors {
                eprintln!("prompt drift: {err}");
            }
            Ok(ExitCode::from(1))
        }
    }
}

fn eval() -> ExitCode {
    let mut failed = 0usize;
    for (name, res) in run_eval_suite() {
        match res {
            Ok(()) => println!("PASS {name}"),
            Err(e) => {
                eprintln!("FAIL {name}: {e}");
                failed += 1;
            }
        }
    }
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn load_editor(project: Option<&Path>) -> anyhow::Result<Editor> {
    Ok(match project {
        Some(path) => Editor::new(
            Project::load(path).with_context(|| format!("loading {}", path.display()))?,
            Some(path.to_path_buf()),
        ),
        None => Editor::new(demo_project(), None),
    })
}

/// Prints an event as it streams: steps, approval cards with their diff, cost.
pub fn print_event(ev: &AssistantEvent, out: &mut dyn Write) {
    let _ = match ev {
        AssistantEvent::Step { title, detail } if !detail.is_empty() => {
            writeln!(out, "\n[{title}] {detail}")
        }
        AssistantEvent::ApprovalNeeded {
            action,
            summary,
            diff,
            ..
        } => {
            let _ = writeln!(out, "\n{action}: {summary}");
            for d in diff {
                let _ = writeln!(out, "    {}: {} -> {}", d.path, d.before, d.after);
            }
            Ok(())
        }
        AssistantEvent::Error(why) => writeln!(out, "error: {why}"),
        _ => Ok(()),
    };
}

/// Asks `y/N` on `input`; anything but `y`/`yes` is a no.
pub fn ask_yes(input: &mut dyn BufRead, out: &mut dyn Write) -> bool {
    let _ = write!(out, "Apply this change? [y/N] ");
    let _ = out.flush();
    let mut line = String::new();
    input.read_line(&mut line).is_ok()
        && matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn chat(run: &RunOptions, mode: PromptMode, prompt: &str) -> anyhow::Result<ExitCode> {
    let stored = lumap_control::platform::load_claude_key();
    let transport = CurlTransport::from_key_or_env(stored.as_deref()).map_err(|e| {
        anyhow::anyhow!(
            "{} Run `lumap assistant eval` or `lumap assistant prompts --check` offline.",
            lumap_session::assistant_errors::plain_error(&e)
        )
    })?;
    let mut client = AnthropicClient::new(transport);
    client.on_delta(|t| {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(t.as_bytes());
        let _ = out.flush();
    });
    let mut ask = |_: &str, _: &str, _: bool| {
        ask_yes(&mut std::io::stdin().lock(), &mut std::io::stdout().lock())
    };
    run_chat(run, mode, prompt, &mut client, &mut ask)
}

/// Runs one Co-Pilot conversation over `client` on the show `run` names, asking `ask` before
/// each change unless `--yes`.
pub fn run_chat(
    run: &RunOptions,
    mode: PromptMode,
    prompt: &str,
    client: &mut dyn ModelClient,
    ask: &mut dyn FnMut(&str, &str, bool) -> bool,
) -> anyhow::Result<ExitCode> {
    let effort = Effort::parse_effort(&run.effort).map_err(anyhow::Error::msg)?;
    let mut editor = load_editor(run.project.as_deref())?;
    let config = LoopConfig {
        model: run.model.clone(),
        effort,
        max_budget_usd: run.max_budget_usd,
        allow_photos: run.allow_photos,
        read_only: run.read_only,
        notes_file: notes_path(run.project.as_deref()),
        notes_book: lumap_session::consents::default_dir(),
        ..LoopConfig::default()
    };
    let mut ledger: Vec<AssistantEdit> = Vec::new();
    let mut tools = BusTools {
        editor: &mut editor,
        ledger: &mut ledger,
        auto_approve_read_only: true,
        now: 0.0,
    };
    let yes = run.yes;
    let outcome = AgentLoop::new(config).run_streaming(
        prompt,
        mode,
        &mut DynClient(client),
        &mut tools,
        |name, summary, photo| yes || ask(name, summary, photo),
        &mut |ev| print_event(ev, &mut std::io::stdout().lock()),
    );
    finish(&mut editor, &ledger, run.project.is_some(), &outcome)
}

/// Lets a `&mut dyn ModelClient` stand where the loop wants a sized client.
struct DynClient<'a>(&'a mut dyn ModelClient);

impl ModelClient for DynClient<'_> {
    fn step(
        &mut self,
        system: &str,
        config: &LoopConfig,
        messages: &[TurnMessage],
        tools: &[serde_json::Value],
    ) -> Result<ModelTurn, String> {
        self.0.step(system, config, messages, tools)
    }
}

fn finish(
    editor: &mut Editor,
    ledger: &[AssistantEdit],
    has_path: bool,
    outcome: &LoopOutcome,
) -> anyhow::Result<ExitCode> {
    println!(
        "\n\n{turns}, {} in / {} out tokens, about ${:.2}{}",
        outcome.total_input_tokens,
        outcome.total_output_tokens,
        outcome.total_cost_usd,
        if outcome.budget_exceeded {
            " (budget reached)"
        } else {
            ""
        },
        turns = count(outcome.turns, "turn")
    );
    if ledger.is_empty() {
        println!("No changes made.");
    } else if has_path {
        editor.save().map_err(anyhow::Error::msg)?;
        println!("Saved {}.", count(ledger.len(), "Co-Pilot change"));
    } else {
        println!(
            "{changes} made to the demo show; pass --project to keep them.",
            changes = count(ledger.len(), "change")
        );
    }
    let failed = outcome
        .events
        .iter()
        .any(|e| matches!(e, AssistantEvent::Error(_)));
    Ok(if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_session::assistant::DiffLine;

    #[test]
    fn approval_cards_print_their_diff_and_the_prompt_reads_y_or_n() {
        let mut out = Vec::new();
        print_event(
            &AssistantEvent::ApprovalNeeded {
                id: "c1".into(),
                action: "lumap_command".into(),
                summary: "Set /surface/logo/opacity".into(),
                uses_photo: false,
                diff: vec![DiffLine {
                    path: "surfaces[logo].opacity".into(),
                    before: "1".into(),
                    after: "0.25".into(),
                }],
                ghost: Vec::new(),
            },
            &mut out,
        );
        print_event(&AssistantEvent::Error("boom".into()), &mut out);
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("surfaces[logo].opacity: 1 -> 0.25"));
        assert!(text.contains("error: boom"));
        let mut sink = Vec::new();
        assert!(ask_yes(&mut "Y\n".as_bytes(), &mut sink));
        assert!(!ask_yes(&mut "\n".as_bytes(), &mut sink));
        assert!(!ask_yes(&mut "nope\n".as_bytes(), &mut sink));
    }

    fn options(project: Option<PathBuf>, yes: bool) -> RunOptions {
        RunOptions {
            project,
            model: DEFAULT_MODEL.into(),
            effort: "high".into(),
            max_budget_usd: 1.0,
            allow_photos: false,
            yes,
            read_only: false,
        }
    }

    #[test]
    fn cli_chat_runs_the_loop_over_a_mock_sse_stream_and_saves_approved_changes() {
        use lumap_session::assistant_anthropic::{sse_script, FakeTransport};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("show.lumap.toml");
        demo_project().save(&path).unwrap();
        let step = |id: &str, value: f64| {
            sse_script(
                "Dimming.",
                &[(
                    id,
                    "lumap_command",
                    serde_json::json!({"command": {
                        "cmd": "set_param", "address": "/surface/logo/opacity", "value": value
                    }}),
                )],
                500,
                40,
            )
        };
        // First change approved, second refused at the prompt.
        let mut client = AnthropicClient::new(FakeTransport::new(vec![
            step("t1", 0.3),
            step("t2", 0.1),
            sse_script("Done.", &[], 600, 20),
        ]));
        let mut answers = vec![false, true];
        let mut asked = Vec::new();
        let code = run_chat(
            &options(Some(path.clone()), false),
            PromptMode::Chat,
            "dim the logo",
            &mut client,
            &mut |name, summary, _| {
                asked.push(format!("{name}: {summary}"));
                answers.pop().unwrap_or(false)
            },
        )
        .unwrap();
        assert_eq!(code, ExitCode::SUCCESS);
        assert_eq!(asked.len(), 2);
        assert!(asked[0].contains("/surface/logo/opacity"));
        let saved = Project::load(&path).unwrap();
        assert!((saved.surface("logo").unwrap().opacity - 0.3).abs() < 1e-9);
        let sent = &client.transport.bodies;
        assert_eq!(sent.len(), 3);
        assert!(sent[0].0.contains("\"model\":\"claude-opus-5-6\""));
        assert!(sent[2].0.contains("denied"));

        // --yes approves without asking; without a path nothing is written.
        let mut client = AnthropicClient::new(FakeTransport::new(vec![
            step("t3", 0.5),
            sse_script("Done.", &[], 10, 10),
        ]));
        let code = run_chat(
            &options(None, true),
            PromptMode::FixScan,
            "x",
            &mut client,
            &mut |_, _, _| panic!("--yes never asks"),
        )
        .unwrap();
        assert_eq!(code, ExitCode::SUCCESS);
    }

    #[test]
    fn finishing_saves_only_with_a_project_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("show.lumap.toml");
        let mut editor = Editor::new(demo_project(), Some(path.clone()));
        let before = std::sync::Arc::new(editor.project.clone());
        let edit = AssistantEdit {
            label: "x".into(),
            before: before.clone(),
            after: before,
        };
        let outcome = LoopOutcome::default();
        assert_eq!(
            finish(&mut editor, &[edit], true, &outcome).unwrap(),
            ExitCode::SUCCESS
        );
        assert!(path.exists());
        assert!(load_editor(Some(&path)).is_ok());
        assert!(load_editor(Some(&dir.path().join("missing.toml"))).is_err());
    }
}
