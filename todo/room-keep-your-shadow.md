---
id: room-keep-your-shadow
title: New room effect: Keep your shadow, step away and it stays on the wall
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/shadow.rs, crates/lumap-vision/src/shadowplay.rs, crates/lumap-session/src/scan/sync.rs, crates/lumap-session/src/room.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---
Two looks of one thing: glow-in-the-dark paint that keeps every shadow and slowly forgets it, and
a ring of light that closes and takes one pose. Build the paint first, because it needs no timing.

Pitch: Strike a pose while a ring of light closes round you, step away, and your shadow stays on
the wall.

The moment: Walking away from it. Ten seconds later it scratches its head, turns sideways and goes
to stand with the others.

How it works: Pool on. A ring shrinks for 4 s, which tells everyone to hold still. The catcher
takes the shadows as the middle of the last second of masks, then leaves those shapes unlit in the
pool: real darkness in real light, as soft as a shadow. Later each one thins through sideways,
walks out and joins a line along the longest ledge at a fifth of the size. At the end of the night
everybody who posed is there. Up to 12 people in one pose. The delay: the ring ends, the light
holds for as long as the camera lags, and people hold a pose that little bit longer without being
asked. No camera: the tile says it needs one. Shapes stay in memory and are forgotten when lumap
closes, unless the user keeps them with the show.

Settings: Countdown (2 to 8 s, default 4); how many are kept (0 to 60, default 30); whether they
walk off (on); pool colour.

Built from: `crates/lumap-vision/src/shadow.rs`, `ShadowPlay` in
`crates/lumap-vision/src/shadowplay.rs`, the leaning ledges.

Hard part: The camera sees the person as well as the shadow, and a camera far from the projector
sees them side by side. Ask for one step from the wall, keep the biggest joined shape, and stop
looking for people while dark shapes are up, because they read as people.

Done when: The kept shape matches the mask it was fed to 95 % and stays when the mask empties
(tests). On the wall somebody goes back to take a photo with their own shadow.

Size: medium. Wow: 5.

Also asked for as "Leave Your Shadow" (patterns solids), to fold in:

Kind: scenery. Goes on: the whole projector (needs a camera).

Pitch: The wall is glow-in-the-dark paint: it charges with light, goes dark, and your shadow is
still standing there after you have walked away.

The moment: You step aside and your own outline stays on the wall, then fades over a minute.

How it works: The wall fades up to white, says "hold still" with a closing ring, the camera takes
the picture, and the light fades down. Everywhere the light landed now glows green and dies away;
where a body blocked it stays dark. New poses lie over old, weaker ones, so a party fills the wall
with ghosts. Comparing the camera's picture with the scan's own white photo says which spots were
not lit, which is the easiest case there is for finding a shadow. No camera: it charges from a
phone torch or the controller's pointer, so you can write on it. No people: the shadows of the
room's own furniture are what remains.

Hard part: The phone may show the pose a second late, and the camera sees the body beside its
shadow. Hold the white until the camera has shown it, and ask people to stand close to the wall;
any spot that does not look like lit wall counts as shadow, so body and shadow join into one
shape.

Safety: one slow charge (half a second up, half a second down), never closer than 8 s apart.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-room-keep-your-shadow.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/keep-shadow at c563f54b in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example keep_shadow_sheet, features test-sandbox), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Python look scored 4.3 of 5, lamps/party/nobody scenes never seen.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
