---
id: face-follow-a-face-with-light
title: Faces: lumap finds a face and keeps light on it as it moves
status: open
priority: 2
area: vision
files: []
depends: [somebody-is-in-the-light]
added: 2026-12-22
---
Owner's idea 2026-12-22, from a film of a projected mask that follows a face. The groundwork for every face look. A face model gives the outline, eyes, brows, nose, mouth and the head's turn; the room scan turns camera points into projector points at the face's distance (it is in front of the wall, so the wall's map alone is wrong: use the two-camera or size-of-face estimate and let the person nudge 'nearer / further' once). Prediction a tenth of a second ahead from the last few positions; a steadied outline; lost for half a second fades out. The projector's own light on the face must not confuse the tracker (see vision-ir-dark-room-presence-and-hands for an IR camera). Common to all the face work: lumap has hand tracking (crates/lumap-vision/src/hand_track.rs) but no face tracking yet; faces are read on this computer only, never saved or sent, and the camera pill says a face is being followed. The projector never lights the eyes: a soft dark patch sits over each eye, always, with no switch to turn it off. This is the one exception to 'light stays off people' and somebody-is-in-the-light owns that rule (decided, D1): when the camera that guards people is lost, face following stops at once and the wall goes to 30 % with a card. A webcam at 30 pictures a second and a projector's own delay put the light about a tenth of a second behind a moving face, so the mask is predicted ahead, eased, and fades at its edges when the head moves fast instead of sliding off. UI: a 'Follow my face' tile under Wall apps with one page: stand here, look at the camera, a dot lands on your nose - 'Is the dot on your nose?' Yes / Nudge. Words for each failure: no face, two faces (pick one by raising a hand), too dark, too far. Esc or the Hands-style pill turns it off at once. Done: on drawn faces the light stays within 2 cm at walking-pace head turns in a test, the eye patches are tested to cover the eyes in every frame, a UI test walks the page with a fake face, and a film on a real face is rated.

Added 2026-12-22 (to-do review): what a new session needs beyond the text above.

Where it lives: nothing of it exists yet. Not found by grep for "face" in
`crates/lumap-vision/src/lib.rs`: there is no face module. The nearest code is hand tracking
(`crates/lumap-vision/src/hand_track.rs`, `hands.rs`), the camera's vision worker in
`crates/lumap-session`, the camera pill (`crates/lumap-app/src/editor/panels/camera_pill.rs`, `label` and
`pill_and_popover`) and, for the wall behind a person, `crates/lumap-session/src/room/shadows.rs`. "Wall apps" is
not in the app yet either (not found by grep in `crates/`): it is the kind
`wall-apps-a-third-kind` adds, so until that lands the tile goes under the Library filter that
fits ("Room FX" or "Creatures & 3D", `panels/steps/content_features.rs`).

Size: this is more than one change. Split when taken:
1. Finding a face: a pure module in `crates/lumap-vision` (outline, eyes, brows, nose, mouth,
   head turn) from a camera frame, with drawn test faces. A new model or dependency is a
   decision: say what it is, its licence and its size, and that it runs on this computer only.
2. Camera point to projector point at the face's distance, the prediction and the fade-out,
   in the session's vision worker, with the eye patches and their every-frame test.
3. The "Follow my face" page with its questions, failures and the camera pill's line, and
   the UI test with a fake face.
4. The rig part: a film on a real face, as a `tryout/` card.

What it looks like on a bedroom wall: nothing on the wall. A soft dot of light the size of
a coin sits on the person's nose, then a thin outline round the face, to prove it follows. It
starts when the person presses the tile and answers "Yes" to "Is the dot on your nose?"; it
ends with Esc, Stop on the pill, or when no face is seen for 10 s.

UI/UX for this one: the page is three plain steps with one question each: "Stand about two
steps from the wall and look at the camera." / "Is the dot on your nose?" with the buttons
"Yes" and "No, move it" (which shows four arrows and "Nearer" / "Further") / "Turn your head
slowly. Does it stay?" with "Yes" and "Try again". The nudge is remembered for this room.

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

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D1 decided: a followed face is the one exception to 'light stays off people' (rule owned by somebody-is-in-the-light), eye patches always; guard camera lost stops face following at once. Not added to depends: wall-apps-a-third-kind (the body gives a place for the tile until it lands). Which face model may ship still waits on the owner: D9.
