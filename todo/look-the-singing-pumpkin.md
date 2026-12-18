---
id: look-the-singing-pumpkin
title: New look: The singing pumpkin, the round lamp sings along
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Pitch: The round lamp is a carved pumpkin, and it sings along.

The moment: It forgets the words, looks left and right, and hums.

How it works: A lit orange globe with ribs, and eyes, nose and mouth cut through to a candle
flickering inside. The mouth opens with the level of the sound and the eyebrows jump on the beat.
It closes its eyes on long loud passages. In silence it grins, and every half minute makes a face.
On a wide shelf there are three pumpkins of different sizes who take turns every four beats; on a
tall door they are stacked.

Settings: friendly to spooky (0 to 1, default 0.3, the dial); skin tint (default orange); flicker
speed (0.5 to 2, default 1); Move with the music (on).

Built from: `flicker` and `blackbody` in `nature.rs`, the relief part for the ribs, `env`,
`beat_hit` and the beat count.

Hard part: `env` is the whole song, not the voice, so the mouth flaps on drums. When bands are
known, follow the middle ones, where voices are; otherwise move the mouth half as much.

Done when: a test shows a shut mouth in silence and a wide one at full level; a render on a round
lamp is called a pumpkin by someone not told.

Cost: light. Skin and ribs are baked; only the face is drawn again.

Size: small. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
