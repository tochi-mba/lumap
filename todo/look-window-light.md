---
id: look-window-light
title: New look: The window that isn't there, sunlight with leaf shadows, or the real daylight of another town
status: open
priority: 1
area: library
files: [crates/lumap-core/src/sun.rs, crates/lumap-sources/src/generator/canvas.rs, crates/lumap-sources/src/generator/nature.rs, crates/lumap-sources/src/widget/mod.rs, crates/lumap-sources/src/widget/weather.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Found by three brainstormers. It is only light on a wall, as a real window's is, so it holds from
every seat. Ship it first with made-up leaves and the hour. The setting Light from (a town, its
real sun, cloud and wind) is the second step, and needs the internet box ticked for the cloud.

Pitch: Light from a window falls across the wall, with leaves moving in it, and the room has no
window there.

The moment: People turn round to look for it. Then a cat jumps up on the sill, in shadow.

How it works: A soft slanted patch of four panes is laid on the wall exactly as a real window
would cast it. It follows the hour: low, pink and stretched at dawn, short and white at noon, long
and orange before sunset. After dark it is faint street light through branches, and every minute
or so a car passes outside: two bright patches sweep across and are gone. Branch shadows stir all
the time. Light on a matte wall is the same from every seat, so nothing gives it away. With music
the branches sway with the bass and a car passes on a beat; with none it lives by itself.

Settings: time of day (follow the clock, or held anywhere from dawn to night; default follow, the
dial); window tint (default from the hour); how windy (through speed, 0.3 to 3, default 1); Move
with the music (off).

Built from: the hour part with `sun_times` in `crates/lumap-core/src/sun.rs`, one `Lattice` for
the leaves, the shafts in `architectural.rs`. Laid on several surfaces with "Share one picture"
(`Surface::source_quad`) the patch falls across wall and door as one.

Hard part: it dies if the edge is crisp or the colour is wrong. Blur grows with distance from the
sill end, and the shadows between the panes need a little light in them, next to the bright parts,
or they look cut out. Compare it with a photo of a real one.

Done when: with the clock held at 07:00, 13:00, 18:00 and 23:00 the patch's slant and colour match
the sun's side and height; a test shows it fades to black inside the surface at every hour.

Cost: medium. One mask and one noise lookup in the third of the picture that is lit; the rest is
black and skipped.

Size: medium. Wow: 5.

Also asked for as "Daylight from somewhere else" (widgets), to fold in:

Pitch: A patch of window light lies on your wall with leaf shadows moving in it, and it is the
real daylight of another town, right now.

The moment: It is eleven at night here, and there is morning sun on the wall. "That's my sister's
kitchen. She's just up."

How it works: The patch is a window of six panes thrown slantwise, as sun through glass would
fall. It slides, stretches and changes colour with the sun's true height and direction there: long
and orange at dawn, small and white at noon, a cool dim patch at night with its strength from the
real moon. Cloud there softens the bars until the patch is only a glow. Wind there stirs the
leaves. Rain there runs down the panes as thin shadows. The local time is cut out of one pane as
if it were lettering on the glass. Second thing: the patch breaks over a real door frame or
picture, as light would. No scan: any flat wall. No people or music needed.

What a guest sees: Sun on a wall at midnight.

Where the information comes from: The sun's place is worked out on the computer. Open-Meteo gives
the town's position, its time zone offset (`timezone=auto`), `cloud_cover`, `precipitation` and
`wind_speed_10m`. Without the internet, type latitude, longitude and the hours from UTC, and it
draws a clear day there.

Private: Where someone you love lives. The town's name is off the wall unless *Show the name* is
on, coordinates never are, and only the town you typed is sent (round the coordinates to one
decimal, about 11 km: sunlight needs no more).

Missing or stale: Weather older than three hours fades to a plain clear-sky patch with leaves that
do not move, so still leaves mean "weather not known". The time stays right, since it is computed.

Hard part: It must read as light, not as a picture of light. No outline, edges 20 to 40 pixels
soft, at most about an eighth of the picture lit, and never near the frame of the projection. The
clock must follow that town's summer time: ask for the offset again each day.

Also asked for as "Somewhere Sunny" (patterns solids), to fold in:

Kind: scenery. Goes on: one surface or the whole projector.

Pitch: At eleven at night a patch of morning sun lies across your wall, cut into panes by a window
that is not there, because it is morning in Auckland and that is the real sun of that minute.

The moment: "Where is that light coming from?" Then you read the little word Auckland, and an hour
later the patch has crept on to the door.

How it works: An imaginary window stands opposite the wall. The sun's height and direction in the
chosen city are worked out from the date and time, and the window's light is thrown along that
direction: steep and short at noon, long and orange near sunset. The edges are as soft as real
sunlight gets after three metres (about 3 cm), which also hides a soft projector. Leaves outside
sway across it, and every few minutes a bird lands on the window bar and leaves. "Whoever has the
sun" follows the daylight round the world all night. If the Weather widget is allowed online,
cloud there dulls the patch here; if not, the sky is clear. No scan, music or people needed. With
a scan the patch steps where it crosses a nearer thing.

Hard part: Real sun angles often miss the wall. Turn the imaginary window to face within 60
degrees of the sun and keep the patch's middle inside the surface; only its slant, length, colour
and slow travel need to be true.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-window-light.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
