---
id: a-recording-starts-only-from-a-person
title: One gate decides who may start or stop a recording: a person here or the owner's phone, nobody else
status: open
priority: 2
area: record
files: [crates/lumap-session/src/state/control.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-session/src/state/camera_zones.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/lab/act.rs, crates/lumap-app/src/editor/panels/steps/watch.rs, crates/lumap-control/src/web/roles.rs, crates/lumap-core/src/midimap.rs, crates/lumap-app/src/editor/record/app.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second readers of crew 3's changes; checked by reading the code then, nothing was run. Decision D2 (`owner-decisions-2026-12-22`): a recording starts only from a person, by a key or button on this computer or the owner's phone link; never a hand sign, a guest link, OSC from the network or an AI.

**What is true today.** Nothing asks who. `record_control` (`crates/lumap-session/src/state/control.rs` 259) turns every `/record/start`, `/stop`, `/toggle` and `/active` into a recording request, and everybody reaches it:
- OSC, MIDI, phones, automations, MCP and the assistant through `dispatch`, which knows the actor but sends them all to `handle_control` (`state/command_bus.rs` 434 to 446);
- the camera, straight to `handle_control` (`editor/live_camera.rs` 294): *Do something when somebody moves here* offers `/record/toggle` (`panels/steps/watch.rs` 130), so somebody walking past can start a film of the room;
- the lab, which sets the request itself (`editor/lab/act.rs` 449);
- the phone's Show link, which may set all of `/record/` (`web/roles.rs` 109), not only the owner's full link.
Two have a to-do already: OSC from the network (`osc-on-the-network-asks-who`) and hand signs (`hands-off-switch-while-live`). The rest have none, and each would add its own `if`.

Also: a MIDI pad set to *Record on or off* (`midimap.rs` 239) starts AND stops at one press in a live show, while the R key needs a second press within 2 s to stop there (`record/app.rs`, `record_key`), so one stray press on a pad ends the film.

**Done looks like.** One function in the session crate is asked by every way in, with who is asking, and answers yes or a plain sentence why not.
- Yes: the keys and buttons of the app, a MIDI or game controller plugged into this computer (a button a person presses), and the owner's full phone link.
- No: network OSC, camera movement, hand signs, automations, the assistant, MCP and the lab, and the phone's Room, Guest, Game and Show links. A program may ask, and the person at the laptop says yes (D12). OSC from this same computer stays allowed, as `keep-the-last-minute` has it.
- Stopping goes through the same gate. A controller's stop in a live show needs the same second press as R.
- The camera's list no longer offers recording. A show that has such a tie or an automation still opens; the tie is left in the file, does nothing, and says so once: "Movement no longer starts a recording. Use R or the Recording card."
- A show set to be recorded by itself (*Every live show*, or a tick in the setlist) is the person's own choice made earlier and is not changed.
The two to-dos above keep their own screens; whoever lands second uses this gate.

**How it is proved.** One test per way in, each through its real route: a UDP packet, a MIDI event, a made-up camera report through Camera learn, an automation, a lab request, and an HTTP request with each phone link's token; each finds a recording asked for, or not, and the sentence. A test over the list of actors fails when a new one is added and nobody decided. A UI test presses a mapped pad once in a live show that is being filmed: the film goes on.

**UI/UX.** A refusal is one line on the laptop, never on the wall, and the asker gets the same words where it can hear them. A recording started by a controller or the phone says so at once in the editor window, as R does (`keys-that-act-in-a-live-show`). A phone that may not record does not show the button.

**Dangerous kind: yes** (what the phone, OSC and an AI may do). Build it, run it, and have it read by somebody who did not write it before it lands.

## Docs & ADRs to update

- `docs/perform/recording.md` (line 9 lists the ways to start), the `/record/` rows of `docs/reference/osc.md` (made from `osc_addresses.rs`), `docs/interactive/phone-remote.md`, `docs/rig/controllers.md`, and `docs/developers/mcp.md` for programs that ask.
- `CHANGELOG.md` and the 0.16.1 notes in `docs/reference/whats-new/0-16.md`: say plainly that movement and automations no longer start a recording.
- ADR: a short one in `docs/adr/` if the gate becomes the pattern for other acts only a person may do.
