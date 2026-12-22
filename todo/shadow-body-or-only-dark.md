---
id: shadow-body-or-only-dark
title: Every difference on the wall gets a name: shadow, body, other light, or cannot tell
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/shadow.rs, crates/lumap-session/src/vision.rs, crates/lumap-session/src/room.rs]
depends: []
added: 2026-12-15
---

What is wrong: **Shadows are judged against the wall of now, with the light of the day of the
scan.** Seen in the code.
- *Evidence:* the delay is measured for every camera and used live by nothing (`lag_ms` is read by
  scans, labels and the lab only). `shadow.rs:24-35` uses the scan's white and black photo for
  ever, so sunset, a lamp, or the phone changing its own exposure turns the whole wall into
  shadow, or none of it.
- Planned: `catch-a-still-shadow` for the delay; `what-the-camera-should-see` for delay and
  exposure. Nobody covers **sunset** (the black photo going stale) or **what a difference is**:
  shadow, body, or only dark content. *Fix:* this task.

A person in the beam: what is it?.

For each cell of the picture (160 x 90 is enough), lumap can know: **E**, what the wall should
look like (shown at the moment the picture was taken), **B**, what the wall looks like with the
projector dark, and **O**, what the camera sees. This comes from `what-the-camera-should-see` (the
store of shown pictures, and the fit for the phone's exposure).

| | Brightness | Does the wall's own pattern show? | Does it follow the show? |
|---|---|---|---|
| **Empty wall** | O = E | yes | yes, at its place |
| **Shadow** | O = B: room light only | yes, faintly | no, it stays the same |
| **Body** | anything, also brighter than E | **no**, it is hidden | yes, but the *wrong* piece of the picture |
| **Dark content** | E is nearly B | yes | cannot be asked: **unknown**, never "nobody" |
| **Other light** (torch, headlights) | brighter than any projection could be | yes | no |

- **One camera beside the projector:** the body hides most of its own shadow. Use both, and accept
  17 cm of error for somebody 1 m off the wall.
- **A side camera:** shadow and body stand apart. Best case: which light is blocked, *and* how far
  from the wall.
- **No camera:** nothing can be known. lumap must not pretend. What still helps: **People walk
  here** (`somebody-is-in-the-light`).
- **White shirt:** in colour it may pass for the wall; its outline, its shadow and the person
  finder give it away. **Dark shirt:** looks like shadow; harmless for dimming, and the person
  finder tells them apart. Both were named as the trouble with this method in 2002 already ([Tan
  and
  Pausch](https://www.microsoft.com/en-us/research/uploads/prod/2016/12/Eliminating-the-Blinding-Light-from-Projectors.pdf)).
- **If more than 60 % of a camera's cells differ at once, it is the light or the camera, not
  people.** Judge nothing, keep the last state, fit the exposure again.

The plan: Shadow, body or only dark?.

**What:** Every difference on the wall gets a name: shadow, body, other light, or "cannot tell".
The empty room's picture ages with the evening.
**Why the user would notice:** Effects stop going mad at sunset or when a lamp is switched on.
**How:** pure `vision/what_is_it.rs` on 160 x 90 cells, using the table above.
1. Shadow: O within noise of B, E well above B, and the small pattern of the wall (cells minus
   their neighbourhood, from the scan's photos) still fits. Body: the pattern does not fit. Other
   light: O above the brightest the projector could make. Unknown: E less than 18 levels above B.
2. Join cells to shapes; a shadow and the body touching it, or lying on the line towards the
   projector, are one person.
3. **Ageing:** where no track stands and E is near B, or the fit is good, B moves towards what is
   seen, 10 minutes for most of the way; a lamp (over 60 % of cells change alike) is taken at once
   after one steady second. The scan's own files are never changed.
4. A shape that stays for 10 minutes and is no person becomes part of the room for this evening,
   and `look-before-you-move-the-scene` hears of it.
**Files:** new `vision/what_is_it.rs`; `vision/shadow.rs`; `session/vision.rs`; `session/room.rs:
shadow_mask`.
**Needs:** audit-people (not on the list: done or renamed) `every-camera-earns-its-say` (what was shown when, exposure).
`catch-a-still-shadow` (not on the list: done or renamed) is the first user.
**Risk and fallback:** Plain walls have no pattern to check: then shadow and body are told apart
by the person finder, or both count as "somebody". Somebody asleep in the beam for 10 minutes must
not become furniture: people never age in.
**Done when:** drawn tests: shirts of 5, 50 and 80 % brightness over a moving picture are called
body in 9 of 10 cells; three hours of sunset give no shadow; a lamp gives none after 2 s.
**Size:** medium. **Value** 5. **Sure** 4.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Paths (checked by grep 2026-12-22)

`crates/lumap-vision/src/shadow.rs`, `crates/lumap-session/src/vision.rs`, `crates/lumap-session/src/room.rs` exist. `what_is_it.rs` is new. Three tasks the text leans on are not on the list under those names: `what-the-camera-should-see`, `catch-a-still-shadow`, `every-camera-earns-its-say`. Find what they became (or what code they left) before starting; if the store of shown pictures and the exposure fit do not exist, this task cannot start and should say so in a note.

## UI/UX

- No new control. What a person notices: shadow games and room effects stop going wild at sunset or when a lamp is switched on, and a picture with dark parts is not taken for a person.
- "Cannot tell" must be visible where a person would otherwise think lumap is broken. On the camera's card (Rig) and on any effect that reads shadows, one line in plain words: "The picture is too dark here for the camera to tell a shadow from the picture." or "The light in the room changed: looking again..." (while it refits, at most a few seconds). An expert can see the share of cells in each state in the card's details.
- With no camera, nothing is claimed: an effect that needs shadows says "This needs a camera that sees the wall".
- Somebody asleep in the beam never becomes "part of the room": test it. A thing that does (a chair moved in) can be taken back: "lumap now treats the new thing by the door as furniture." *It is a person: undo*.
- No picture is saved or sent; the scan's own files are never changed (in the task). Say so in the guide.
- Live show: no message is drawn on the projector; the lines above are in the editor only.
- Guide: `docs/ambient/presence.md` and `docs/design/room-effects.md` (shadows). CHANGELOG under Fixed.

## Test that drives the real way in

The drawn tests in the task run through the session's vision worker with a fake camera (not by calling `what_is_it` with hand-made cells only): three hours of sunset give no shadow event at the effect; a lamp gives none after 2 s.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-shadow-body-or-only-dark.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
