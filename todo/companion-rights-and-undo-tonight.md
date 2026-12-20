---
id: companion-rights-and-undo-tonight
title: What the companion may do, what it asks first, and one button that undoes everything it did tonight
status: open
priority: 2
area: companion
files: [crates/lumap-core/src/command/mod.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-core/src/undo.rs, crates/lumap-session/src/assistant_companion.rs, crates/lumap-control/src/web/roles.rs]
depends: []
added: 2026-12-15
---
One table of rights for every way in. todo/one-door-for-assistants.md needs the same table for
outside assistants: whichever is built first makes it, the other uses it.

What is wrong: **It can hardly be itself.** Seen in code. Of the helper's commands only
`SetCompanionEnabled` is about the companion. "Be quiet", "go to the door", "smile" have no
command in its instructions, and the general one (`SetParam /companion/...`) needs an approval
card.

What is wrong: **Undo reaches one message back.** Seen in code. The list of what the helper did is
cleared at each run (`assistant.rs:374`). "Undo everything it did tonight" does not exist. *Fix:*
this task.

The plan: What it may do, what it asks, and undo tonight.

**What.** Clear rights, commands of its own, and one button that takes back everything it did.
**Why the user would notice.** They can let friends talk to it without worry.
**How.** Three groups in `core/companion/rights.rs`, one table used by every road in:
- *Does it*: ambient pieces, brightness, itself (move, mood, look, quiet, card, page), timers,
  sound level down.
- *Says it, waits for a yes* (typed, spoken, or tapped): saving, deleting, starting or stopping a
  show, moving a surface, sound much louder, a light on a person, anything that costs over a cent.
- *Never*: the scan and camera settings, sharing or network settings, files, keys, its own rights.

Add bus commands `CompanionMove`, `CompanionMood`, `CompanionLookAt`, `CompanionQuiet`,
`CompanionCard`. Add `Actor::Companion` with who asked. Mark its undo steps with the evening they
belong to. *Undo what it did tonight* lists them in words ("Put the globe on the shelf, 21:14,
asked from a phone") and reverses them newest first; a piece the owner changed afterwards is left
alone and named. Guests' phones may ask for the first group only, at most one change in 20 s each.
**Files.** `core/companion/rights.rs`, `core/command/mod.rs`, `session/state/command_bus.rs`,
`core/undo.rs`, `session/assistant_companion.rs`, `control/web/roles.rs`.
**Needs.** Nothing.
**Risk and fallback.** Undo past the owner's own work: never by rolling back, only by making the
opposite change.
**Done when.** Tests: every command is in exactly one group, or the build fails; undo tonight
restores the scene and keeps the owner's own edit made in between. Visible: the list, with a tick
beside each line. **Size** medium. **Value** 4. **Sure** 4.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
  - `docs/interactive/co-pilot.md` -- Co-Pilot permissions, actions, and approvals.
  - `docs/developers/companion.md` -- companion API/command/rights contract.
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-companion-rights-and-undo-tonight.md -- document permission/privacy tier boundaries, external helper / secret handling, and local-only/SSRF invariants.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-20, claude/lumap-todos-1f7576): lumap-todos: the table, the five commands, Undo tonight and its list are built and tested, and docs plus ADR 0007 are written. Not met: nothing in production builds Actor::Companion, so the Never and AsksFirst refusals never run in the app; companion_command_right (HTTP /api/companion) and local_intent_right (offline phrases) have no callers; the guest limit of one change per 20 s is not enforced (GuestChangeGate in roles.rs is unused, RemoteCommand::CompanionTell carries no guest identity); estimated_cost_cents is always 0 (command_bus_tonight.rs:245) so 'over a cent asks first' never fires; a Never command in a Claude run only gets an approval card.
