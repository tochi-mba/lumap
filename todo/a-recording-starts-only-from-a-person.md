---
id: a-recording-starts-only-from-a-person
title: A recording starts only from a person: close MCP, rules, hand signs and the Show link
status: open
priority: 1
area: security
files: [crates/lumap-session/src/state/control.rs, crates/lumap-session/src/state/rules.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/panels/steps/watch.rs, crates/lumap-control/src/web/roles.rs]
depends: []
added: 2026-12-22
---
Decision D2 (todo/owner-decisions-2026-12-22.md): a recording through the camera starts only from a
person: a key or button on this computer, or the owner's phone link. Never a hand sign, a guest
link, OSC or an AI. OSC itself is refused (`run_osc` in `state/osc_queue.rs`, with
`starts_a_recording` in `state/control.rs`). These doors are still open, found by reading on
2026-12-22, nothing run. All of them end in `record_control` (`state/control.rs`), which sets
`record_ask`, and `crates/lumap-app/src/editor/record/app.rs` 40 runs that as if by hand.

**A program can use these with no person there: first.**

1. A rule whose action is `/record/start`: `RuleAction::Param`, `state/rules.rs` 732, sent by
   `rule_param` (574). The owner made the rule, but what sets it off can be an OSC `/notify`
   (`state/control.rs`, the `["notify"]` arm) or an OSC GO (`RuleEvent::CueGo`,
   `state/music.rs` 97), a webhook with its secret (`dispatch_inbound_hook`, `state/rules.rs` 326),
   `/api/notify`, or any app's notification on this computer.
2. MCP: `lumap_set_param` with `/record/start` runs as `Actor::Mcp` (`state/control.rs` 561 and
   608; `execute_command` in `state/command_bus.rs` 436). The endpoint is on the phone remote's
   server, so a program on the network that has an MCP key of the Show or Studio kind can use it.
3. The phone remote's Show link: `may_set` lets it set `/record/` (`lumap-control/src/web/roles.rs`
   109, and its test at 472), by `POST /api/param`. D2 says the owner's link. Any program that
   has the link can do it too, and the same is true of the owner's own link.

**These need somebody in the room or a yes at the computer.**

4. Camera learn: its list offers `/record/toggle` for a zone or a hand sign
   (`lumap-app/src/editor/panels/steps/watch.rs` 130) and any address can be typed under Details;
   `live_camera.rs` 294 sends it through `handle_control`. Somebody who walks past starts a film.
   A show file can bring such a tie with it. A rule set off by a zone or a hand sign is item 1.
5. The Co-Pilot (`Actor::Assistant`, `lumap-session/src/assistant.rs` 785): the same `SetParam`,
   after its approval card. The companion is refused already (`set_param_right` in
   `lumap-core/src/companion/rights.rs`, `/record` is Never).

The one accepted exception (lead, 2026-12-22): the lab's `recording` action
(`lumap-app/src/editor/lab/act.rs` 447) stays as it is, because the lab runs only when the person
started lumap with it on this computer. The condition: the recording badge (**REC**) shows as for any
recording; a test holds that, and the lab's guide says it. *Record by itself* is a person's standing
choice and stays.

Done: one check, by who asks (`Actor` in `dispatch`, and the camera's own path, which has none), with
`starts_a_recording` as the only test of the address; a stop works from everywhere, always. The
answer can be read by whoever asked: "I am not allowed to start a recording. Press Record now in
Perform, or R." Camera learn no longer lists the address, and a tie or a rule in an old show says why
it does nothing. A MIDI button, `R`, *Record now* and the owner's phone go on starting one. A test for
each door through its real way in (an MCP call, a rule set off by an OSC `/notify`, the Show link's
request, a camera event), and one that a stop from each still stops. Reviewed by someone who did not
write it. `docs/perform/recording.md`, `docs/interactive/phone-remote.md` and the MCP page say it.

## Docs & ADRs to update

- CHANGELOG.md, and the pages named above.
