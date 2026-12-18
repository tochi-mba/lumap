---
id: companion-memory-you-can-read
title: The companion's memory is a list you can read and rub out
status: open
priority: 3
area: companion
files: [crates/lumap-session/src/settings.rs, crates/lumap-session/src/assistant_tools.rs]
depends: []
added: 2026-12-15
---

The plan: A memory you can read.

**What.** It remembers names, likes and what things are called, in a list the owner can read and
rub out.
**Why the user would notice.** "Put it where it was yesterday" works, and it knows the cat's
shelf.
**How.** `core/companion/memory.rs`: short facts with a kind (*name*, *like*, *place*, *habit*),
when, and from which sentence. Kept beside the settings, not in the show, so it follows the
person; names of places stay with the show. It saves only on "remember", on a rename, or after a
yes ("Shall I remember that?"), and shows a small bookmark. Local rules use it first (nicknames
become places in 3); the ten most fitting facts go with a Claude run only if *Share my notes with
Claude* is on, off by default. Limit 100 facts. *What do you know about me?* opens the list: each
line with *Forget*, and *Forget everything*. Guests' words are never saved. Never sound, never
pictures, never who was in the room when.
**Files.** `core/companion/memory.rs`, `session/settings.rs`, `assistant_tools.rs` (its notes join
the list), the card.
**Needs.** `companion-knows-the-rooms-words`.
**Risk and fallback.** Something private is written down: the list, no silent saving, and it is
one plain file.
**Done when.** Tests: nothing saved without one of the three reasons; *Forget everything* leaves
no file; a request with sharing off holds no fact. Visible: the list. **Size** medium. **Value**
3. **Sure** 4.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
