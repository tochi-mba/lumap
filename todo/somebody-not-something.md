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

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Paths (checked by grep 2026-12-22)

`crates/lumap-core/src/presence.rs`, `crates/lumap-core/src/cammap.rs`, `crates/lumap-session/src/vision.rs`, `crates/lumap-session/src/state/companion_runtime.rs`, `models/NOTICE.txt` exist. `vision/people.rs` is new. `installer/fetch-models.ps1` exists. `/people/count` is not found by grep: new. `what-the-camera-should-see` is not on the list under that name: find what it became. The trial of the model is model-trial (on the list); `depends:` is empty, so check that one is done first.

## UI/UX

- Where: Ambient, the presence card ("Wake on camera motion" is its switch today, `crates/lumap-app/src/editor/panels/steps/ambient/presence.rs`), and Interactive's zones. One line on the card: "1 person" / "Nobody" / "2 people", and when it cannot tell: "Too dark to be sure: going by movement."
- Privacy in plain words, on the card, before it is on: "lumap looks for the shape of a person. It does not know who anybody is, keeps no picture and sends nothing." This must be true: test that nothing is written and nothing leaves.
- The model is a file. Without it: "Counting people needs a small file (3.5 MB) that is not here." with what to do (the installer brings it; say where it goes), and presence falls back to movement with no error.
- For an expert: `/people/count` as a readable value (and in `docs/reference/osc.md`), usable in rules ("when more than 3 people") and by looks.
- The likely mistake is a wrong count (a coat on a chair): the count never triggers anything by itself that is hard to take back; "greets once" must not greet a coat every 2 minutes (test: a still box that is not a person gives no came-in).
- Slow laptop: it looks less often by itself and says nothing; the wall's frame rate comes first.
- Live show: counting goes on; nothing about it is drawn on the projector.
- Phone remote: nothing.
- Guide: `docs/ambient/presence.md`, `docs/interactive/zones-and-gestures.md`. `docs/terms.json`. CHANGELOG under Added. Licence of the model in `models/NOTICE.txt`.

## Test that drives the real way in

Drawn boxes go in through the session's vision worker with a fake camera (not straight into `people.rs`), and the test reads the presence events and the address; a UI test reads "1 person" on the card.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-somebody-not-something.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D9 (which models may ship, under which licences, and whether a helper program outside the no-unsafe rule may ship; all must be free to use and ship).
