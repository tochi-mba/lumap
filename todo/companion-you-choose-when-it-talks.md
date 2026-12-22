---
id: companion-you-choose-when-it-talks
title: You choose whether the companion talks by itself, only when asked, or never
status: open
priority: 2
area: companion
files: [crates/lumap-session/src/settings.rs, crates/lumap-session/src/state/control.rs, crates/lumap-session/src/state/notify.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**Written 2026-12-22, not built or run** (docs/plans/untested/companion-you-choose-when-it-talks.md): *When it talks* on the companion's card, a combo box that calls `set_companion_talk_policy` and is obeyed at once, and the first thing the companion says by itself: with *Now and then*, "Your timer is done." when a wall note's timer ends. Before that nothing but tests called `companion_speak_first`, so *Now and then* would have changed nothing. The timer rings whatever is chosen.

**What is left.**

1. The choice is kept for the next start. It lives in the session, so it goes back to *Only when I talk to it* when lumap closes. A line in the settings file, read at the start. This is saving, so it is never written first: build and test it.
2. The choice is kept when another show is opened. Each show is a new `Editor` with manners of its own; `adopt_services` in `state/control.rs` should carry the choice over, or whoever picked *Never speaks* hears it again. A show with a note whose timer ended while lumap was closed rings when it opens; once the choice is kept (here and in 1), the companion would also say "Your timer is done." of that old timer, so leave out timers that ended before the show was opened.
3. The phone's companion page shows the same choice, for the owner's link only. `/api/companion` already says it (`manners.talk_policy`); a way to set it is a new right for a link, so it is built and reviewed, never written first.
4. The hover text and the guide say that the choice holds until another show is opened or lumap closes. Change both when 1 and 2 are done.
5. A wall note does not say who set it, so a timer set by a program (`/api/pins`, `/api/companion/tell`) is spoken of like a person's: fixed words, at most twice an hour, and only after a person picked *Now and then*. If a note ever keeps who set it, speak only of a person's (D12).

**UI/UX.** The three texts stay as they are. Hush ("Quiet until ...") goes on winning over the choice. The choice itself is never on the wall.

**Owner decision.** D3: M still mutes everything. D10: it is the companion, never the Co-Pilot.

## Docs & ADRs to update

- `docs/interactive/companion.md`, the card companion-turn-offline-words-and-voice.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, crew4-companion-you-choose-when-it-talks): Written 2026-12-22, not built or run: see docs/plans/untested/companion-you-choose-when-it-talks.md
