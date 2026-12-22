---
id: docs-rewrite-ambient-interactive-pages
title: Rewrite the Ambient and Interactive pages as tasks: the room between shows, automations, the phone remote, companion and games for users
status: open
priority: 3
area: docs
files: [docs/ambient/room-switch.md, docs/ambient/automations.md, docs/ambient/presence.md, docs/developers/companion.md, docs/rig/controllers.md, docs/developers/game-kit.md, docs/interactive/phone-remote.md]
depends: [docs-screenshots-five-workspaces]
added: 2026-12-14
---
From the docs review of 2026-12-14. One of four rewrite tasks (Rig, Design, Ambient and
Interactive, Perform). `docs-manual-split-by-workspace` has moved the text onto pages; this
makes those pages easy to follow, to `docs/STYLE.md`.

What is wrong with the text today:
- `docs/ambient.md` is one page of about 4,300 words. It is the feature a home user is most
  likely to want (a room that looks good when nothing is running) and the hardest to get into.
- The phone remote (in `docs/manual.md`) has a good table of who each link is for, then one
  long paragraph, "The page.", that explains the live connection, reconnecting, slider send
  rates and the five tabs together, and ends with the HTTP API, which is for programmers.
- `docs/companion.md`, `docs/controllers.md` and `docs/game-dev-kit.md` are written for the
  person building on lumap. The person who only wants to switch the companion on, hand a
  guest the game pad link or play Room Breaker has no page.
- `docs/automations.md` lists triggers, conditions and actions but gives no worked recipe.
- "Keep the room running" and "Power and energy saver" are sub-headings of other sections in
  the manual.

For each page under Ambient (The room switch; Atmospheres; Pieces; Zones; Day parts; Sound;
Room lamp; Automations; Presence and the manual override; Keep the room running after a
restart; Power and energy saver) and under Interactive (Phone remote; AI Companion; Game Mode
and Room Breaker; Zones and gestures; Co-Pilot; Audience view):
1. The how-to template: what you will have, "Before you start", numbered steps of one action,
   "You should see" with a named shot, "If it goes wrong".
2. Start Ambient with a five-minute "Make the room look good when nothing is on": switch it
   on, pick an atmosphere, set when it comes on. Everything else hangs off that page.
3. Automations: keep the reference lists, and add three recipes written as steps, each a
   thing people want: "Flash the wall when the doorbell rings", "Dim the room at sunset",
   "Wake the room when someone walks in". Each names the blueprint to start from.
4. Phone remote: "Put the remote on your phone" (three steps and the QR picture), "Give
   someone a link that can only do X" (the roles table), "It will not connect" (network,
   VPN, firewall, the Remote network picker, the PIN), then one short section per tab with a
   picture of that tab on a phone. What plain HTTP cannot do on a phone (screen wake, hold to
   talk) is a Note, kept in step with `remote-secure-context-wake-voice`.
5. User pages for the companion, the game and controllers: switch it on, choose where it may
   go, what the guest sees. Everything about endpoints, SDKs, report formats and `stage.json`
   moves to the Developers area (`docs-developers-area`) with a link each way.
6. Keep the room running: steps, then a table "After a restart, what happens and when" (the
   show goes live, each projector finds its display, the camera when it answers, the
   watchdog), from the bullets the manual has.
7. Mark what only shows with *Show technical details* on (the one switch quiet-screen-until-you-ask puts in place of Starter/Studio; until it lands, that is Studio mode).

Done looks like:
- No user page in these two sections names an endpoint, an SDK file or a crate.
- `ambient.md` is at least six pages, none over about 1,200 words.
- The three automation recipes were built once in the app as written and work (say so in the
  PR).
- Each page fits the template and has at least one picture.

Note (2026-12-15, doc-links): 2026-12-15, every Ambient and Interactive page read in full. More faults: room-lamp.md leaves out the whole Controller Lamp card (docs-links-1-explain-every-name writes it); notifications.md has OKLab and k-means; presence.md 'debounced and has hysteresis'; automations.md repeats itself at the end and says 'wall notice' where the app says 'Wall toast'; room-switch.md lacks the drift watch that What's new 0.14 links it for; interactive/companion.md is one sentence of about 100 words in jargon and never says what the companion is for; zones-and-gestures.md says everything twice, points at 'the hand models above' that are not there and says 'on another step'; co-pilot.md says 'Map canvas'; game-mode.md says 'through the stage's one owner'; phone-remote.md ends in an HTTP API that belongs to the developers.

Added 2026-12-22 (to-do review).

Checked: `docs-manual-split-by-workspace`, `docs-style-guide-glossary` and the `docs-links-*`
tasks named here are no longer on the list; the pages they made are in `docs/ambient/` and `docs/interactive/`. A page
is changed in its Markdown, then `cargo xtask docs` rebuilds `site/`, and both are committed.

UI/UX: the reader is the person here, often in a hurry and not a computer person. Every
label in bold is the exact label in the app (grep it in `crates/lumap-app/src/editor/panels/`
before writing it), every step is one action, and every "If it goes wrong" ends in a next
step. No app text changes in this task; a wrong word found in the app becomes its own to-do.

Split when taken (one change per group of pages, so each can be read by a reviewer):
1. Ambient: "Make the room look good when nothing is on", the room switch, atmospheres,
   pieces, day parts.
2. Ambient: automations with the three recipes, presence, after a restart, power.
3. Interactive: the phone remote (and its HTTP part moved to Developers).
4. Interactive: companion, Game Mode, zones and gestures, Co-Pilot, audience view.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
  - `docs/ambient/automations.md` -- already named in task; update behavior and examples to match final code.
  - `docs/ambient/presence.md` -- already named in task; update behavior and examples to match final code.
  - `docs/developers/companion.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/controllers.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C9: Starter/Studio is replaced by one switch, Show technical details (quiet-screen-until-you-ask); the 'Studio only' line now says so. Names follow D10 ('Co-Pilot', 'companion', 'Wall apps', 'Room' is the physical room) and D1 ('Beam dimming').
