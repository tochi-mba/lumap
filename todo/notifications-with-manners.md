---
id: notifications-with-manners
title: Choose what each app may put on the wall, and see what was missed
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/notify.rs, crates/lumap-sources/src/live_input/notices.rs, crates/lumap-session/src/settings.rs]
depends: [night-gate-and-quiet-hours]
added: 2026-12-15
---

Today a login code or a private message goes on the wall in full, for every app.

What is wrong: **Private words go on the wall with no choice by app. Seen in code.**
- `notify.rs` keeps the words of the computer's notifications off the status line and the phone,
  which is careful, but puts them on the wall in full for every app: messages, login codes. There
  is no list of apps and no "name only". What comes during a blackout or a show is dropped from
  the wall with no list of what was missed. Windows' own Do not disturb is not looked at (nothing
  in `live_input/notices.rs`).

The plan: Notifications with manners.

**What:** Choose what each app may put on the wall, and see what was missed.
**Why the user would notice:** Friends are round and no private message crosses the wall.
**How:** The first time an app sends one, it joins a list: *Words*, *Just the name*, *Not on the
wall*. New apps start at *Just the name*. Short codes (4 to 8 digits near words like "code") are
never drawn. One *Friends are here* switch drops everything to the name. What came in a show, a
blackout or quiet hours is counted and kept in memory only, and shown once on the editor: "3 while
the show ran". Keep the app list in the settings, never any words.
**Files:** `session/state/notify.rs` (`NoticeGate::judge` already is the one place);
`session/settings.rs`; the notifications inspector.
**Needs:** `night-gate-and-quiet-hours` for quiet hours.
**Risk and fallback:** People who want the words set them once per app; the card says so on the
first one.
**Done when:** Tests of the gate for each choice and of codes; a test that no words reach the
settings file. Visible: the list, with the apps seen.
**Size:** small. **Value:** 4. **Sure:** 5.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-notifications-with-manners.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
