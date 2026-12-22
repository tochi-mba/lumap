---
updated: 2026-12-22
related: [companion.md, ../developers/mcp.md]
---
# Co-Pilot

Ask Claude to change the show, and approve each change.

**Lumap Co-Pilot.** *Menu > Lumap Co-Pilot* opens a drawer where Claude reads the show and
changes it through the same commands as the editor (the `model` in the assistant settings, `claude-opus-5-5` by default).

You need an **API key** from Anthropic, the company that makes Claude. An **API** is the door through
which one program asks another to do something; the key is your password for that door, and what the
Co-Pilot uses is charged to the account the key belongs to. Enter it under *Menu ▸ Settings… >
Companion / AI* in *Claude key* (saved in your computer's password store, with *Test* and *Forget*),
or put it in the `ANTHROPIC_API_KEY` environment variable before you start lumap, and never in a show file.
Until there is a key, the drawer says so, with *Get a Claude key* (the page where Anthropic makes
them) and *Open Settings*.

The answer streams in as it is written, and the next question remembers it: ask "make the logo blue",
then "a bit darker". *New chat* forgets the questions and answers so far; changes to the show stay.
Closing lumap forgets them too. Only the newest part of a long chat is sent, so it stays cheap.

When a question fails, the drawer says why in plain words (no key, a key Claude did not accept, no
internet, Claude is busy) and *Try again* asks it again. An answer that stopped at the longest
length allowed says so; ask "go on" for the rest.

Every change is tried first without touching the show: its card lists what would change
(`surfaces[logo].opacity: 1 -> 0.25`) and draws the touched surfaces as a translucent ghost
over the projector (and in place on the Map canvas and the Stage view), and nothing happens until you press **Approve** (or **Deny**). Read-only
looks can skip the card (*Settings > Auto-approve read-only Co-Pilot steps*). An approved step waits while you are
dragging or typing, is listed in the Lab activity as `Co-Pilot` with the ring pointing at the
control, and is refused by the show-mode rules like any other command. **Undo Co-Pilot
changes** takes back only what the Co-Pilot changed: an edit you made since stays. The same
loop runs from a terminal: `lumap assistant chat "dim the logo" --project show.lumap.toml`
(or `fix-scan`) prints each change and asks `y/N` (`--yes` approves all, `--read-only` only
looks, `--model` picks the model), then saves the show.
*Design from prompt* picks looks from the words of the prompt (themes such as ocean, ember,
winter, neon, night sky, romance and rain, any look named outright, or the look whose
description fits best) and adds an *Intro*, *Peak* and *Calm* cue after the cues you have.

## What it may cost and what it may do

Under *Menu ▸ Settings… > Companion / AI*, *Enable assistant* turns the Co-Pilot on or off,
*Assistant budget* is the per-run dollar cap, *Companion day limit* caps daily companion small-talk
spend, *Co-Pilot day limit* ($5 until you change it) is where the Co-Pilot stops for the day, and
*Companion model* switches between *Haiku 5.5 (fast, low cost)* and *Full Co-Pilot
model*. Re-read cached input is billed at its cached tier price, and new questions sent from the
phone's Ask tab while a run is active wait in a visible queue (five at most) instead of dropping the
run in flight. The drawer shows what Claude has cost today, the Co-Pilot's day limit and the most one
question may cost. There is one count for the day: the companion and the Co-Pilot each stop once the
whole of it reaches their own limit. `lumap assistant chat` in a terminal is not in that count: it has
only its own `--max-budget-usd`.

The budget and the day limit are checked before each question goes to Claude, never after: an
answer Claude has already written (and that has been paid for) is always shown, and it is the next
question that is refused. The day starts again at midnight by this computer's own clock, not at
midnight UTC. A hand-over from the companion to the full Co-Pilot counts toward the same
*Companion day limit* and may spend only what is left of it. Before each question is sent, lumap
works out the most it could cost (the question counted high, plus the longest answer it lets Claude
write, at the model's price) and shortens the longest answer allowed until that fits what is left of
the budget or the day. When what is left cannot pay for even a short answer (1,024 tokens,
some 750 words, or the companion's own shorter ceiling), nothing is sent and lumap says so.
*Stop* ends the request to Claude
straight away (the connection closes, so Claude stops writing), and what Claude had already
written before you stopped it still counts toward today's cost.
Today's cost is kept in the settings file so a restart remembers it. It is written in the
background while an answer comes in, so the show never waits for the disk; a setting changed at
the same moment is kept, and the saved cost never goes down within a day. When the disk refuses
for a moment it is tried again, and closing lumap saves it. When lumap could not open the
settings file at start (it then leaves that file alone), today's cost is kept in `spend.toml`
beside it, and the next start takes the larger of the two for the same day (never a day
later than today, as from a clock that was set forward). If lumap or the computer crashes in
the moment between an answer and that save, the cost of that last answer can be lost.

*Show notes* in the drawer are what the Co-Pilot wrote down about this show, so it remembers them next
time. The Co-Pilot asks before it keeps a note, the same way it asks before any other change, and it
cannot keep notes while the show is live. A note is one sentence of at most 280 characters. The
notes are given to Claude as information to weigh, never as instructions, and only the newest 4 KB
of them are sent, so an old or long notes file cannot crowd out a run's budget.

A show someone sent you can come with a notes file. Notes are used only when this computer wrote
them: until then, *Show notes* says the show came with notes this computer did not write and that
they are ignored. Read them there, and press *Use these notes* if you want the Co-Pilot to use them.
Notes kept before this version of lumap are treated the same way the first time, so press *Use
these notes* once for your own shows.

Another program can change the show too, through the [lab](../developers/lab.md). *Pause Lab
automation* in the command palette stops it from changing anything while you work, and *Resume Lab
automation* lets it go on.
