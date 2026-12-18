---
id: somebody-not-something
title: Zones and presence react to people, not to curtains or the picture on the wall
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/vision.rs, crates/lumap-core/src/presence.rs, crates/lumap-core/src/cammap.rs, crates/lumap-session/src/state/companion_runtime.rs, installer/fetch-models.ps1]
depends: []
added: 2026-12-15
---

The plan: Somebody, not something.

**What:** Zones and presence react to people, not to curtains, cats' tails or the picture on the
wall.
**Why the user would notice:** It knows you are still there while you read. It greets once, when
you come in.
**How:** When `what-the-camera-should-see` finds something, and at least every 5 s while the room
is awake, run YOLOX-Nano on the picture, twice a second at most. Keep boxes marked *person*. Match
them from look to look by overlap and give them numbers that mean nothing outside this visit: no
face, no height, no clothes, nothing kept. A person is *in a zone* when the bottom middle of the
box is inside it. Events: *came in*, *still here*, *left*, *how many*. Still here needs no
movement: a person counts for 2 minutes after the last sighting. *How many* becomes a value with
an address (`/people/count`), so looks and automations can use it: more people, more fish. The
companion's "a person came" uses this instead of a hand or a bright dot.
**Files:** new `vision/people.rs`; `session/vision.rs`; `core/presence.rs`; `core/cammap.rs`;
`session/state/companion_runtime.rs`; `installer/fetch-models.ps1` (one pinned model, about 3.5
MB); `models/NOTICE.txt`.
**Needs:** `what-the-camera-should-see`, and a trial of the model in `tract`: does it load, how
long on the laptop, and does it see people by the light of a projector?
**Risk and fallback:** It may miss people in near darkness. Movement from
`what-the-camera-should-see` keeps the last word for waking; the model only prevents *empty*. If
it takes more than 150 ms, once every 2 s is enough.
**Done when:** Tests: drawn boxes give one *came in* and one *left* a visit; a still person keeps
the zone for 2 minutes; the model finds the person in a test picture whose licence allows it.
Visible: "1 person" on the card.
**Size:** medium. **Value:** 4. **Sure:** 3.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on.
Read from the code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-somebody-not-something.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
