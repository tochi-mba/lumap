---
id: companion-knows-the-rooms-words
title: The companion understands everyday requests by itself: free, offline and at once
status: open
priority: 1
area: companion
files: [crates/lumap-session/src/assistant_anthropic.rs, crates/lumap-app/src/editor/copilot.rs, crates/lumap-session/src/state/companion_tell.rs, crates/lumap-session/src/state/ambient_ask.rs]
depends: []
added: 2026-12-15
---
What is wrong: **The key and the internet fail late, and out loud.** Seen in code. The key comes
only from an environment variable (`assistant_anthropic.rs:69-78`); Settings has no place for it.
`copilot_ready` is just the Enabled switch, which is on by default (`copilot.rs:56`,
`settings.rs:218`), so a new user reads "The Co-Pilot will answer", and then the wall says "I
could not do that: ANTHROPIC_API_KEY is not set: set it in the environment lumap starts from".
*Fix:* this task and `companion-light-mind-for-small-talk`.

The plan: Knows your room's words without the internet.

**What.** lumap understands everyday requests itself: free, offline, at once. Only the rest goes
to Claude, and only if the owner set that up.
**Why the user would notice.** It works the first time, with no key and no account, and "take the
clock down" happens in a blink.
**How.** `core/companion/understand.rs`: `understand(text, &AmbientListing, &TalkContext) ->
Understood { Do(Intent), Ask(Unclear), NotMine }`.
- *Verbs*: put/show/add, take down/remove, move, swap, hide/show the room, brighter/dimmer,
  quiet/wake up, come here, go to, look at me, undo, undo all that, timer, what time is it, what
  can you do, stop.
- *Things and places* come from the listing that exists: build an `AmbientRequest` and call
  `AmbientListing::resolve`. Do not write a second resolver.
- *Strict rule*: every word that carries meaning must be used. "Put a globe on the shelf" is ours.
  "Put a globe on the shelf like in that film" has words left over, so it is `NotMine`. Better to
  pass than to do half.
- *Context* for two minutes: the last thing, the last place, the open question and its candidates.
  So "the left one", "yes", "no, the other one", "move it up", "that" and "put it back" work.
- *Small slips*: allow one wrong letter in words of five or more, only when one word of the
  listing fits.

Answers are short templates, several for each. `NotMine` with no helper says what it can do, with
two examples made from this room ("Try: put a globe on the shelf."), never an error. A hidden list
in the tests holds 200 real sentences and what each must do, including 50 it must refuse.
**Files.** `core/companion/understand.rs` with tests, `session/state/companion_tell.rs` (local
first in `choose`), `ambient_ask.rs`.
**Needs.** Nothing.
**Risk and fallback.** A wrong guess: the strict rule, one undo step, and the bubble says what it
did with *Undo* beside it. Words it fails on are kept on this computer only, so the owner can send
them if asked.
**Done when.** Tests: the 200 sentences; a question then "the left one" does the right thing; no
network call is made for a local request. Visible: with the cable out, "put a clock by the door"
works. **Size** medium. **Value** 5. **Sure** 4.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.
