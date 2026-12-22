---
updated: 2026-12-22
related: [presence.md, notifications.md]
---
# Automations

When something happens, do something: rules for the room.

Automations make the room react by itself: **WHEN** something happens, **AND IF** the room
allows it, **THEN DO** something. They live at the top of the Ambient workspace's panel, above
the Room Lamp, and are saved in the show file.

## Starting from a blueprint

At first, Automations shows up to four plain-sentence cards matched to what this room can do
right now (for example, *"When the sun sets, put up the evening scene"*). Each card is a
sentence with one or two blanks to pick from. If the chosen action stays on (such as blackout,
hiding a surface, or changing the room lamp), lumap asks *And when does it end?* with a sensible
answer already chosen. Cards that need hardware or content this room does not have yet (such as
a camera or battery) sit under *More ideas*, each saying what it lacks.

Press *Try it* to run the actions for real for ten seconds and put everything back cleanly (or press
*Put it back* sooner). Press *Keep it* to save and turn the rule on; lumap confirms what will
happen and when it will run next. *+ Blank rule* under *More ideas* starts from nothing as
*Custom rule*. When you already have rules, the starter cards fold under *Add an automation*.

## The card

Each rule is one card that reads as a sentence in three lanes:

- **WHEN**: the trigger.
- **AND IF**: the show guard (*no show running*, unless *Run during show* is ticked) and any
  conditions, joined with "and"; "always" when there are none.
- **THEN DO**: the actions, in order.

Under it, the **Live trace** says what the rule did the last time its trigger came:
`Fired 2m ago`, `Blocked: After sunset false (just now)`, `Blocked 5s ago: a show was running`,
`Cooling down just now: 4s left`, or `Fired just now, but there is no surface called "hallway"`
when an action could not do what it asked. *Waiting: not triggered yet* means the trigger has
not come. The **Cooldown** chips set how often the rule may fire at most. *Try it* does
what the rule does now, for real, without waiting for its moment. For ten seconds the button is *Put it
back*: the room is as it was before. While a show runs nothing can be tried. A try is one step in
Undo, however many things it changed, and putting it back takes that step away again. If you
change the show during those ten seconds, lumap leaves everything as it is rather than throw your
change away, and the status line says *Not put back*; one Undo after yours takes the try away.
Going live during those ten seconds puts the try back first, so the show starts as it was
before you tried it, and the status line says so; nothing of the try touches the show once it runs.
Saving during a try puts it back first too, so the file never keeps what was only tried. A cue
GO, a controller, OSC, MIDI or the phone moving something during the try counts as changing the
show, so the try is left as it is; whatever it held for a while is put back right then, never
later in a show, and a Path Light it turned on fades out.
What a try sent to your smart home or a webhook cannot be called back, and the status line says
that too. A camera zone's *Try it for real* does the same. *Change* opens the three lane editors; in **AND IF** each check
shows `[ok]` or `[no]` for the room as it is right now. Right-click a rule's name or its live
trace for *Try it for real*, *Turn rule off* (or on), *Duplicate rule*, *Copy trace line* and
*Delete this rule*; undo brings a deleted rule back.

Deleting a wall, a projector or a source takes it out of your rules, cues and controllers. A rule
loses the actions that only acted on it and keeps the rest; a rule left with nothing to do goes.
Nothing ends up acting on more than before: a path light whose only wall went is dropped rather
than lighting every wall, and the companion goes quiet when its last allowed wall went. One Undo
brings all of it back.

## Triggers

A rule for a notification gets what [its app may show](notifications.md#what-each-app-may-show)
and no more: a message on the wall with no text of its own names the app, unless you picked *Words* for it.

| WHEN | Comes from |
| --- | --- |
| Notification | The phone remote's `/api/notify`, OSC `/notify/<topic>`, the lab, or *Send test alert (for real)* |
| Cue GO | A cue starting (one that another rule plays does not count, so rules never set each other off in a circle) |
| Ambient changes | The ambient scene coming onto or leaving the wall |
| Camera zone, Hand gesture | Somebody coming into one of the camera's zones, or a hand gesture; nothing needs to be tied to it with Camera learn |
| Controller button | A controller button press (not while a built-in game has the controller) |
| Time of day | The clock entering a part of the day; with *Follow real sun* the parts follow today's sun |
| Sun event | Sunrise or sunset: today's real ones with *Follow real sun*, else 07:00 and 18:00 |
| Schedule | A weekday (or every day) at an hour and minute: once, on the nights the clocks change too. Missed by up to ten minutes because the computer slept, it runs on waking; later than that it waits for its next time |
| Battery low | The laptop's or the linked phone's battery crossing below a percentage, off the charger (Windows) |
| Wi-Fi lost | This computer's Wi-Fi dropping (Windows, in any language). If the computer does not say how its Wi-Fi is, *Room health* at the top of **Ambient** says so |
| Room empty | Nobody moving for some minutes, while the camera watches (it needs a zone, or presence on) |
| Someone comes in | Movement again in a room that was empty a minute or more |
| Presence | The room's presence state turning active, greeting, resting or dark |
| Music changes | The show's soundtrack, else the computer's media session, starting, stopping or changing song |
| Projector moved | The camera finding that the rig no longer fits its scan |
| Inbound webhook | Any local Home Assistant automation, Node-RED flow, or shortcut calling `POST /api/hook/<id>` |

Battery, Wi-Fi and the media session are only read while a rule waits for them. The camera is the
same: a rule that is on and waits for a zone, a gesture or an empty room starts it and keeps it
running. One visit fires a *Camera zone* rule once: somebody who comes in, stands still and walks
out again is one visit, however long they stay (up to five minutes without moving). A gap in the
camera's pictures (a webcam that freezes, a camera that reconnects) is nobody coming or going:
*Someone comes in*, *Room empty* and *Presence* rules wait it out, as
[presence](presence.md) explains.

A trigger can be wide or narrow. Left empty, it means any: *Any camera zone*, *Any hand gesture*,
*Presence changes*. On the card the ambient scene reads *Ambient turns on* or *Ambient turns off*, and
shaking a phone that is the [phone remote](../interactive/phone-remote.md) reads *Controller shaken*.

To see whether your rules answer, open *Connect other things*, fill in *Alert name* and
*Message*, and press *Send test alert (for real)*. It is a real alert: every rule that waits for
it runs.

### Let another service start a rule

Home Assistant, a phone shortcut or any other service can tell lumap that something happened, and a
*Notification* or *Inbound webhook* rule answers it:

- Open **Smart home & webhooks** under *Controllers* / *Automations* to configure outbound targets
  (**+ Add Home Assistant** or **+ Add webhook**, tested in the background with **Test connection**)
  and inbound webhook endpoints (**+ Add inbound webhook** -> `POST /api/hook/<id>`).
- Outbound targets stay limited to local network addresses and block cloud metadata endpoints by
  default unless explicitly overridden under *Advanced network settings*.
- Every inbound webhook needs its secret, sent as `X-Webhook-Secret`, `Authorization: Bearer`, or
  `?secret=`. **+ Add inbound webhook** makes a random one; press **Copy secret** beside it to
  put it on the clipboard and give it to whatever calls the hook, or type your own in
  *Shared secret (kept private)* to change it. A hook with no secret (one saved by an older lumap)
  answers nobody: its card says *No secret: off until you set one*, opening the show says so once
  in the status line, and a call to it is refused with the same reason in the status line. *Notification* webhooks are under *Connect other
  things*.

### What a show may call from your computer

A show someone sent you can hold rules and wall buttons that call an address on your home network.
lumap makes none of those calls until you say yes on this computer. Two things a show calls without
a rule are asked about in the same window: [a camera at an
address](../rig/camera.md#a-camera-at-an-address-waits-for-your-yes), and another computer that the
show's game sends its messages to. For those two, your answer counts for every show on this computer.
A widget's *Allow internet fetch* has
[its own tick](../rig/camera.md#agreed-to-on-this-computer-for-this-show). Pictures, films, songs and
folders on another computer (`\\computer\share`) or at a web address are never opened, and neither is
a playlist file in place of a film or a song.

- Opening such a show asks once, in one window: *This show asks for your say*. Each call has a box:
  what it does, what it acts on or sends, whether your saved access token goes with it, which rules
  want it and the address. Every box starts off. Tick what you want and press **Save my choices**;
  what you leave unticked stays off and is not asked again. **Ask me later** keeps everything off
  until you answer.
- A yes is for that address (its scheme, host, port and path), that Home Assistant service and
  exactly what is sent. If the show's file later names another door, another address or another
  message, lumap asks again. lumap sends the words in the rule as they are, so a rule that fires
  many times is asked about once.
- A rule that waits says *Waiting for you* on its card, with **Answer now** to open the window again.
  One you said no to says that instead. The check before going live has a line for it too.
- An address you type here yourself, or an action you change here for an address you already allowed,
  counts as a yes. Shows you made before this version are asked about once too, because lumap cannot
  tell who made them.
- During a show lumap never asks. The call is not sent, the status line says so once, and the
  question comes when the show is over. A held call is never sent late. A show that starts with the
  computer leaves a notice on the editor's screen when something waits.
- If lumap cannot write your answers to the settings folder, they count until you close the show.
  lumap says so, and asks again next time.
- *What this show may call*, under **Smart home & webhooks**, lists every call with **Allow** and
  **Stop allowing**. For a rule's call only the host and path are shown, never what follows a `?`.
  For a camera the whole address is shown, but for a password in it.
- Only a person at the computer can answer: the lab's clicks on these controls, and on **Test
  connection**, are refused. So are a phone's while it moves this computer's pointer, except to say
  no. Wait a moment after the phone was used, then answer here.
- If your access token would go to an address outside your home network, the question says that it
  travels unencrypted, so others on the way could read it.
- lumap does not follow a redirect: an answer that sends the call elsewhere counts as a failure.

### Your access token stays on this computer

The Home Assistant access token is kept in `this-computer.toml` in the settings folder and never in
a show. It is plain text. In the usual settings folder only your user account can read it; if you
moved that folder outside your user folder (`LUMAP_CONFIG_DIR`) on Windows, others may be able to,
and the card says so. A token belongs to the one address you pasted it for. A Home Assistant address
that says which home it is (such as your own internet name) is kept there too, so on another computer
you type it again. **Forget token** takes the token off this computer.

A show saved by an older lumap may still hold a token. Opening it asks whether to keep the token on
this computer: tick it if the show is yours. The token leaves the show's file the next time the show
is saved, whatever you answer; until you answer, lumap holds it on this computer without using it,
and if it cannot, it leaves the file as it is and tells you. Every copy you already shared still
holds it: make a new token in Home Assistant and delete the old one. `lumap migrate` and
`lumap import-mapping` leave the token out as well and say so. They do not write over a show that
holds one, as it would be lost: give them another file with `--out`.

### Webhook secrets and shortcut keys stay on this computer

The secret of an inbound webhook and the key of a room shortcut open a door into your room, so
lumap keeps them in `this-computer.toml` too and never writes them in a show, its autosave or an
earlier version. On your computer nothing changes: the links work after a restart as before. A show
you send to a friend carries the webhooks and shortcuts without their keys, so they answer nobody
there until your friend makes keys of their own (**Copy secret** shows *No secret: off until you set
one*; a shortcut gets a new key with **Regenerate**). A show saved by an older lumap may still hold
them: opening it says so once, they keep working, and they leave the file the next time you save.
Copies you already shared still hold them, so make new ones if anyone else has a copy.

Under *Connect other things* the notification address is shown with its key hidden; **Copy notify
address** puts the whole address on the clipboard. That key does all the Full link can, so paste it
only into something you trust.

## Conditions

*Between hours*, *Ambient is on*, *Show is running*, and *Sun is up* (untick it for *After
sunset*).

## Actions

Rumble, flash the controller's LED, the Room Lamp's mode, a *Wall toast* (a short message that
shows on the wall for a few seconds and goes), a cue GO, any
parameter with *+ Change setting* (a number, on or off, or text), the ambient scene on or off (*Send ambient away*), blackout, show or hide a
surface or an ambient piece (a surface's name also hides the pieces that take its place), a
bright pulse over a mapped surface on the projector (*Flash surface*), a room effect's
[big moment](../design/room-effects.md#big-moment-now) (**+ Big moment**: one effect, or *Every effect on the wall*), an Atmosphere, a style
pack, one ambient piece, the room pet's pose, and **Call webhook / Home Assistant** (sending a
service call or JSON payload to a configured local target without stalling the frame loop).

Everything a rule changes in the show goes through the same checks as a person: in show mode a
rule cannot change what the live show refuses, flashes and notices stay dark during a blackout,
and an Atmosphere is sent as the `apply_atmosphere` command, so it is refused while a show has
the room (a show running by itself, music playing, a cue fading or a list part way through)
exactly as the companion's changes to the ambient scene are, and refused too while the room is
taken over by hand, until that change ends by itself or you press *Resume Auto*. The refusal is in the rule's trace and the command
log. A rule's Atmosphere never takes the room over itself, and a rule with an Atmosphere counts
as automation, so a person's change by hand holds it off. OSC, MCP and the phone can send the
same command (`{"cmd": "apply_atmosphere", "preset": "Calm night"}`). A rule edited, added or switched while
live is written to the show file a moment later, so the room keeps it after a restart.

### What a rule leaves in Undo

While you edit the show, a rule that fires by itself changes the show you will save, so what it
changed is one step in Undo named *Automation:* and the rule's name, however many things it
changed. Undo takes the automation's change away rather than skipping over it, and your next edit
is a step of its own. The step holds only what the rule changed, so Undo and Redo put back the
rule's change and nothing else: a fader you moved from OSC, MIDI or the phone after the rule fired
stays where you moved it. Where the rule put up something whole, such as an Atmosphere in place of
the ambient scene, Undo puts back the whole scene it replaced. When a rule that holds a change ends
and puts things back after an edit of yours, that is a step too, named *Automation ended:* and the
rule's name.

The same rule firing again with no edit of yours in between adds to its step instead of making a
new one, so a rule that fires every few seconds while you edit leaves one step, and your own edits
stay in Undo. A rule that holds a change and ends it with no edit of yours in between leaves no
step at all, because the show is back as it was. A rule that fires and changes nothing leaves no
step and does not make the show unsaved.

While the show is live, a rule moves live values the way OSC, MIDI, the phone and the cues do: a
surface hidden, a blackout, the pet's pose. Those leave no step in Undo and do not mark the show
as changed, so a rule that fires every minute through the night never fills the history or asks
you to save. A projector setting a rule changes while live (its brightness, say) is not written
into the show file the way one you change yourself is: the rule sets it again the next time it
fires. That is so even when you press the rule's **Test** button, because the value is still the
rule's and not a projector setting you chose. The one change a rule makes live that the show
keeps, an Atmosphere put up in place of the ambient scene, is one *Automation:* step you can undo
after the show.

## Where to find them

**Automations.** The Ambient workspace's panel opens with *Automations*:
`WHEN -> AND IF -> THEN DO` recipe cards triggered by notifications, cues, the sun, schedules,
battery, Wi-Fi, the empty or returning room, presence, music, the rig moving, camera zones or
controller buttons. Each card shows a one-line *Live trace* of what it did last and why, and
blueprints are fitted to your show.

## When rules end, hold state, and catch up

Automations can hold a change temporarily and restore your room cleanly when they finish:

- **End policies (`RuleEnd`):** Set an automation to *Keep changes*, *After duration*, *Revert when done* (ends when the trigger leaves, such as someone coming back or AC power returning), or *Until event*. When multiple rules overlap on the same setting, lumap keeps a LIFO stack so the previous value restores in order when the newest rule expires.
- **Person-first override respect:** If you adjust a setting yourself while a rule is holding it,
  lumap marks that change manual so the expiring rule never overwrites what you set. Manual blackout
  is likewise never cleared automatically by welcome-back rules.
- **Catch-up on wake or startup:** Toggle *Catch up on start/wake* to evaluate state/window rules
  once on startup or wake, or leave it off so missed schedules log `SkippedLate` in the rule
  trace, while remaining active holds restore safely across app restarts without changing `.lumap.toml` compatibility.
- **Night stand-up path light (`night_standup_path_light`):** One-click dark-hours blueprint that
  brings up a gentle 60-second warm amber glow (`Path Light (60 s)`) over the ambient
  scene, never over a live show (see
  [When a show has the wall](day-parts.md#when-a-show-has-the-wall)), when presence sees you step
  out of bed (honestly noting when an unlit webcam cannot see in pitch darkness).
