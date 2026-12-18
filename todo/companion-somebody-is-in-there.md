---
id: companion-somebody-is-in-there
title: The companion looks at what happens, wakes when somebody comes and has moods that come from the room
status: open
priority: 2
area: companion
files: [crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-sources/src/companion/mod.rs]
depends: []
added: 2026-12-15
---

What is wrong: **It falls asleep for good, and moods stick.** Seen in code. Idle sleep sets Sleepy
(:158-168); a person coming in or a typed message only resets the clock; only a *Say* wakes it. A
*Say* with any mood but Speaking leaves that mood for ever.

The plan: Someone is in there.

**What.** Attention, moods and habits that come from the room.
**Why the user would notice.** They catch it looking at the new clock, nodding to the song,
yawning at midnight.
**How.** `core/companion/attention.rs` scores targets and holds each for 1 to 6 s: who is
speaking, a hand, a piece that just changed, a ball in a game, its own words, far away. When it
cannot see anyone it looks **out into the room**, since the camera faces the wall and people sit
beside it. Eyes jump, then rest; while listening they stay near you, while thinking they go up and
away; it never stares more than 4 s. Blinks come at uneven times instead of every 4.3 s. Mood is
two slow numbers, energy and cheer, fed by things lumap has: presence (`PresenceFlow`), hour (the
room clock), music loudness and beat (`hear_music`), being talked to, being hushed. They set sway,
blink, colour warmth and posture; they never write to the show. It wakes with a stretch when
presence says *Greeting* or it is spoken to, and sleeps with the room. A small jolt on a sudden
loud sound. Nods on the beat only when the beat is sure. One idle act every 40 to 90 s, never the
same twice running. *Calm* halves all of it.
**Files.** `core/companion/attention.rs`, `mood.rs`, `session/state/companion_runtime.rs`,
`sources/companion.rs`. Make both pure and shared, so Mote and new creatures can use them: Mote's
pose and mood are only ever set by hand today.
**Needs.** Nothing; better after `companion-knows-this-room`.
**Risk and fallback.** Restless light tires people: all movement under 2 % of the picture's height
when nobody talks, none while a film plays.
**Done when.** Tests with a simulated evening: never asleep when spoken to; blink gaps vary; it
looks at a changed piece within 0.5 s. Visible: put up a clock and it turns to look. **Size**
medium. **Value** 4. **Sure** 4.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
  - `docs/developers/companion.md` -- companion API/command/rights contract.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-companion-somebody-is-in-there.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
