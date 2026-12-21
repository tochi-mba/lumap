//! The Co-Pilot answering the companion: which steps skip the approval card, and what the
//! companion says about the run.

use super::*;
use crate::assistant::{AssistantEvent, FakeSidecar, ToolJob};
use crate::assistant_bus::COMMAND_TOOL;
use crate::assistant_loop::ToolResult;
use lumap_core::project::demo_project;
use std::sync::mpsc::channel;

fn call(command: &serde_json::Value) -> ToolCall {
    ToolCall {
        id: "c1".into(),
        name: COMMAND_TOOL.into(),
        input: serde_json::json!({ "command": command }),
    }
}

fn globe_on_surface_2() -> ToolCall {
    call(&serde_json::json!({
        "cmd": "ambient_add_piece",
        "what": { "illusion": "globe" },
        "place": "surface 2"
    }))
}

fn dim_the_logo() -> ToolCall {
    call(&serde_json::json!({
        "cmd": "set_param", "address": "/surface/logo/opacity", "value": 0.2
    }))
}

fn companion_room() -> Editor {
    let mut e = Editor::new(demo_project(), None);
    e.project.companion.enabled = true;
    e
}

/// Runs `call` the way a run's step runs: through `service_tools`, as the companion for
/// whoever asked.
fn run_step(
    state: &mut AssistantState,
    editor: &mut Editor,
    call: ToolCall,
    now: f64,
) -> ToolResult {
    let (reply, rx) = channel();
    state.waiting.push_back(ToolJob::Execute { call, reply });
    let _ = state.service_tools(editor, &AssistantSettings::default(), now, None);
    rx.recv().unwrap()
}

/// Whether the UI thread's preview of `call` asks for the person's OK.
fn asks(state: &mut AssistantState, editor: &mut Editor, call: ToolCall) -> bool {
    let (reply, rx) = channel();
    state.waiting.push_back(ToolJob::Preview { call, reply });
    let done = state.service_tools(editor, &AssistantSettings::default(), 0.0, None);
    assert!(done.is_empty(), "a preview runs nothing");
    let preview = rx.recv().unwrap();
    assert!(preview.refused.is_none(), "{:?}", preview.refused);
    preview.needs_approval
}

#[test]
fn an_ambient_change_for_the_companion_skips_the_card_only_when_allowed() {
    let mut e = companion_room();
    let mut s = AssistantState::default();
    // An ordinary run always asks.
    assert!(asks(&mut s, &mut e, globe_on_surface_2()));
    s.companion.active = true;
    assert!(!asks(&mut s, &mut e, globe_on_surface_2()));
    // Anything but an ambient change still asks.
    assert!(asks(&mut s, &mut e, dim_the_logo()));
    // Not when the person has not let the companion change the scene.
    e.project.companion.allow_ambient_edits = false;
    assert!(asks(&mut s, &mut e, globe_on_surface_2()));
    e.project.companion.allow_ambient_edits = true;
    // Not with the companion off.
    e.project.companion.enabled = false;
    assert!(!s.companion.may_skip_approval(&e, &globe_on_surface_2()));
    e.project.companion.enabled = true;
    assert!(s.companion.may_skip_approval(&e, &globe_on_surface_2()));
    // Not while a show has the room.
    e.store_cue("Opening", 0.0);
    e.store_cue("Closing", 0.0);
    e.enter_show_mode();
    e.cue_go(0, 1.0);
    e.tick_ambient(1.1);
    assert!(e.ambient_change_blocked().is_some());
    assert!(!s.companion.may_skip_approval(&e, &globe_on_surface_2()));
    // Something that is not a command is never skipped.
    let query = ToolCall {
        id: "q".into(),
        name: crate::assistant_bus::QUERY_TOOL.into(),
        input: serde_json::json!({ "query": { "query": "ambient" } }),
    };
    assert!(!s.companion.may_skip_approval(&e, &query));
}

#[test]
fn the_companion_says_how_the_run_ended() {
    let e = companion_room();
    let settings = AssistantSettings::default();
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![
            AssistantEvent::Step {
                title: "Turn 1".into(),
                detail: "Putting it up".into(),
            },
            AssistantEvent::Done {
                summary: "I put the globe on wall-right.".into(),
            },
        ],
        Vec::new(),
        Vec::new(),
    )));
    assert_eq!(s.take_companion_reply(), None, "no companion run yet");
    assert!(s.start_companion_run(&e, &settings, "put a globe on surface 2"));
    assert_eq!(
        s.take_companion_reply().as_deref(),
        Some("I put the globe on wall-right.")
    );
    assert_eq!(s.take_companion_reply(), None, "said once");
    assert!(!s.companion.active);
    // The prompt carried the message and the ambient commands.
    assert!(s.steps.iter().any(|(t, _)| t == "Turn 1"));
}

#[test]
fn a_step_that_needs_the_person_is_said_once_then_the_end() {
    let e = companion_room();
    let settings = AssistantSettings::default();
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![AssistantEvent::ApprovalNeeded {
            id: "a1".into(),
            action: COMMAND_TOOL.into(),
            summary: "Set a parameter (logo opacity to 0.2)".into(),
            uses_photo: false,
            diff: Vec::new(),
            ghost: Vec::new(),
        }],
        Vec::new(),
        vec![AssistantEvent::Error("The person denied it.".into())],
    )));
    assert!(s.start_companion_run(&e, &settings, "dim the logo"));
    // Another message waits while this run is going.
    assert!(!s.start_companion_run(&e, &settings, "and the wall"));
    let first = s.take_companion_reply().unwrap();
    assert!(first.starts_with("I need your OK"), "{first}");
    assert!(first.contains("logo opacity"), "{first}");
    assert_eq!(s.take_companion_reply(), None);
    s.decide_approval(false, false);
    assert_eq!(
        s.take_companion_reply().as_deref(),
        Some("I could not do that: The person denied it.")
    );
    // A user's own run is not the companion's.
    s.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![AssistantEvent::Done {
            summary: "ok".into(),
        }],
        Vec::new(),
        Vec::new(),
    )));
    s.start_run(&e, &settings, "hello".into());
    assert_eq!(s.take_companion_reply(), None);
    // Nor does a turned-off Co-Pilot answer.
    let off = AssistantSettings {
        enabled: false,
        ..AssistantSettings::default()
    };
    assert!(!s.start_companion_run(&e, &off, "hi"));
}

#[test]
fn bubbles_preserve_full_text_stream_sentences_and_prompts_carry_the_message() {
    assert_eq!(bubble_text("  Done.\n  "), "Done.");
    let long = "word ".repeat(110);
    let kept = bubble_text(&long);
    assert_eq!(kept.split_whitespace().count(), 110);
    assert!(kept.len() > 500, "long reply must not be truncated");
    let one = "x".repeat(400);
    assert_eq!(bubble_text(&one).chars().count(), 400);

    let mut s = AssistantState::default();
    let e = companion_room();
    let settings = AssistantSettings::default();
    s.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![AssistantEvent::Delta {
            text: "First sentence. Second ".into(),
        }],
        Vec::new(),
        Vec::new(),
    )));
    assert!(s.start_companion_run(&e, &settings, "check room"));
    let (live, sentences) = s.take_companion_stream().unwrap();
    assert!(live.contains("First sentence."));
    assert_eq!(sentences, vec!["First sentence.".to_string()]);

    let p = companion_prompt("remove the clock");
    assert!(p.contains("\"remove the clock\""));
    assert!(p.contains("ambient_add_piece") && p.contains("ambient_set_piece"));
}

#[test]
fn approval_reset_allows_second_question_and_cancel_leaves_no_error_bubble() {
    let e = companion_room();
    let settings = AssistantSettings::default();
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![AssistantEvent::ApprovalNeeded {
            id: "a1".into(),
            action: COMMAND_TOOL.into(),
            summary: "Step 1".into(),
            uses_photo: false,
            diff: Vec::new(),
            ghost: Vec::new(),
        }],
        vec![AssistantEvent::ApprovalNeeded {
            id: "a2".into(),
            action: COMMAND_TOOL.into(),
            summary: "Step 2".into(),
            uses_photo: false,
            diff: Vec::new(),
            ghost: Vec::new(),
        }],
        Vec::new(),
    )));
    assert!(s.start_companion_run(&e, &settings, "do two steps"));
    assert!(s.take_companion_reply_full().unwrap().is_approval);
    s.decide_approval(true, false);
    assert!(!s.companion.told_waiting);
    let second = s.take_companion_reply_full().unwrap();
    assert!(second.is_approval && second.text.contains("Step 2"));

    s.cancel_companion_run();
    assert!(!s.running);
    assert_eq!(s.take_companion_reply(), None);
}

#[test]
fn companion_own_commands_skip_approval_via_rights_table_and_persist_tonight_across_runs() {
    let mut e = companion_room();
    e.set_surface_nicknames("logo", &["the shelf".into()])
        .unwrap();
    e.bus.clock_override_local_secs = Some(1_797_628_440);
    let settings = AssistantSettings::default();
    let mut s = AssistantState::default();
    s.companion.active = true;

    // Companion's own commands (move, mood, look, quiet, card) skip the approval card.
    for cmd_json in [
        serde_json::json!({"cmd": "companion_move", "surface": "the shelf"}),
        serde_json::json!({"cmd": "companion_mood", "mood": "happy"}),
        serde_json::json!({"cmd": "companion_look_at"}),
        serde_json::json!({"cmd": "companion_quiet", "minutes": 30}),
        serde_json::json!({"cmd": "companion_card", "title": "Hi", "body": "Ready"}),
    ] {
        assert!(!asks(&mut s, &mut e, call(&cmd_json)), "{cmd_json}");
    }

    // Never/Ask commands never skip approval.
    assert!(!s
        .companion
        .may_skip_approval(&e, &call(&serde_json::json!({"cmd": "scan_all"}))));
    assert!(!s.companion.may_skip_approval(
        &e,
        &call(&serde_json::json!({
            "cmd": "set_param",
            "address": "/companion/rights",
            "value": "all"
        }))
    ));
    assert!(asks(&mut s, &mut e, dim_the_logo()));

    // Multi-run persistence: Run 1 puts a globe on surface 2; Run 2 puts a clock on the left
    // wall; owner edits surface opacity in between. `start_companion_run` clears `s.ledger`,
    // yet *Undo what it did tonight* reverses BOTH runs and preserves the owner's edit, because
    // each step is kept for tonight by the bus as it runs.
    s.companion.asker = CompanionAsker::Phone;
    let res1 = run_step(&mut s, &mut e, globe_on_surface_2(), 1.0);
    assert!(!res1.is_error, "{}", res1.content);
    assert!(e.project.ambient.piece("globe").is_some());

    e.edit_named("Owner surface opacity", |p| p.surfaces[0].opacity = 0.25);

    // Simulate a second companion run clearing s.ledger.
    s.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![AssistantEvent::Done {
            summary: "Dimmed.".into(),
        }],
        Vec::new(),
        Vec::new(),
    )));
    assert!(s.start_companion_run(&e, &settings, "dimmer"));
    assert!(s.ledger.is_empty(), "start_run clears single-run ledger");

    // A step the small-talk run may take (`COMPANION_ALLOWED_COMMANDS`). This step was once
    // `set_param /ambient/level`, which that list rightly refuses ("needs the full Co-Pilot"):
    // the companion's own run changes the ambient scene through its pieces.
    let clock_on_the_left_wall = call(&serde_json::json!({
        "cmd": "ambient_add_piece",
        "what": { "widget": "clock" },
        "place": "wall-left"
    }));
    s.companion.asker = CompanionAsker::Voice;
    let res2 = run_step(&mut s, &mut e, clock_on_the_left_wall, 2.0);
    assert!(!res2.is_error, "{}", res2.content);
    assert!(e.project.ambient.piece("clock").is_some());

    let entries = e.tonight_entries_newest_first();
    assert_eq!(entries.len(), 2);

    let report = e.undo_what_companion_did_tonight();
    assert_eq!(report.reverted, 2, "{report:?}");
    assert!(e.project.ambient.piece("globe").is_none());
    assert!(e.project.ambient.piece("clock").is_none());
    assert!((e.project.surfaces[0].opacity - 0.25).abs() < 1e-6);
}

#[derive(Default)]
struct RecordingTransport {
    streams: std::collections::VecDeque<Result<String, String>>,
    bodies: std::sync::Arc<std::sync::Mutex<Vec<serde_json::Value>>>,
}

impl crate::assistant_anthropic::SseTransport for RecordingTransport {
    fn post_stream(
        &mut self,
        body: &str,
        _beta: Option<&str>,
        on_line: &mut dyn FnMut(&str),
    ) -> Result<(), String> {
        let v: serde_json::Value = serde_json::from_str(body).unwrap();
        self.bodies.lock().unwrap().push(v);
        match self
            .streams
            .pop_front()
            .unwrap_or_else(|| Err("no more scripted streams".into()))
        {
            Ok(stream) => {
                for line in stream.lines() {
                    on_line(line);
                }
                Ok(())
            }
            Err(e) => Err(e),
        }
    }
}

fn recording_factory(
    batches: Vec<Vec<Result<String, String>>>,
) -> (
    crate::assistant_native::ClientFactory,
    std::sync::Arc<std::sync::Mutex<Vec<serde_json::Value>>>,
) {
    let bodies = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let bodies_ref = std::sync::Arc::clone(&bodies);
    let mut queue: std::collections::VecDeque<Vec<Result<String, String>>> = batches.into();
    let factory: crate::assistant_native::ClientFactory = Box::new(move |events| {
        let transport = RecordingTransport {
            streams: queue.pop_front().unwrap_or_default().into(),
            bodies: std::sync::Arc::clone(&bodies_ref),
        };
        let mut client = crate::assistant_anthropic::AnthropicClient::new(transport);
        client.on_delta(move |t| {
            let _ = events.send(AssistantEvent::Delta {
                text: t.to_string(),
            });
        });
        Ok(Box::new(client) as Box<dyn crate::assistant_loop::ModelClient + Send>)
    });
    (factory, bodies)
}

fn pump_companion(
    s: &mut AssistantState,
    e: &mut Editor,
    settings: &AssistantSettings,
    mut until: impl FnMut(&AssistantState) -> bool,
) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let _ = s.service_tools(e, settings, 0.0, None);
        s.tick();
        if until(s) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "timed out waiting for companion run"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
#[allow(clippy::too_many_lines)]
fn lightweight_companion_run_has_no_paths_no_checklist_and_carries_short_term_memory() {
    use crate::assistant::NativeSidecar;
    use crate::assistant_anthropic::{sse_script, COMPANION_MAX_TOKENS, COMPANION_MODEL};
    use crate::assistant_bus::{HAND_OVER_TOOL, QUERY_TOOL};
    use std::time::{Duration, Instant};

    let mut e = companion_room();
    e.project.companion.avatar_path = r"C:\Users\AliceOwner\Pictures\secret_face.png".into();
    e.path = Some(std::path::PathBuf::from(
        r"C:\Users\AliceOwner\Shows\friday.lumap.toml",
    ));
    let settings = AssistantSettings::default();
    let (factory, bodies) = recording_factory(vec![
        // Run 1: queries zones & ambient, then asks which shelf.
        vec![
            Ok(sse_script(
                "",
                &[(
                    "q1",
                    QUERY_TOOL,
                    serde_json::json!({"query": {"query": "companion_zones"}}),
                )],
                800,
                40,
            )),
            Ok(sse_script("The left shelf or the right one?", &[], 900, 30)),
        ],
        // Run 2: follow-up "the left one" carries Run 1's exchange.
        vec![Ok(sse_script("Put it on the left shelf.", &[], 950, 25))],
        // Run 3: stale memory (>= 10 min) sends clean single message.
        vec![Ok(sse_script("Fresh start.", &[], 500, 20))],
        // Run 4: 5 tool calls -> stops at 4 turns max.
        vec![
            Ok(sse_script(
                "",
                &[(
                    "t1",
                    QUERY_TOOL,
                    serde_json::json!({"query": {"query": "ambient"}}),
                )],
                100,
                10,
            )),
            Ok(sse_script(
                "",
                &[(
                    "t2",
                    QUERY_TOOL,
                    serde_json::json!({"query": {"query": "ambient"}}),
                )],
                100,
                10,
            )),
            Ok(sse_script(
                "",
                &[(
                    "t3",
                    QUERY_TOOL,
                    serde_json::json!({"query": {"query": "ambient"}}),
                )],
                100,
                10,
            )),
            Ok(sse_script(
                "",
                &[(
                    "t4",
                    QUERY_TOOL,
                    serde_json::json!({"query": {"query": "ambient"}}),
                )],
                100,
                10,
            )),
        ],
    ]);

    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(NativeSidecar::new(factory)));

    assert!(s.start_companion_run(&e, &settings, "put a globe somewhere"));
    pump_companion(&mut s, &mut e, &settings, |a| !a.running);
    assert_eq!(
        s.take_companion_reply().as_deref(),
        Some("The left shelf or the right one?")
    );

    assert!(s.start_companion_run(&e, &settings, "the left one"));
    pump_companion(&mut s, &mut e, &settings, |a| !a.running);
    assert_eq!(
        s.take_companion_reply().as_deref(),
        Some("Put it on the left shelf.")
    );

    // Expire history (> 10 minutes old) and run again.
    let stale = Instant::now()
        .checked_sub(Duration::from_secs(601))
        .unwrap();
    for ex in &mut s.companion_history {
        ex.at = stale;
    }
    assert!(s.start_companion_run(&e, &settings, "hello again"));
    pump_companion(&mut s, &mut e, &settings, |a| !a.running);
    let _ = s.take_companion_reply();

    // 4-turn limit stops a looping run cleanly.
    assert!(s.start_companion_run(&e, &settings, "loop"));
    pump_companion(&mut s, &mut e, &settings, |a| !a.running);
    assert!(s.take_companion_reply().unwrap().contains("turn limit"));

    let recorded = bodies.lock().unwrap();
    let first = &recorded[0];
    assert_eq!(first["model"], COMPANION_MODEL);
    assert_eq!(first["max_tokens"], COMPANION_MAX_TOKENS);
    assert_eq!(first["output_config"]["effort"], "low");
    let sys = first["system"][0]["text"].as_str().unwrap();
    assert!(sys.len() < 1500, "system prompt len = {}", sys.len());
    assert!(!sys.contains("Never reuse last session"));
    assert!(!sys.contains("lq.py"));
    let tool_names: Vec<&str> = first["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(tool_names, [COMMAND_TOOL, QUERY_TOOL, HAND_OVER_TOOL]);
    let cmd_desc = first["tools"][0]["description"].as_str().unwrap();
    assert!(cmd_desc.contains("ambient_add_piece") && cmd_desc.contains("companion_move"));
    assert!(!cmd_desc.contains("scan_all") && !cmd_desc.contains("add_surface"));

    // Zero filesystem paths in any request body or tool output.
    for req in recorded.iter() {
        let raw = req.to_string();
        for forbidden in [
            "AliceOwner",
            "secret_face.png",
            "friday.lumap.toml",
            "notes.md",
        ] {
            assert!(!raw.contains(forbidden), "leaked {forbidden} in {raw}");
        }
    }

    // Run 2 carried Run 1's user + assistant exchange before "the left one".
    let run2_msgs = recorded[2]["messages"].as_array().unwrap();
    assert_eq!(run2_msgs.len(), 3, "{run2_msgs:?}");
    assert_eq!(run2_msgs[0]["content"][0]["text"], "put a globe somewhere");
    assert_eq!(
        run2_msgs[1]["content"][0]["text"],
        "The left shelf or the right one?"
    );
    assert_eq!(run2_msgs[2]["content"][0]["text"], "the left one");

    // Run 3 (after 10-min expiry) started clean with only the new prompt.
    let run3_msgs = recorded[3]["messages"].as_array().unwrap();
    assert_eq!(run3_msgs.len(), 1);
    assert_eq!(run3_msgs[0]["content"][0]["text"], "hello again");
}

#[test]
fn missing_key_is_noop_and_day_limit_stops_with_plain_sentence() {
    use crate::assistant::NativeSidecar;

    let e = companion_room();
    let settings = AssistantSettings {
        companion_day_limit_usd: 0.25,
        ..AssistantSettings::default()
    };

    // Real default sidecar + no API key (or override false) => no-op.
    let mut no_key_e = companion_room();
    no_key_e.companion.tell.claude_key_override = Some(false);
    {
        let mut s = AssistantState::default();
        assert!(!s.start_companion_run(&no_key_e, &settings, "hi"));
        assert!(!s.running);
        assert_eq!(s.take_companion_reply(), None);
    }

    // Day limit already hit => zero transport calls and plain sentence returned.
    let (factory, bodies) = recording_factory(vec![]);
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(NativeSidecar::new(factory)));
    s.today_cost_usd = 0.25;
    assert!(s.start_companion_run(&e, &settings, "tell me a joke"));
    assert!(!s.running);
    let reply = s.take_companion_reply().unwrap();
    assert!(
        reply.contains("limit") && reply.contains("$0.25"),
        "{reply}"
    );
    assert!(bodies.lock().unwrap().is_empty());

    // Multi-run daily spend accumulation: a cheaper Run 2 still adds to today_cost_usd after Run 1.
    let (factory2, _) = recording_factory(vec![
        vec![Ok(crate::assistant_anthropic::sse_script(
            "First.",
            &[],
            10_000,
            1_000,
        ))],
        vec![Ok(crate::assistant_anthropic::sse_script(
            "Second.",
            &[],
            1_000,
            100,
        ))],
    ]);
    let mut s2 = AssistantState::default();
    s2.set_sidecar(Box::new(NativeSidecar::new(factory2)));
    let mut ed2 = companion_room();
    assert!(s2.start_companion_run(&ed2, &settings, "one"));
    pump_companion(&mut s2, &mut ed2, &settings, |a| !a.running);
    let after_one = s2.today_cost_usd;
    assert!(after_one > 0.0);
    let _ = s2.take_companion_reply();
    assert!(s2.start_companion_run(&ed2, &settings, "two"));
    pump_companion(&mut s2, &mut ed2, &settings, |a| !a.running);
    assert!(
        s2.today_cost_usd > after_one,
        "Run 2 ({}) must add on top of Run 1 ({after_one})",
        s2.today_cost_usd
    );
}

#[test]
fn hand_over_asks_and_launches_copilot_offline_sets_plain_error_and_ask_queues() {
    use crate::assistant::NativeSidecar;
    use crate::assistant_anthropic::sse_script;
    use crate::assistant_bus::HAND_OVER_TOOL;

    let mut e = companion_room();
    let settings = AssistantSettings::default();
    let (factory, _) = recording_factory(vec![
        // Run 1: companion calls hand_over(reason).
        vec![Ok(sse_script(
            "The full Co-Pilot can line up that surface.",
            &[(
                "h1",
                HAND_OVER_TOOL,
                serde_json::json!({"reason": "Align wall-left surface"}),
            )],
            200,
            25,
        ))],
        // Run 2: offline failure.
        vec![Err(
            "could not reach the Claude API: connection timed out".into()
        )],
    ]);

    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(NativeSidecar::new(factory)));
    assert!(s.start_companion_run(&e, &settings, "align wall-left"));
    pump_companion(&mut s, &mut e, &settings, |a| a.pending_approval.is_some());
    let ask = s.take_companion_reply_full().unwrap();
    assert!(ask.is_approval && ask.text.contains("Hand over"));
    s.decide_approval(true, false);
    pump_companion(&mut s, &mut e, &settings, |a| !a.running);
    let done = s.take_companion_reply_full().unwrap();
    assert!(!done.is_approval);
    assert!(done
        .hand_over_prompt
        .as_deref()
        .is_some_and(|p| p.contains("align wall-left") && p.contains("Align wall-left surface")));

    // Offline failure marks last_try_ok = false and emits the exact plain-English reply.
    assert!(s.start_companion_run(&e, &settings, "hello"));
    pump_companion(&mut s, &mut e, &settings, |a| !a.running);
    assert!(!s.last_try_ok);
    assert_eq!(
        s.take_companion_reply().as_deref(),
        Some(OFFLINE_COMPANION_REPLY)
    );

    // Phone Ask / start_run during an active run queues instead of dropping the first run.
    let mut q = AssistantState::default();
    q.set_sidecar(Box::new(FakeSidecar::scripted(
        vec![AssistantEvent::ApprovalNeeded {
            id: "a1".into(),
            action: COMMAND_TOOL.into(),
            summary: "Step 1".into(),
            uses_photo: false,
            diff: Vec::new(),
            ghost: Vec::new(),
        }],
        vec![AssistantEvent::Done {
            summary: "First finished.".into(),
        }],
        Vec::new(),
    )));
    q.start_run(&e, &settings, "First".into());
    assert!(q.pending_approval.is_some());
    q.start_run(&e, &settings, "Second".into());
    assert_eq!(q.queued_prompts.len(), 1);
    assert!(q.pending_approval.is_some(), "first run was not aborted");
    q.decide_approval(true, false);
    assert_eq!(q.last_summary.as_deref(), Some("First finished."));
    assert!(q.drain_queued_run(&e, &settings));
    assert!(q.queued_prompts.is_empty());
}

#[test]
fn an_answer_paid_for_past_the_day_limit_is_said_and_the_next_message_is_refused() {
    use crate::assistant::NativeSidecar;
    use crate::assistant_anthropic::sse_script;

    let mut e = companion_room();
    let settings = AssistantSettings {
        companion_day_limit_usd: 0.25,
        ..AssistantSettings::default()
    };
    // Just under the limit: the request's worst case, as lumap counts it, fits what is left,
    // but the answer is billed for far more input than that (an estimate can be short), so it
    // costs more than what is left.
    let (factory, bodies) = recording_factory(vec![vec![Ok(sse_script(
        "The room is calm tonight.",
        &[],
        100_000,
        1_000,
    ))]]);
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(NativeSidecar::new(factory)));
    s.set_day_clock(std::sync::Arc::new(|| Some(20_000)));
    s.today_day = 20_000;
    s.today_cost_usd = 0.248;
    assert!(s.start_companion_run(&e, &settings, "how is the room?"));
    pump_companion(&mut s, &mut e, &settings, |a| !a.running);
    let reply = s.take_companion_reply().unwrap();
    assert_eq!(
        reply, "The room is calm tonight.",
        "never replaced by the limit"
    );
    assert!(s.today_cost_usd > 0.25, "the answer is counted");
    assert_eq!(bodies.lock().unwrap().len(), 1);

    // The next message is the one refused, before anything is sent.
    assert!(s.start_companion_run(&e, &settings, "and now?"));
    let refused = s.take_companion_reply().unwrap();
    assert!(
        refused.contains("limit") && refused.contains("$0.25"),
        "{refused}"
    );
    assert_eq!(bodies.lock().unwrap().len(), 1, "no second request");
}

#[test]
fn the_spending_day_starts_again_at_local_midnight_by_the_day_clock() {
    use std::sync::atomic::{AtomicU64, Ordering};
    let day = std::sync::Arc::new(AtomicU64::new(20_000));
    let clock_day = std::sync::Arc::clone(&day);
    let mut s = AssistantState::default();
    s.set_day_clock(std::sync::Arc::new(move || {
        Some(clock_day.load(Ordering::Relaxed))
    }));
    let saved = AssistantSettings {
        today_day: 20_000,
        today_cost_usd: 0.2,
        ..AssistantSettings::default()
    };
    s.init_daily_spend_from(&saved, 20_000);
    s.tick();
    assert!(
        (s.today_cost_usd - 0.2).abs() < 1e-12,
        "same local day: kept"
    );
    day.store(20_001, Ordering::Relaxed);
    s.tick();
    assert_eq!(s.today_day, 20_001);
    assert!(
        s.today_cost_usd.abs() < 1e-12,
        "a new local day starts at zero"
    );

    // While the zone is not known the day stays as it is.
    let mut unknown = AssistantState::default();
    unknown.set_day_clock(std::sync::Arc::new(|| None));
    unknown.init_daily_spend_from(&saved, 20_000);
    unknown.tick();
    assert_eq!(unknown.today_day, 20_000);
    assert!((unknown.today_cost_usd - 0.2).abs() < 1e-12);
}

/// A sidecar that only records what it was asked, for the hand-over budget.
struct SpySidecar(std::sync::Arc<std::sync::Mutex<Vec<crate::assistant::SidecarRequest>>>);

impl crate::assistant::AssistantSidecar for SpySidecar {
    fn send(&mut self, req: crate::assistant::SidecarRequest) -> Result<(), String> {
        self.0.lock().unwrap().push(req);
        Ok(())
    }
    fn poll(&mut self) -> Vec<AssistantEvent> {
        Vec::new()
    }
    fn is_running(&self) -> bool {
        true
    }
}

#[test]
fn a_hand_over_run_spends_under_the_same_day_limit() {
    let e = companion_room();
    let settings = AssistantSettings {
        enabled: true,
        companion_day_limit_usd: 0.25,
        max_budget_usd: 2.0,
        ..AssistantSettings::default()
    };
    let sent = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(SpySidecar(std::sync::Arc::clone(&sent))));
    s.set_day_clock(std::sync::Arc::new(|| Some(20_000)));
    s.today_day = 20_000;

    // Limit reached: refused with the plain sentence, nothing sent.
    s.today_cost_usd = 0.25;
    let why = s
        .start_hand_over_run(
            &e,
            &settings,
            "line up the logo\n(Handed over from companion: show work)",
        )
        .unwrap_err();
    assert!(why.contains("$0.25"), "{why}");
    assert!(sent.lock().unwrap().is_empty());
    assert!(!s.running);

    // Some left: the run may spend only what is left of the day, not the run budget.
    s.today_cost_usd = 0.20;
    s.start_hand_over_run(&e, &settings, "line up the logo")
        .unwrap();
    let sent = sent.lock().unwrap();
    let Some(crate::assistant::SidecarRequest::Start { max_budget_usd, .. }) = sent.first() else {
        panic!("no run started: {sent:?}");
    };
    assert!((max_budget_usd - 0.05).abs() < 1e-9, "{max_budget_usd}");
}

#[test]
fn a_hand_over_asks_for_no_more_output_than_what_is_left_can_pay_for() {
    use crate::assistant::NativeSidecar;
    use crate::assistant_anthropic::{sse_script, DEFAULT_MODEL};

    let mut e = companion_room();
    let settings = AssistantSettings {
        enabled: true,
        companion_day_limit_usd: 0.25,
        max_budget_usd: 2.0,
        ..AssistantSettings::default()
    };
    assert_eq!(settings.model, DEFAULT_MODEL);
    let (factory, bodies) = recording_factory(vec![vec![Ok(sse_script(
        "Lined up.",
        &[],
        1_000,
        100,
    ))]]);
    let mut s = AssistantState::default();
    s.set_sidecar(Box::new(NativeSidecar::new(factory)));
    s.set_day_clock(std::sync::Arc::new(|| Some(20_000)));
    s.today_day = 20_000;

    // A tenth of a cent left: the full model cannot write even a short answer for that, so
    // nothing is sent and the day-limit sentence is said.
    s.today_cost_usd = 0.249;
    let why = s
        .start_hand_over_run(&e, &settings, "line up the logo")
        .unwrap_err();
    assert!(why.contains("$0.25"), "{why}");
    assert!(bodies.lock().unwrap().is_empty());

    // The whole day left: sent, with max_tokens lowered from 64 000 so that the output alone
    // (Opus 5.5 at $20 a million) stays under the 25 cents left: 12 500 tokens at most, less
    // what the input could cost.
    s.today_cost_usd = 0.0;
    s.start_hand_over_run(&e, &settings, "line up the logo")
        .unwrap();
    pump_companion(&mut s, &mut e, &settings, |a| !a.running);
    let recorded = bodies.lock().unwrap();
    let max_tokens = recorded[0]["max_tokens"].as_u64().unwrap();
    assert!(max_tokens <= 12_500, "{max_tokens}");
    assert!(
        max_tokens >= u64::from(crate::assistant_request_size::SMALLEST_ANSWER_TOKENS),
        "{max_tokens}"
    );
}
