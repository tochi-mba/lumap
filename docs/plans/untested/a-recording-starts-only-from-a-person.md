# a-recording-starts-only-from-a-person: a rule, an MCP key and a link's bare token can no longer start a recording

Written by reading. No Rust here has been compiled and no Rust test run; only the phone page's tests
ran (`node --test tests/remote/*.test.mjs`: 227 pass). This is the dangerous kind (roles, MCP, OSC,
the camera): a second agent who did not write it must read it before it lands.

One test of the address, `lumap_core::recording`, moved out of `control.rs` so that the phone remote's
server and the rules panel can ask it too. The refusal for rules and MCP is at the one place every
command passes, `Editor::dispatch`, by who asks. The phone link's is in the server, where it is known
whether a remembered phone asked (`phone_id`, the notion the companion's *yes* already uses).

## Files changed

- `crates/lumap-core/src/recording.rs` (new), `lib.rs`: `Ask`, what an address asks of the recorder,
  the two sentences, `rule_asks_for_one`.
- `crates/lumap-sources/src/recorder/mod.rs`: `Ask` is re-exported from there.
- `crates/lumap-session/src/state/control.rs`: `recording_refused`, `refused_before_it_runs`;
  `command_bus.rs`: one line calls it (previews too); `osc_queue.rs`: the moved functions, same words.
- `crates/lumap-control/src/web/roles.rs`: `records_without_a_person`; `routes.rs`: the 403.
- `crates/lumap-control/assets/remote.js`: a refused recording shows lumap's reason (a file another
  writer holds; five lines in `post`).
- `crates/lumap-app/src/editor/panels/steps/rules_ui.rs`: the sentence on the rule's card.
- Tests: `state/recording_doors_tests.rs` (new), `ui_tests/ambient_rule_menu_tests.rs`,
  `tests/remote/record-from-a-link.test.mjs` (new).
- `docs/perform/recording.md`, `docs/perform/control.md`, `docs/ambient/automations.md`,
  `docs/interactive/phone-remote.md`, `docs/developers/mcp.md`, `CHANGELOG.md`, three to-dos.

To make again, not done: `cargo xtask docs` (`site/docs`). Until then the stale-page check fails.

Attack cases read, and what was chosen:

- A rule set off by anything (OSC, webhook, notification, cue, clock, zone, hand sign, *Try it*): all run
  as `Actor::Rule`, all refused. The rest of the rule runs. The rule is not rewritten.
- `/record/toggle` while one is running: refused too, so the answer never depends on the moment.
- MCP preview, or a narrower profile: the same `dispatch`, the same answer.
- A link's token as Bearer, `X-Lumap-Token` or cookie, Show or Full: none names a phone, all refused.
  Room, guest and other roles were refused before this and still are. **A phone that only scanned the
  link loses its Record button until it joins** by an invitation or a PIN; the 403 tells it how.
- A program that copied a joined phone's own key passes as that phone. Taking the phone off the list
  ends it. Not changed.
- Left as they are, as decided: Camera learn (needs somebody in the room), the lab's `recording` action
  (the lab runs only when the person started lumap with it on this computer; **REC** shows), `R`,
  *Record now*, a MIDI button.
- The Co-Pilot keeps its approval card. By reading: the card can be pressed by the remote keyboard or
  trackpad door while the owner has *Allow remote keyboard* or *Let phones move the pointer* on, and so
  can *Record now*. That is `remote-keyboard-cannot-press-yes-in-lumap`, not closed here.
- **Closed in the second reading** (below); was open: a wall button in a show file whose action is `/record/start` runs as
  a person and a plain Room or Full link can press it. lumap's menus cannot make one. New to-do,
  priority 1: `a-wall-button-can-start-a-recording`.
- *Record by itself, every live show* is a person's standing choice: a program that takes the show live
  still starts that film.

## Tests written (name, and the exact command that runs them)

- `cargo nextest run -p lumap-core --all-features -E 'test(/recording::/)'`:
  `only_a_start_a_toggle_and_active_on_could_start_a_recording`,
  `a_rule_asks_for_a_recording_when_any_action_would_start_one` (new functions, so neither builds without the
  change).
- `cargo nextest run -p lumap-session --all-features -E 'test(/recording_doors_tests|osc_queue|controllers_start_and_stop/)'`
  - `a_rule_set_off_over_osc_starts_no_recording_and_says_so`: OSC `/notify/doorbell` over UDP. Without the
    change the rule's action sets `record_ask`.
  - `an_mcp_key_starts_no_recording_and_is_told_why_and_may_stop_one`: over HTTP, with Show and Studio
    keys. Without the change the call works and sets `record_ask`.
  - `a_links_token_starts_no_recording_and_may_stop_one`: `POST /api/param`, token shown three ways.
    Without the change it is 200 and sets `record_ask`.
  - `a_phone_that_joined_keeps_its_record_button` and `a_rule_set_off_over_osc_may_stop_a_recording` guard
    what must stay: they pass without the change, and fail if it refuses too much.
- `cargo nextest run -p lumap-app --all-features -E 'test(/a_rule_that_asks_for_a_recording|mcp_|record/)'`:
  `a_rule_that_asks_for_a_recording_says_on_its_card_that_it_will_not_start_one` (the sentence is new).
- `node --test tests/remote/record-from-a-link.test.mjs`: run, passes; run against the old `remote.js`, fails.
- `cargo nextest run -p lumap-control --all-features -E 'test(/role|routes|param/)'`,
  `cargo clippy --workspace --all-features --all-targets -- -D warnings`

`record_ask` is the one field the recorder is started from (`editor/record/app.rs`), so the tests read
that and do not run a camera.

## To check by hand in the app

- Add `/record/start` to a rule in a show file, open it, press *Try it*: nothing records, the card says
  why, and the trace says "Fired just now, but it did not start a recording".
- On a phone that only scanned the Show code, press Record: the reason shows and can be read in full.
  Join with a PIN, press again: it records, **REC** shows. Stop works on both.

## To check on the real rig

- Start and stop from a joined phone and from a MIDI button during a show with the real camera.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `command_bus.rs`, `self.refused_before_it_runs(&env)`: takes `env` to be an owned `CommandEnvelope` at
  that line, as the `record(&env, ...)` beside it does. The file is at exactly 1000 lines.
- `rules_ui.rs`: the wrapped sentence may reach the accessibility tree under another label than the test's
  exact match.
- `recording_doors_tests.rs`: that `redeem_pin`'s second value works as a Bearer token (as in
  `web_page_tests.rs`), and that the server lets one address be refused nine times in a row.
- `remote.js` tells a refused recording from other 403s by the word "recording" in the reason.
- The toast may be too short on screen for a sentence that long.

## Left on the to-do

- Build, tests, a second reader, `cargo xtask docs`.
- `a-wall-button-can-start-a-recording` (priority 1) and `remote-keyboard-cannot-press-yes-in-lumap`.
- Later: `a-rule-may-record-when-a-persons-own-key-set-it-off`.

## Second reading 2026-12-22

Read by an agent that did not write it. No cargo: nothing in Rust was compiled or run. The phone page's
tests ran (`node --test tests/remote/*.mjs`: 229 pass, 0 fail).

### Every way to the recorder's start

`Recorder::start` has one caller, `LumapApp::record_ask` (`editor/record/app.rs`). That is reached from
`Editor::record_ask` (a field), the key `R`, and `record_show` (`record/show.rs`, `playlist.rs`).

| Entry point | Who causes it | Way to the start | A program alone? |
|---|---|---|---|
| *Record now*, *Record show* | person at the computer | sets the field | only by pressing it with the remote keyboard or trackpad, when the owner has those on (`remote-keyboard-cannot-press-yes-in-lumap`) |
| `R` | person at the computer | `record_key` | the same |
| Phone that joined, Show or Full | person | `/api/param`, `dispatch` as PhoneRemote | only with that phone's own key, or by letting itself in (see below) |
| Bare link token, any role | program | 403 in `routes.rs` | no |
| OSC | program | refused in `run_osc`, and again in `dispatch` | no |
| A rule, whatever set it off, *Try it* too | program | `rule_param`, `dispatch` as Rule | no |
| MCP, any profile, preview too | program | `dispatch` as Mcp | no |
| Companion, any asker | person or program | its rights: `/record` is Never | no |
| Co-Pilot | AI, after a yes on its card | `dispatch` as Assistant | no: a link's token cannot say yes |
| Wall button: link, phone pointer, shortcut address, hand on the wall menu, *Test* | anybody | `execute_wall_rule_action`, as Person | **was yes, now no** |
| MIDI | a hand | `dispatch` as Midi | through a virtual MIDI port, if the show maps one; accepted |
| Camera learn: a zone or a hand sign | whatever moves in view | `send_camera_patches`, `handle_control`: **not the bus, no check** | **yes**: a picture moving on the wall inside the zone is enough, and the tie can come in a show file |
| Lab `recording`, and `param` with `/record/start` | program with the lab's token | sets the field; `dispatch` as Lab | yes, accepted |
| *Every live show* | person's standing choice | `follow_show` sees `show_mode` turn on | yes, see below |
| Playlist entry with its record box on | person presses Play | `record_show` | later shows of the list start theirs with nobody there; a standing choice |
| Party | person | show mode, so *every live show* | no |
| A cue, a follow-on | anybody | a cue's values go to `apply_patch`, which knows no `/record` | no |
| Game, app, widget, soundboard, inbound webhook | program | no way but a rule | no |

**Every live show.** `Command::GoLive` is for the computer and the lab only (`AuthScope::LocalUi`): OSC, MCP,
a rule, a phone and the Co-Pilot cannot take a show live, and the companion needs a yes at the
computer. What can: the lab's `go_live`; whatever starts lumap with `--show`, at login, or again after a
crash in a show; and a press through the remote keyboard or trackpad. Smallest cure: keep who took the show live
beside `show_mode`, and let `follow_show` begin a film only when that was a person.

**One place?** Not yet. Every start by address passes `record_control`, which is not told who asks; `dispatch`
is told, and the check is there, but Camera learn goes round it, wall buttons call themselves a
person, and the phone link's check is in the server because `Actor::PhoneRemote` does not say whether the
phone joined. Panels and the lab write the field themselves. `By` at `record_ask` (Hand or Show) is not who
asked. To-do: `every-recording-start-says-who-asked`.

**Joined** is `phone_id.is_some()`: a key in the phone store, the same notion as commit e25cca93. A program that
holds such a key passes as the phone; known. A Show or Full invitation waits for *Allow*, and a Room one
gives a role that may not set `/record/`. But `POST /api/phones/allow` asks only for the Full role, so a program
with the bare Full token **and** an open Show or Full invitation can let itself in and then record. Older than
this change. To-do: `a-link-cannot-let-its-own-phone-in`.

**Spellings.** The check and the recorder read the address with the same `ParamAddress::parse`, exact and
case-sensitive: `/Record/start`, `/record/start/`, `//record/start` and `record/start` start nothing. There is no
alias and no batch of commands. A stored cue holds no recording state.

**Stop.** `/record/stop` and `/record/active 0` pass every door. **`/record/toggle` from OSC, a rule, MCP or a
bare link does not stop a running one**: it is refused whatever the recorder is doing, and the answer names
`/record/stop` (a link's says stopping works). The landed OSC change chose that on purpose. The lead's brief for this reading says a toggle must stop, so the
lead must choose. A cure with no race: a program's toggle, while one runs, becomes `Ask::Stop` and never
`Ask::Toggle`.

**Refusals.** OSC: one packet back and the status line. MCP: `isError`. A rule: its trace and card. A link: 403.
None sounds or shows in the room.

### Fixed

- Wall buttons: one guard in `execute_wall_rule_action`, which every press goes through. It refuses a joined phone and
  *Test* too, because nothing there says who pressed. The status line gives the reason instead of "Wall button: ...", for any
  action that failed. A shortcut's address still answers that it ran, and the status line then says
  "Shortcut: ..."; nothing records.
- The 403 carries `code: "recording_needs_a_person"` and the page goes by that, not by the word. A long toast
  stays longer (50 ms a letter), so the sentence can be read.
- Tests: `a_wall_button_pressed_by_a_plain_link_starts_no_recording_and_may_stop_one`,
  `a_wall_button_pressed_on_the_wall_starts_no_recording_and_says_so` (both set `record_ask` without the guard),
  and the page's *any other refusal says only that the link may not*.

### Tests, as read

Each refusal test goes in through UDP or HTTP and would find `record_ask` set without the change. They read
`Editor::record_ask`, the only thing these doors can set, not the `Recorder`, which is in `lumap-app`. No test
runs the app's recorder behind a refused door. `state/rules.rs` needed no change: every parameter action of a rule goes
through `rule_param`, and that through `dispatch`.

### For the lane

First: `cargo clippy -p lumap-session --all-features --all-targets -- -D warnings`, then
`cargo nextest run -p lumap-session --all-features -E 'test(/recording_doors_tests|spatial_menu|osc_queue/)'`, then
`cargo nextest run -p lumap-control --all-features`, then the plan's other commands.
Most likely to fail: the chained arrays in the wall button test; the `matches!` guards in `core/recording.rs`
under pedantic clippy; the exact-label match in `ambient_rule_menu_tests.rs` (by reading, a label keeps its whole text
when it wraps, and the card shows it without being opened).
