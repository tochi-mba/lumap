---
id: companion-one-box
title: One box to talk to the companion, the same on the computer and the phone
status: open
priority: 1
area: companion
files: [crates/lumap-control/assets/remote-companion.js, crates/lumap-core/src/companion/privacy.rs, crates/lumap-session/src/state/companion_mic.rs, crates/lumap-app/src/editor/panels/steps/companion_studio.rs, crates/lumap-app/src/editor/panels/steps/companion_ui.rs, crates/lumap-app/src/editor/panels/steps/companion_canvas.rs, crates/lumap-core/src/companion/places.rs, crates/lumap-app/src/editor/panels/steps/companion_tell_ui.rs, crates/lumap-app/src/editor/panels/command_palette.rs, crates/lumap-control/src/web/companion.rs]
depends: []
added: 2026-12-15
---
Hide the microphone group in the same change: no speech recogniser ships, and a ticked box that
listens to nothing is a broken promise. It comes back with todo/companion-real-ears.md.

What is wrong: **The two boxes look the same, and the phone has only the wrong one.** Seen in
code. *Companion message / Send speech bubble* makes it say your words. *Tell the companion* asks
it to do something. On the phone's Companion tab there is only *Say*
(`remote-companion.js:123-128`), so "put a clock by the door" typed there is read aloud to the
room.

What is wrong: **Spoken words never reach the helper that answers.** Seen in code. With a helper
connected, `poll_companion_mic` only adds `user_speech` (:220-228). Only `tell_companion` queues
for the Co-Pilot. The card says "The Co-Pilot will answer", and to speech it never does. *Fix:*
send both through one function (this task).

What is wrong: **The microphone promises what is not there.** Seen in code. *Open room* says it
"Listens for the wake word" and *Ask first* "Listens only while you hold Talk"
(`core/companion/privacy.rs:38-47`). No speech recogniser ships. Without an environment variable
`LUMAP_STT_CMD`, `maybe_spawn` returns without a word (`companion_mic.rs:70-72`) and the boxes
stay ticked. Only a hover text admits it (`companion_studio.rs:132-136`). *Fix now:* hide the
group until ears exist. *Then:* `companion-real-ears`.

What is wrong: **Small ones.** The uploaded face is decoded on the thread that draws
(`companion_ui.rs:246`). The card's picture of "its" projector and the runtime's can disagree when
the first projector is off (`companion_canvas.rs:13` and `companion.rs:118`). Pins, which the
glossary says let content "be aimed at by name", are unknown to the companion (`places.rs` never
reads `Surface.pins`): mark the light switch, and "don't cover the light switch" still means
nothing.

The plan: One box: Talk to Nova.

**What.** One place to talk to it, the same on the computer and the phone, with its name on it.
**Why the user would notice.** Today the box that helps is on a third tab under one that does not.
**How.** The card opens on *Talk to <name>*: one box, a Talk button when ears exist, the last four
lines said, *Undo* beside each change, and one grey line saying who answers and what leaves the
computer. Making it say exact words becomes a command in the same box (`say: Dinner!`) and an item
in its menu. The studio's four tabs go under *More*, and *Connect AI (MCP & SDK)* into the
developers' area. The phone's Companion tab gets the same box and replies, through a new
`RemoteCommand::CompanionTell`; *Say* moves under *More*. Everything, typed or spoken or from the
phone, goes through `tell_companion(text, from)`. Ctrl+K gets "Talk to <name>". One word
everywhere: the character has a name, and the thing behind it is *Claude*.
**Files.** `app/editor/panels/steps/companion_ui.rs`, `companion_studio.rs`,
`companion_tell_ui.rs`, `command_palette.rs`, `control/web/companion.rs`,
`assets/remote-companion.js`, `remote.html`, `session/state/companion_tell.rs`,
`companion_mic.rs`.
**Needs.** Good alone; best with `companion-knows-the-rooms-words`. Fits the naming proposals in
`one-word-for-one-thing`.
**Risk and fallback.** People who use the raw tabs: they are one click deeper, none removed.
**Done when.** UI tests: enable, type, Enter, in three actions from the Interactive workspace; the
phone test sends `tell`, not `say`; every control has a name. Visible: one box. **Size** medium.
**Value** 5. **Sure** 5.

The ideal screen.

Interactive workspace, the companion's card, in the right rail. Signal colour (shown as `[[ ]]`)
appears once: the thing to press.

```
 Nova                                             On the shelf   (o) On
 +--------------------------------------------------------------------+
 |  [ live picture of the wall, Nova in it, drag to move ]             |
 +--------------------------------------------------------------------+
 You   put a globe on the shelf
 Nova  Done, the globe is on the left shelf.                  Undo
 You   the other one
 Nova  Moved it to the right shelf.                           Undo

 Talk to Nova  [ try: take the clock down                  ]  [[Talk]]
 Answers on this computer. Nothing is sent.       Hold Talk, or press T

 [ Quiet for an hour ]   [ Hide ]   [ Undo what it did tonight (3) ]

 > Voice and ears      Windows voice, hold to talk
 > Manners             only when I talk to it
 > What it knows       4 notes
 > Looks and size      round face, letters for 3 m
 > Claude              off: set it up to talk about anything
```

- **First time.** The card shows a face and one button, *Wake Nova*. It opens its eyes on the
  wall, looks around, finds the sharpest shelf and says: "Hello. Tell me: put a globe on the
  shelf." The box is ready with that sentence in it. Two clicks to the first wonder.
- **Not scanned.** "I can't tell where your wall is sharp yet." and *Scan the room*.
- **Thinking.** The line reads "Nova is looking at the shelf", with *Stop*.
- **Claude on.** The grey line becomes "Things I don't know go to Claude. Today: under a cent."
- **Microphone open.** The Talk button fills with signal, the same dot is on the wall, and the
  line reads "Listening on this computer".
- **Show running.** "Nova is waiting until the show is over."
- **Failure.** Always what is wrong, then what still works: "No internet. I can still change the
  room."
- **Phone.** The same box, the same last lines, Quiet, and a big Talk button where the browser can
  listen on the phone itself; where it cannot, the page says where the sound would go and asks
  first.
- **Keyboard and screen readers.** `T` held is Talk, `Esc` is Quiet; each said line is a live
  region; every button has its words as its name. In a narrow rail the picture goes first, the box
  never.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, every-control): From the audit of every control: the phone's 'Say' empties the box before lumap has answered (remote-companion.js:134), so a lost message loses the words; remote-ask.js:142 does it right. The one box must do as remote-ask does. On the computer 'Talk now' (companion_studio.rs:164) is drawn without a frame while off and looks like a caption: see controls-shared-pieces.
