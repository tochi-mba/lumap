# docs-first-show-tutorial: a new page, "Your first show", from the welcome screen to live

The page only. No code was changed, nothing was built and nothing was run in the app.

## Files changed

- `docs/get-started/first-show.md`: new.
- `docs/nav.json`: its entry, second under "Get started", after Light up your wall.
- `docs/get-started/first-light.md`: a last part, "Next", that links to it.
- `docs/get-started/window.md`: one sentence that links to it.
- `CHANGELOG.md`, `todo/docs-first-show-tutorial.md`, `todo/docs-screenshots-five-workspaces.md`.

What the lane must do, in this order: `cargo xtask docs` (it makes `site/docs.html`, `site/docs/`
with the new page, and `site/sitemap.xml`; commit them), then `cargo xtask check-docs`, then
`cargo xtask check-site-docs`.

The labels the page names, and where each is in the code. `E` is `crates/lumap-app/src/editor`,
`S` is `crates/lumap-session/src`.

| Label | Where |
|---|---|
| Menu > Home / Menu > Recent shows | `E/panels/shell.rs` 555, 635 |
| Try it / Start from the demo / One projector only | `E/panels/start.rs` 41, 35, 37 |
| `wall-left`, `left` | `crates/lumap-core/src/project/demo.rs` 72, 46 |
| Output: Off / PREVIEW WINDOW / LIVE: ... | `E/panels/output_pill.rs` 49 to 54 |
| Turn the wall on / Turn the wall off / Rescan displays / Close | `E/panels/output_pill.rs` 310, 306, 318, 279 |
| `I`, three seconds | `S/state/objects_layout.rs` 98 |
| Practice wall (above the canvas) | `E/panels/steps/map.rs`, `toolbar` |
| Library (tab) | `E/frame.rs` 590 |
| Apply to: ... / Take off the last library choice | `E/panels/steps/content.rs` 518, 578 |
| Best looks / Northern lights | `E/panels/steps/content_looks.rs` 49, `crates/lumap-core/src/looks.rs`, `BEST` |
| Transform / Opacity | `E/panels/steps/map_inspector.rs` 90, 280 |
| + Save current room as moment / Moment 1 | `E/panels/steps/storyboard.rs` 21, `S/state/cue_edits.rs`, `next_moment_name` |
| Storyboard (tab) | `E/panels/steps/show.rs` 196 |
| GO (the big button in Perform) | `E/panels/steps/bus.rs`, `transport` |
| Play / live | `E/panels/steps/storyboard.rs` 560 and `card_actions_row` |
| `Space` (GO, in Perform and live) | `E/shortcuts.rs`, `k.go` |
| left has no display yet / Place on free displays | `S/state/readiness.rs`, `Fix::label` 134 |
| `F10`, and `F10` again | `E/shortcuts.rs`, `k.show` |
| LIVE LOCK | `E/panels/show_mode.rs` 93 |
| `Escape` twice, `Ctrl+Shift+D`, `Ctrl+S`, `B`, `Tab` and arrows | `E/panels/widgets.rs`, the shortcuts list |

Pictures the page has no place filled for (none on disk shows the app of today), one after each
"You should see": the demo in Design; the output panel open with `LIVE:`; the four corners with one
being dragged; the Library with Best looks and the look on the canvas; three moment cards; the check
before going live with every line ready; show mode with LIVE LOCK. They are named on
`docs-screenshots-five-workspaces`.

## Tests written (name, and the exact command that runs them)

None: Markdown and `nav.json` only. The UI test that drives the page is still on the to-do.

## To check by hand in the app

Follow the page from top to bottom on a laptop with a projector, then once with the projector
unplugged, and write down each place where the screen differs from "You should see".

## To check on the real rig

- `Output: Off`, **Turn the wall on**: the demo lands on the projector and not on the laptop, without
  going to Rig first.
- The dim cue (30%) can be told from the full one on a real wall.

## Least sure of (...)

- "It takes about ten minutes": a guess from the to-do, not measured.
- That the first `Space` goes to Moment 1. Read from `next_index` (no cue is live after storing), and
  not seen.
- That `Space` still means GO right after a click on **+ Save current room as moment**. `read_keys`
  takes the key before the button can; not seen.
- That a click on the grid selects `wall-left`, and that `Tab` picks a corner while the pointer is on
  it: read in `handles.rs`, not tried.
- "The right side of the picture is softer than the left": from the demo's blend (0.2 on the right),
  which the one-projector demo keeps.
- **Rescan displays**, then off and on again, after switching to Extend: read from
  `toggle_projector_outputs`; whether the new display is known by the next press was not seen.
- With no projector, going live opens a window for `left` on the only screen: read from
  `windows_at_go_live`. How large that window is, and whether it covers the editor, is not known.
- The message after saving starts with "saved" and the file's place. The page says only that the
  file's name is in it.

## Left on the to-do

The UI test, the pictures, a second link in `README.md`, `site/index.html` and on the welcome screen,
and one real newcomer trying it. Different from the to-do's outline, because the app is different:

- "Rig" and "one projector per display" are not a part of the page: the demo's projector is put on
  the projector's display by **Turn the wall on**.
- A cue does not remember which look a surface shows (`live_addresses` in
  `crates/lumap-core/src/cues.rs`), so the three cues are full, dim and dark.
- The main button is **+ Save current room as moment**; "Keep this look as a new cue" is the small
  one beside it.

## Second reading 2026-12-22

By a reader who did not write it. Read against the code at the base of the change; nothing was built
or run.

Checked: every button, tab, key and message the page names, and each step in order, from the welcome
screen to `Ctrl+Shift+D`. The names, links, headings, banned words and long dashes went through a
hand-written copy of the rules of `check-docs` and `check-site-docs`. It is not the real check.

False, and changed:

- **Go live** did not work as written. "Press `Space` to go through your cues" ended on the dark cue, so
  the next line, "Press `B` again and the picture is back", showed a dark wall. The part now goes one cue,
  then the blackout, then the last cue, and says what to do when the wall stays dark.
- After **Rescan displays** the picture moves to the projector by itself (`place_new_projectors`). Turning
  the wall off and on is now only for when it does not.
- "About ten minutes" was a guess, and is gone from the page, first-light.md and the changelog.
- `check-site-docs` would have refused *Best looks*: the screen writes "Best looks (12)", so the name was
  on no list. It is in `docs/ordinary-names.txt` now.

Changed without being false: the first fade is started with the GO button, so that nobody presses a
button again with `Space` after using the keyboard; "Show left here" for a grid on the wrong screen; the
window that opens with no projector is called small and movable.

Confirmed in the code, from the list above: the first GO goes to Moment 1 and GO stops after the last
cue (`next_stop`); a click with the mouse leaves `Space` as GO; a click on the grid selects it and `Tab`
picks a corner while the pointer is on it; the soft right side; the window with no projector is about 480
points wide and does not cover the editor (`unzoomed_spec`); the message after saving has the file's name.

Not confirmed, only a real run can: that the demo lands on the projector at the first press, that the
picture follows **Rescan displays** when Windows has just been set to Extend, that 30% looks dim on a real
wall, and how the page reads to somebody who has never seen lumap.
