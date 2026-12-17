---
id: companion-answers-at-once
title: The companion reacts in a tenth of a second and shows honestly that it is working
status: open
priority: 1
area: companion
files: [crates/lumap-session/src/state/companion_runtime.rs, crates/lumap-session/src/assistant_anthropic.rs, crates/lumap-session/src/assistant_loop.rs, crates/lumap-session/src/state/companion_tell.rs, crates/lumap-session/src/assistant_companion.rs, crates/lumap-app/src/editor/copilot.rs, crates/lumap-sources/src/companion/mod.rs]
depends: []
added: 2026-12-15
---
What is wrong: **Nothing happens on the wall while it thinks.** Seen in code. lumap itself never
sets Listening, Thinking, Happy or Alert: the only writers of the mood are *Say*, the end of
*Say*, idle sleep and whoever sets it by hand (`companion.rs:450,496,508`,
`companion_runtime.rs:144,166`). `tell_companion` changes the status line and nothing on the wall.
The run then uses the biggest everyday model at High effort with up to 64,000 tokens an answer, up
to 16 turns and the whole show-making checklist in front (`assistant_anthropic.rs:21,25`,
`assistant_loop.rs:121`, `assistant.rs:385` `effort: None`). The words stream in
(`assistant.streaming`) and are shown only in the drawer. The voice adds its own delay: 1.6 to 3.9
s to start, measured three times here with the computer busy. *Fix:* `companion-one-safe-voice`
and this task and `companion-knows-the-rooms-words` and `companion-light-mind-for-small-talk`.

The plan: It answers at once.

**What.** A reaction on the wall in the first tenth of a second, and an honest, living wait.
**Why the user would notice.** Today they type and wonder whether it worked.
**How.** A small state in `core/companion/turn.rs`, pure and tested with a clock: `Idle`,
`Listening`, `Heard`, `Thinking(since)`, `Doing(what)`, `Speaking`, `AskedYou(until)`. The state
sets the face; a mood set by hand sits under it and comes back after. *Heard*: a small nod and
eyes to the speaker, the same frame. *Thinking*: eyes up and away, slow sway, three small dots in
the face's own light, no spinner. After 2.5 s one short spoken line, never the same twice ("Let me
look."). After 6 s what it is doing, from the real step ("Trying the shelf."). After 20 s: "This
is slow. Say stop, or wait." *Doing*: it looks at the place on the wall it is changing. Feed
`assistant.streaming` to the bubble and, sentence by sentence, to the voice, so talking starts
after the first full stop instead of the last. Waiting for an approval: Alert, and the bubble
names the question.
**Files.** `core/companion/turn.rs`, `session/state/companion_tell.rs`, `companion_runtime.rs`,
`session/assistant_companion.rs`, `app/editor/copilot.rs`, `sources/companion.rs`.
**Needs.** Better with `companion-one-safe-voice`.
**Risk and fallback.** Fillers can make it seem slow-witted: at most one a turn, none for local
requests, none when muted.
**Done when.** Tests: telling it something changes the drawn state on the next tick; the state
always returns to Idle after success, failure and stop; no filler before 2.5 s. Visible: a nod as
Enter is pressed. **Size** medium. **Value** 5. **Sure** 5.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.
