---
id: widget-post-under-the-door
title: New widget: Post under the door, a notification arrives as feet and an envelope
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/live_input/notices.rs, crates/lumap-sources/src/banner/accent.rs, crates/lumap-core/src/rules/mod.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [room-effects-read-live-information]
added: 2026-12-15
---

Pitch: Light shows under a real door; when a notification comes, the shadow of two feet stops
behind it, an envelope slides through, and it stands on the shelf, sealed, until you ask.

The moment: Two feet, a pause, the envelope. People look at the door handle.

How it works: A soft strip of light sits along the bottom edge of the door and fades within a
hand's width. For each notification two dark gaps cross the strip, stop, and leave an envelope
that slides out, hops to the nearest ledge and stands there. Its colour is the app's colour. Past
eight they are tied in a bundle with a number on it. Opening one (phone remote, controller button,
or a hand in a camera zone) lifts the flap and shows the words large for twelve seconds. Second
thing: the light under the door is on only while lumap is really listening. No scan: pick the
door's surface by hand. No people needed. Music does nothing.

What a guest sees: Somebody is behind your door, and you have post.

Where the information comes from: Windows' own notification store, through the reader lumap
already has; also `/api/notify`, OSC and the phone remote, so a doorbell can send one. Nothing is
sent anywhere.

Private: This is the private version of the banner. Sealed, an envelope never shows the app's
name, the sender or a word (its colour hints at the app; *Plain envelopes* removes even that).
Never on the wall even when opened: anything that looks like a sign-in code (four to eight digits
beside "code"), and apps on a *Never open* list. Words stay in memory and are never written to a
file or the log.

Missing or stale: If the reader cannot run, the light under the door is out and the inspector says
why. An envelope nobody opened slides back under the door after *Keep for*.

Settings: *The door* (a surface); *Keep for* 1 to 24 hours, default 8; *Plain envelopes*, default
off; *Who may open* (phone, controller, hand), default phone.

Built from: `crates/lumap-sources/src/live_input/notices.rs` (`since`, `FeedState`), `app_colour`
in `crates/lumap-sources/src/banner/accent.rs`, the editor's one notification road (so quiet rules
still hold), `RuleTrigger::CameraZone` in `crates/lumap-core/src/rules/mod.rs`, a new
`room_fx/post.rs`.

Hard part: The foot of the door is often outside the picture or on a shiny floor. Any closed edge
works (a cupboard, a drawer, the side of the door), so let the user pick the edge, and default to
the lowest level edge that is sharp. Clearing an envelope when the notification is dismissed on
the PC depends on Windows removing its row: check that on the rig before promising it.

Done when: Tests show a sealed envelope's frame is the same whatever the words are; a message with
a code never reaches the open letter; nine notifications make a bundle marked 9.

Size: medium. Wow: 5

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-post-under-the-door.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
