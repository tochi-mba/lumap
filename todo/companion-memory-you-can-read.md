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

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-session/src/settings.rs`;
`crates/lumap-session/src/assistant_tools.rs` and `assistant_notes.rs` (the assistant's
notes that are to join the list); the companion's code is `crates/lumap-core/src/
companion/`; the card is **AI Companion** in the Interactive workspace's right rail
(`panels/inspectors.rs` about line 279, `panels/steps/companion_ui.rs`,
`companion_studio.rs`). `core/companion/memory.rs` does not exist yet.
`companion-knows-the-rooms-words` is no longer on the list (done or renamed).

Done looks like, added: the three tests in "Done when" go through the companion's real
entry (a sentence in, as typed on the card), not a direct call to a save function. More:
the file is plain text a person can open, and its place is said on the card; a fact about a
guest (spoken while a guest link is the speaker) is never saved; the 101st fact pushes out
the oldest unused one and says so; a UI test in `ui_tests/companion_tests.rs` opens the
list by its button, presses *Forget* on one line and *Forget everything*, and finds no
file after.

UI/UX:
- Where: the **AI Companion** card, a row *What it remembers (12)* that opens the list.
  Also by asking: "What do you know about me?".
- The list: one line a fact, in plain words, with when and why ("The cat's shelf is the top
  shelf. You said so on 3 December."), each with *Forget*. At the top: *Forget everything*,
  which asks once ("Forget all 12 things? This cannot be undone.") with *Forget them* and
  *Keep them*.
- Empty state: "Nothing yet. It remembers only when you say 'remember', rename something,
  or answer yes when it asks."
- When it saves, the wall and the card show a small bookmark and the words "Remembered",
  for 3 s. Never silently.
- *Share my notes with Claude* is a switch on the same list, off by default, with what it
  means under it: "When on, up to ten of these lines are sent to Claude with your
  question."
- An expert can open the file itself: *Show the file*.
- In a show: nothing is saved and the list is not on the wall.
- Phone remote: the list is not on guests' phones at all; the owner's full link may read
  it.
- Accessible: every *Forget* names its fact.
- Docs: `docs/interactive/companion.md`; CHANGELOG. Privacy: a reviewer who did not write
  it reads the change and its tests.

Written first on 2026-12-22 (not built or run, docs/plans/untested/companion-memory-you-can-read.md):
a folded, read-only list *What it remembers (n)* on the card, of the names and named spots the
show already holds (`companion/memory.rs` `place_names`, `companion_memory_ui.rs`).

Left, in this order:
1. The facts, their file and the three ways to save, joined to that list, with *Forget*,
   *Forget everything* and *Show the file*. It writes and deletes a person's file, so it is
   built, tested and reviewed by a second agent before it lands, never written first.
2. "What do you know about me?": a new `LocalIntent` with its words in `understand_parse.rs`, its
   answer in `companion_tell.rs`, and an arm in both matches of `companion/rights.rs`
   (`local_intent_right`: `DoesIt`; `local_intent_changes_room`: changes nothing). A guest's phone
   must not be given the owner's facts.
3. Local rules use the facts.
4. Sharing with Claude behind its switch, off by default (a saved setting: built, not written
   first).

Found while reading: the Co-Pilot's show notes are not sent to a companion run
(`assistant_companion.rs` sends `notes_file: None`), so today they are not the companion's
memory. By owner decision D10 they are the Co-Pilot's and stay in its drawer; join them only if
the owner asks for one list.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, crew4-companion-memory-you-can-read): Written 2026-12-22, not built or run: see docs/plans/untested/companion-memory-you-can-read.md
