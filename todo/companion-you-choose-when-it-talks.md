---
id: companion-you-choose-when-it-talks
title: You choose whether the companion talks by itself, only when asked, or never
status: open
priority: 2
area: companion
files: [crates/lumap-session/src/state/notify.rs, crates/lumap-core/src/companion/manners.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `set_companion_talk_policy` in `state/notify.rs` is called by tests only. The three choices and their words are in `companion/manners.rs`: "Only when I talk to it" (the start), "Now and then", "Never speaks". The value lives in the session and no saving was found.

**What a person meets.** The companion stays quiet unless spoken to and nothing on screen says that this can be changed.

**Done looks like.** A choice on the companion's card calls the setter, is kept for the next start, and is obeyed at once: *Never speaks* stops a sentence in the middle. A kittest picks each by its label and sees whether a due remark is spoken. A person's timer still rings.

**UI/UX.** *When it talks*, a combo box with that label and the three texts as they are. The phone's companion page shows the same choice, for the owner's link only. Hush ("Quiet until ...") goes on winning over it. Words are spoken or shown in its bubble as now; the choice itself is never on the wall.

**Owner decision.** The lead's rule of 2026-12-22 (a dead control goes now) does not reach this one: no control for it is on screen, so it is a thing to build. D3: M still mutes everything. D10: it is the companion, never the Co-Pilot.

## Docs & ADRs to update

- `docs/interactive/companion.md`, the card companion-turn-offline-words-and-voice.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
