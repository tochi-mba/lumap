---
id: companion-shh
title: Shh: the companion is hushed in one word, one tap or one gesture, and has good manners
status: open
priority: 1
area: companion
files: [crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-session/src/state/notify.rs]
depends: [companion-one-safe-voice]
added: 2026-12-15
---
The plan: Shh, and good manners.

**What.** Easy to hush in every way there is, and rules that keep it from becoming a pest.
**Why the user would notice.** It never spoils a film or wakes anyone.
**How.** *Hush* stops the voice at once and keeps it silent for an hour or until called: typed or
spoken "shh", "quiet", "not now"; the card; the phone; a controller button; an open hand held up
for a second when hands are followed. It answers with a nod, not with words. *Go away* hides it
until called. It may speak first only for a thing the owner asked for (a timer, a doorbell notice
chosen for it), never while a song from the show or a game runs, never at night, at most twice an
hour; two hushes in a row halve that for the week. Otherwise it may only *look*. Choice of three
on the card: *Only when I talk to it* (default), *Now and then*, *Never speaks*. Night comes from
the one gate of `night-gate-and-quiet-hours`, not a second one. With several people it
answers in the order asked, says the name a phone gave if it has one, and takes a second person's
contrary wish as a question, not an order.
**Files.** `core/companion/manners.rs`, `session/state/companion_runtime.rs`, `notify.rs`,
`rules`, the card and the phone page.
**Needs.** `companion-one-safe-voice` for the instant stop.
**Risk and fallback.** Hushed and forgotten: a small closed-mouth face and "Quiet until 22:10" on
the card.
**Done when.** Tests: hush within one tick from each road; no first words in night, show or game;
the limit holds over a simulated week. Visible: "shh", and the sentence stops in the middle.
**Size** small. **Value** 5. **Sure** 5.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.
