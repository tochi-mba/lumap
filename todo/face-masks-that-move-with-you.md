---
id: face-masks-that-move-with-you
title: Face masks: a skull, neon lines, a tiger, a robot, that open their mouth when you do
status: open
priority: 2
area: library
files: []
depends: [face-follow-a-face-with-light]
added: 2026-12-22
---
Owner's idea 2026-12-22, from a film of a projected mask that follows a face. The look from the film. A set of masks drawn on the face mesh: skull, neon wireframe, tiger, robot, cracked porcelain, galaxy, and for the season Santa's beard and a red nose. Each follows the brows, the blink and the mouth; each has an entrance (it draws itself on from the nose outward) and reacts to the beat. Common to all the face work: lumap has hand tracking (crates/lumap-vision/src/hand_track.rs) but no face tracking yet; faces are read on this computer only, never saved or sent, and the camera pill says a face is being followed. The projector never lights the eyes: a soft dark patch sits over each eye, always, with no switch to turn it off. A webcam at 30 pictures a second and a projector's own delay put the light about a tenth of a second behind a moving face, so the mask is predicted ahead, eased, and fades at its edges when the head moves fast instead of sliding off. UI: tiles with a picture of each on a face; a tap changes mask with a half-second morph; the phone remote has the same tiles so the person wearing it can change it; 'Make my own' takes any picture and pins it to the face with three taps (eyes, mouth). A white or pale face takes light best - say so once, and offer 'brighter' for darker skin and beards rather than leaving it dim. Done: eight masks, each filmed on a face and rated 4.7 or better, frame time inside the budget.

Added 2026-12-22 (to-do review): what a new session needs beyond the text above.

Where it lives: nothing of it exists yet. Not found by grep for "face" in
`crates/lumap-vision/src/lib.rs`: there is no face module. The nearest code is hand tracking
(`crates/lumap-vision/src/hand_track.rs`, `hands.rs`), the camera's vision worker in
`crates/lumap-session`, the camera pill (`crates/lumap-app/src/editor/panels/camera_pill.rs`, `label` and
`pill_and_popover`) and, for the wall behind a person, `crates/lumap-session/src/room/shadows.rs`. "Wall apps" is
not in the app yet either (not found by grep in `crates/`): it is the kind
`wall-apps-a-third-kind` adds, so until that lands the tile goes under the Library filter that
fits ("Room FX" or "Creatures & 3D", `panels/steps/content_features.rs`).

What it looks like in a bedroom: the room is dark; the person faces the projector's wall
side-on or stands in the beam with their back to the wall, and the mask is on their face. The
wall behind shows only a faint glow in the mask's colour. A mask starts by drawing itself
from the nose outward in about a second and ends by fading in half a second. On the beat a
line of the mask brightens; it never blinks the whole face.

UI/UX for this one: a tile row "Masks" with eight tiles, each a picture of the mask on a
plain face. One tap changes the mask. "Make my own" opens a card with three steps: "Choose a
picture", "Tap the left eye, the right eye, the mouth" (three numbered dots, each movable,
with Back), "Wear it". The once-only hint: "Light shows best on pale skin. If it looks dim,
press Brighter." with the button "Brighter" (three steps, capped). The phone remote shows the
same tiles under the Room link so the wearer can change it without the laptop.

Split when taken: the eight masks and the tile row first; "Make my own" second; the phone
tiles third.

Shared UI/UX rules for the face work: the camera pill says "Following a face" while it does, in
words and not by colour alone; Esc and the pill's Stop turn it off at once and the wall goes back
to what it showed. Each failure is one plain sentence with a next step: "I cannot see a face.
Step into the light and look at the camera.", "I see two faces. Raise a hand to be the one.",
"It is too dark to see you. Turn on a lamp behind the projector.", "You are too far. Come two
steps closer." Nothing of this starts by itself in a show: it is switched on by a person, and
blackout (B) still blacks the wall and the face. Every control has an accessible name and is
reached by Tab. Nothing about a face is written to the show file, the log or the flight
recorder; a test greps the saved show for it.

Frame time: 8 ms a frame is the target for the whole wall with this piece on it. Measure it with `crates/lumap-session/src/pace.rs` (`p95_ms`, `part_ms`) in a session test that plays the piece for 600 frames at 1920 x 1080 on the software path, and say the p50 and p95 in the PR; what only the rig can show (the weak laptop, two projectors) is a `tryout/` card, never a claim.

Safety, beyond the eye patches: no more than 3 flashes a second on a face or behind it, no full
white on skin (cap at about a third and let the "brighter" choice raise it in steps), and the
light fades out rather than jumps when the face is lost.

Docs: a page under `docs/interactive/` (name it after the tile), a line in `docs/terms.json`
for each new label, the privacy sentence in the page's first paragraph, and a `CHANGELOG.md`
line. What needs a real face and the projector is a `tryout/` card.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D1 decided: light on a face is allowed only for a face lumap was asked to follow, eye patches always, no switch; if the guard camera is lost, following stops at once. somebody-is-in-the-light owns the rule; this to-do already agrees.
