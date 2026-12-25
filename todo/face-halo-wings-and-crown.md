---
id: face-halo-wings-and-crown
title: Halo, wings and a crown: light on the wall behind you that follows you round the room
status: open
priority: 3
area: library
files: []
depends: [face-follow-a-face-with-light]
added: 2026-12-22
---
Owner's idea 2026-12-22, from a film of a projected mask that follows a face. Stand in front of the wall and wings open behind your shoulders, a halo sits over your head, a crown, antlers for Christmas, a speech bubble with what the companion heard. Drawn on the wall behind the person from where the camera sees them, sized by how far they stand; with several people each gets their own. A forgiving first face look because it is on the wall, not the skin. Common to all the face work: lumap has hand tracking (crates/lumap-vision/src/hand_track.rs) but no face tracking yet; faces are read on this computer only, never saved or sent, and the camera pill says a face is being followed. The projector never lights the eyes: a soft dark patch sits over each eye, always, with no switch to turn it off. A webcam at 30 pictures a second and a projector's own delay put the light about a tenth of a second behind a moving face, so the mask is predicted ahead, eased, and fades at its edges when the head moves fast instead of sliding off. UI: a tile row 'Behind me'; it asks once to stand a step from the wall; guests get one each without choosing. Done: a test with two drawn people keeps each halo over the right head, a film is rated.

Added 2026-12-22 (to-do review): what a new session needs beyond the text above.

Where it lives: nothing of it exists yet. Not found by grep for "face" in
`crates/lumap-vision/src/lib.rs`: there is no face module. The nearest code is hand tracking
(`crates/lumap-vision/src/hand_track.rs`, `hands.rs`), the camera's vision worker in
`crates/lumap-session`, the camera pill (`crates/lumap-app/src/editor/panels/camera_pill.rs`, `label` and
`pill_and_popover`) and, for the wall behind a person, `crates/lumap-session/src/room/shadows.rs`. "Wall apps" is
not in the app yet either (not found by grep in `crates/`): it is the kind
`wall-apps-a-third-kind` adds, so until that lands the tile goes under the Library filter that
fits ("Room FX" or "Creatures & 3D", `panels/steps/content_features.rs`).

What it looks like on a bedroom wall: the person stands a step from the wall; behind their
shoulders two wings of soft light unfold over about a second, or a thin ring of light sits
over their head. It is drawn on the wall, so the person's own shadow is the only dark part.
It starts when a person stands still for a second in front of the wall, follows them as they
walk, and folds away a second after they leave. With music the wings beat on the bar and the
halo brightens a little on each beat.

UI/UX for this one: a tile row "Behind me" with a tile each for Wings, Halo, Crown, Antlers
and Speech bubble, each a picture of a small figure wearing it. The first time, one line on
the wall and on the card: "Stand one step from the wall." Guests need not choose: each new
person gets the same thing in their own colour. More than four people: the first four keep
theirs and the card says "Four at a time". The speech bubble shows only what the companion
heard when the companion and its microphone are on, and never during "Friends are here".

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
