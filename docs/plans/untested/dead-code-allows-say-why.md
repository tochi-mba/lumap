# dead-code-allows-say-why

Written 2026-12-22 by reading. Nothing here was compiled, linted or run; only `rustfmt` and
`scripts/todo.py check` ran.

At commit `357725f` production code had 31 allows for `dead_code`, not 29: 11 for another system
(two are new, in `clipboard.rs`), 8 `not(test)`, 12 bare. Now there are 32, one for
each item it covers, and every one gives a reason.

## Files changed

Line numbers are those before the change.

| Where | Item | Who uses it | What was done | How sure |
|---|---|---|---|---|
| `lumap-app/src/theme/primitives.rs:63` | tone `PillTone::Info` | production: `steps/ambient.rs`, `storyboard.rs`, `camera_slots_wifi.rs` and more | allow removed | sure |
| `theme/primitives.rs:251, 260` | `ListItem` and its `impl` | only `theme/tests.rs` | kept with a reason (second reading); to-do `icons-and-rows-are-drawn-or-go` | sure |
| `theme/primitives.rs:373, 379` | `PropertyContent` and its `impl` | only `theme/tests.rs` | kept with a reason (second reading); same to-do | sure |
| `theme/icons.rs:11` | the enum `Icon` | 12 of 25 are drawn; the other 13 only by the test that draws all | removed: Sliders, Gamepad, Sun, Moon. Kept, each with a reason (second reading): Projector, Camera, Stop, Record, Settings, Error, Search, Plus, Refresh. The allow on the whole enum is gone; the `too_many_lines` one on `paint_icon` stays, about 140 lines | sure |
| `editor/panels/widgets.rs:306` | `term_goes_to` | only the test beside it | removed, 7 lines, with its name in the `use` of `panels/mod.rs`. Production asks `help_topics::goes_to` itself | sure |
| `editor/panels/widgets.rs:348` | `term_label` | production: `steps/ambient_sections.rs` | allow removed | sure |
| `editor/lab/progress.rs:137` | `record_stopped` | nothing | removed, 7 lines, with the import of `activity`. The Stop button writes its line in `sync_and_maybe_stop` | sure |
| `editor/ghost_overlay.rs:94` | `PressPreview::point_on_wall` | only the test beside it | `#[cfg(test)]` in place of the allow | sure |
| `lumap-sources/src/live_input/camera/netcam_probe_rtsp.rs:827` | `looks_like_rtsp_head` | nothing | removed, 5 lines, with the import of `parse_rtsp_response` | sure |
| `netcam_probe_rtsp.rs:833` | `format_options_request` | nothing | removed, 5 lines, with the import of `build_rtsp_request_with` | sure |
| `live_input/spout.rs:37, 59, 72, 93` | `Handoff`, `leave`, `spare`, `forget_spares` | the Windows receiver thread, and tests | reason added | sure |
| `live_input/camera/ffmpeg.rs:46, 49` | `Api::AvFoundation`, `Api::V4l2` | `Api::native` on a Mac, on Linux, and tests | reason added | sure |
| `lumap-control/src/platform.rs:322, 335, 340` | `allow_rule_script`, `utf16_bytes`, `encode_base64` | `allow_in_firewall` on Windows, and tests | reason added | sure |
| `xtask/src/shelf/thing.rs:113` | field `film` | read by nothing in xtask; it must be there, since an unknown field is refused | reason added: the film maker reads it from the file | sure |
| `lumap-sources/src/generator/helpers.rs`, five | `Timed`, `TimedLayer`, `relief` | only tests | left: the reason is there, the to-do is `looks-use-timed-and-relief` | read |
| `lumap-session/src/room/hand_pen.rs`, two | `endless`, `endless_hands` | only tests | left: the reason names `app-endless-canvas` | read |
| `lumap-sources/src/live_input/clipboard.rs:13, 140` | `mod linux`, `parse` | Linux; the Windows and Mac readers; tests of both everywhere | reasons added (second reading) | sure |

In `theme/tests.rs` only the last icon's label changed, to `Icon 20`. The test in `widgets.rs` asks
`help_topics::goes_to` what it asked `term_goes_to`.

## Tests written

None: no behaviour changes. What proves it is the compiler:

- `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- The tests that were edited: `cargo nextest run -p lumap-app --all-features -E
  'test(/vector_icons_paint_cleanly/) | test(/branded_widgets_and_studio_primitives/) |
  test(/term_label_sets_canonical_description/) | test(/preview_triggers_on_hover/)'`
- `cargo nextest run -p xtask -E 'test(/shelf/)'`

Linux proves everything but this: that `Api::V4l2` stays quiet off Linux, that `spout.rs` and
`platform.rs` are as before with their Windows code built, and that no Windows or Mac code used a
removed item (a search of all text, code for other systems included, found none). Those need CI's
Windows and macOS jobs.

## To check by hand in the app

Nothing: no removed item was on screen.

## To check on the real rig

Nothing.

## Least sure of

- A branch that cannot be seen from here may use one of the four removed icons. It would fail to
  compile after the merge; bring back only the one it uses.
- `--all-targets` builds the binary both with and without tests. An item that only tests use
  would be named in the build without them; each remaining one was looked up by name, not built.

## Left on the to-do

Nothing. Delete its file once the lane has proved the change. Two to-dos came out of it:
`icons-and-rows-are-drawn-or-go` and `pointing-at-a-control-glows-on-the-wall`.

## Second reading

2026-12-22, by a reader who did not write the change. Read only: nothing was compiled, linted or run
except `rustfmt --check` and `scripts/todo.py check`. The tables and lists above were corrected to
what the change is now.

**Checked.**
- Each removed name was searched for in every tracked file (Windows and Mac code, tests, examples,
  comments): no use is left. It was also searched for in the 47 local and remote-tracking refs of
  this clone and in the uncommitted work of its other worktrees: none uses one outside the places
  they had at `357725f`. Branches that only exist on other machines could not be looked at.
- No icon is chosen by a string. The wall buttons' `WallButtonIcon` is another type.
- `PillTone::Info` and `term_label` are used in code with no `cfg` on it, and lumap-app has no
  `cfg(feature)` at all: they are used on every system and with any features.
- `point_on_wall` alone used nothing: `PreviewRequest`, `point` and `on_wall` have other uses.
- After the two RTSP helpers and `record_stopped`, the imports left are used, and
  `parse_rtsp_response` and `build_rtsp_request_with` still have callers in `actioncam_wire.rs`.
- `reason` needs Rust 1.81; the tree already used it. Each reason was held against the code that
  uses the item.
- CLAUDE.md and the guides name none of the removed items.

**Changed.**
- `theme/primitives.rs`: `ListItem` and `PropertyContent` are back as they were, with a reason.
- `theme/icons.rs`: nine general icons are back as they were, each with its own reason, so the
  compiler still names any other icon that stops being drawn. The `too_many_lines` allow is back.
- `theme/tests.rs`: the checks of the two rows are back; the last icon of 21 is `Icon 20`.
- `clipboard.rs`: both reasons.
- `editor/panels/widgets.rs`, its test: the two checks that went with `term_goes_to` are back, asked
  of `help_topics::goes_to`, which stays. `help_topics.rs` tests only words that are known, so the
  one for an unknown word had been lost.

**Why they are back.** Other crews are building screens on branches that cannot be seen, and these
are what a new screen would reach for. That is caution, not a found use.

**Tests.** Every check of code that stays is there again. No new test, so none can fail without the
change; the proof is the compiler.

**Not decided by reading.** Whether clippy is clean, on any system.

**Verdict: ready for the lane.**
