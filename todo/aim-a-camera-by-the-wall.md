---
id: aim-a-camera-by-the-wall
title: Set a camera up by watching the wall until it says Got it
status: open
priority: 1
area: camera
files: [crates/lumap-session/src/scan/story.rs, crates/lumap-app/src/editor/panels/scan/adjust.rs, crates/lumap-app/src/editor/panels/scan/place_by_light.rs, crates/lumap-app/src/editor/panels/steps/camera.rs]
depends: []
added: 2026-12-15
---
Second part of the owner's request. The check tells what the camera sees; this shows it on the
wall, so that nobody walks back to the laptop.

Aiming without looking at the laptop.

Pressing **Aim it** starts the patchwork and turns the *wall* into the screen:

- A square the camera can see gets a steady signal-coloured dot. A square it cannot gets an empty
  ring. (They do not swap, and those spots are left out of the sum.)
- A large arrow and at most four words, from the camera's point of view: **Turn it left**, **Move
  it back**, **Hold it still**. When all squares have dots, the border turns signal and the wall
  says **Got it**.
- First answer after about 3.2 s plus the delay. Once the delay is known, the dots follow after
  about 2 s of holding still. While the camera moves, the wall says **Hold it still** instead of
  guessing.
- When nothing is seen, the wall asks, large: **Can you read this? Then turn the camera towards
  it.**
- The same dots, arrow and words are drawn over the camera's picture in lumap, and on lumap's
  phone page. With `use-my-phone-as-a-camera` the phone *is* the camera, and it shows them over
  its own picture.
- A soft tick when the answer changes, and, if a controller is connected, a short buzz when it
  sees everything, so nobody has to look anywhere. The tick can be switched off.
- It ends by itself 3 s after **Got it**, after 3 minutes, on `Esc`, and at once when a show
  starts.

Awkward cases.

| Case | What lumap does |
|---|---|
| Daylight | The rhythm adds up over 6.4 s, so faint light still counts. Below that: **Cannot tell**. Never "turn the camera". |
| Dark room | Starts gently (60 % grey), so the phone does not burn out. Goes up to white only if nothing is found in one round. |
| Very late phone | Delay found up to 3.2 s. If pictures come too unevenly: "The camera is too far behind. Move the phone nearer the Wi-Fi." |
| Phone sets its own exposure | Total light stays level; drift is subtracted. |
| Two projectors overlap | One at a time, each with its own arrangement. The card says "Sees Left, not Right". |
| Somebody in the beam | Squares inside the view that do not answer: "Something is in the light, middle". Moving people only lengthen the wait. |
| Television or lamp in view | Never counted (rhythm, then arrangement). |
| Mirror or window | Arrangement is mirrored and small: "It sees a reflection". |
| Projector window closed | lumap knows: "The projector's window is closed" with **Open it and check**; closes it again after. |
| Window not on a projector | lumap knows (`unplaced_projectors`): "This projector is not on a display yet". |
| Projector off, asleep, wrong input, or the desktop showing | lumap cannot know, but the person can see. One question: "Do you see light squares on the wall?" **Yes** -> aim the camera. **No** -> "Switch the projector on and pick the input the laptop is on", with **Bring the window to the front**. |
| Camera black, frozen, gone | The camera's health is said first (`one-honest-camera-light`). No check runs on a picture that stands still. |
| Several cameras | All are judged in the same round, each with its own answer and delay. |
| A wall full of things (shelves, a bowl, a box) | Each spot is judged by itself, so edges and colours do not matter. Very dark things give "dark there", not "turn the camera". |

**Build it so.** The run of the check (session `sighting.rs`) gets an *aiming* mode that goes on
until every square has a dot, with the dots and the arrow drawn by
`lumap-vision/src/sighting.rs:render`. The arrow comes from which squares are out of view, seen
from the camera and turned the way the check found the picture to be turned. The walk-up picture
of `tags-while-you-carry-the-camera` comes straight after *Got it*, so the user sees one step, not
two.

**Done when.** A test with a made-up camera that turns from the sofa to the wall gets each message
once and in order, and ends with *Got it*; with one corner covered it says what is in the light,
not "turn the camera"; the whole thing can be started, followed and left with the keyboard, and a
screen reader hears each change once; on the rig somebody sets up the phone without looking at the
laptop.

**Size:** medium. **Value:** 5. **Sure:** 4.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Most of this is in the code already (found by grep on 2026-12-22, read, not run):
- *Aim it* is on the camera card: `crates/lumap-app/src/editor/panels/steps/camera_aim.rs`
  (the button, why it is greyed in a blackout or with no projector, the "Aiming tick sound"
  switch, the controller buzz, Escape, marks over the camera's picture, **Got it**).
- The session side is `crates/lumap-session/src/sighting_aim.rs` (`tick_wall_aim`), and the
  vision side is `crates/lumap-vision/src/sighting/` (`aim.rs`, `render.rs`, `words.rs`),
  not the single `sighting.rs` named above. The sentences "Can you read this? Then turn the
  camera towards it.", "Cannot tell", "It sees a reflection" and "Something is in the
  light" are there.
- `one-honest-camera-light` and `use-my-phone-as-a-camera` are no longer on the list.

Not found by grep: "Aim it" in `CHANGELOG.md` or `docs/rig/camera-check.md`; a try-out card
for it in `tryout/`; "Do you see light squares on the wall?" and *Bring the window to the
front*; the aiming marks on the phone remote page (`crates/lumap-control/assets/remote.js`
has no "aim").

So what is left for whoever takes this: go through the bullets and the table of awkward
cases above one by one against the code and tick each as there, or missing. Then finish the
missing ones, write the guide and the changelog (neither may say it before the app does it),
and write the try-out card for the rig. If nothing is missing but docs and the card, this is
a small task.

Done looks like, added: a table in the pull request, one row per bullet and per awkward
case, with the test that proves it or "missing, now built". The UI test for keyboard and
screen reader named in "Done when" exists and passes (check `camera_aim.rs`'s own tests
first). The try-out card says what to do on the rig and is not ticked by an agent.

UI/UX (check each in the app, fix what is not so):
- Found from the **Camera** card in Rig; also from the command palette (Ctrl+K: "Aim the
  camera").
- The wall's words are at most four, large, and never the only signal: the dot or ring, the
  arrow and the word say the same thing. The tick and the buzz can be switched off.
- It can be started, followed and left without a mouse; a screen reader hears each change
  once, not every frame.
- It never starts or goes on in a live show, and ends at once when one starts. Blackout
  wins over it: the wall goes dark and the card says why aiming stopped.
- Every failure in the table has a next step in its words; none says only that something
  failed.
- Phone remote: the same marks on the phone page are wanted above; if they are left for
  later, add a task and say so here.
- Docs: `docs/rig/camera-check.md`, `docs/rig/phone-camera.md`; CHANGELOG.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-aim-a-camera-by-the-wall.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 4: this looks built (crates/lumap-session/src/sighting_aim.rs, crates/lumap-vision/src/sighting/aim.rs, aim_tests.rs). Check it against its done-list and close it; do not start it again.
