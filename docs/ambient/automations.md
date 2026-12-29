---
updated: 2026-12-22
related: [automation-recipes.md, smart-home.md, presence.md, notifications.md]
---
# Automations

When something happens, do something: rules for the room.

An **automation** is one sentence: **WHEN** something happens, **AND IF** the room allows it, **THEN DO**
something. They are at the top of the **Ambient** workspace's right panel, above the Room Lamp, and are
saved in the show.

To start with something useful, follow [Three automations to start with](automation-recipes.md).

## Starting from a blueprint

A **blueprint** is a ready-made automation. Automations shows up to four that work in your room now, as
plain sentences with a blank or two to fill in.

1. Pick what goes in each blank.
2. If lumap asks *And when does it end?*, choose an answer. It asks when the change would stay on, such as a
   blackout.
3. Press *Try it*. It runs for real for ten seconds and then puts everything back. *Put it back* ends it
   sooner.
4. Press *Keep it* to save it and turn it on.

You should see a line that says what will happen, and when it runs next.

*More ideas* has the rest. One that needs something your room does not have says so, such as "Needs a
camera". *+ Blank rule* there starts from nothing. Once you have a rule, the ready-made ones fold under
*Add an automation*.

Beside the night schedule card sits **When someone gets up at night, light the way softly**. It needs a
camera (and lets you pick a camera zone when the show has one). It stays dim and warm (at most 12 %
brightness, fading in gently with no white glare or text), never fires by day, during a live show, or under
Blackout, and only fires when **Movement wakes the room at night** is turned on (the card explains this and
offers that switch when it is off). An ordinary camera sees little in total darkness, so the card notes that
an IR camera, subtle ambient bounce, or depth tracking works best, and the bedside phone dock button always
works in complete darkness.

## The card

Each rule is one card with three lanes, **WHEN**, **AND IF** and **THEN DO**.

- **On or off:** the tick beside its name.
- **Try it now:** *Try it* does what the rule does, for ten seconds, without waiting for its moment.
- **Change it:** *Change* opens its name and the three lanes. Under **AND IF**, each check shows `[ok]` or
  `[no]` for the room as it is now.
- **How often:** the **Cooldown** chips set the shortest time between two runs.
- **More:** right-click the name for *Duplicate rule*, *Turn rule off*, *Copy trace line* and
  *Delete this rule*. Undo brings a deleted rule back.

The **Live trace** under it says what the rule did the last time, and why not if it did nothing: it was
blocked, a show was running, it was cooling down, or there is no surface with that name.
*Waiting: not triggered yet* means its moment has not come.

A try is real, and you cannot start one while you are live. If you change something during it, lumap leaves the room as it is and says *Not put back*. See
[Automations, tries and Undo](automation-undo.md).

## Triggers

| WHEN | It comes when |
|---|---|
| Notification | A message arrives: from this computer, the phone remote, another program, or the test button |
| Cue GO | A cue starts, unless another rule started it |
| Ambient changes | The ambient scene comes onto the wall or leaves it |
| Camera zone | Somebody comes into one of the camera's zones. One visit counts once |
| Hand gesture | The camera sees a hand gesture |
| Controller button | A button is pressed, unless a built-in game has the controller |
| Controller shaken | Somebody shakes the PlayStation controller you run the show with. An Xbox one cannot feel it |
| Time of day | A [part of the day](day-parts.md) begins |
| Sun event | Sunrise or sunset. With *Follow real sun* these are today's; else 7:00 and 18:00 |
| Schedule | A day and a time. If the computer slept through it by ten minutes or less, it runs on waking |
| Battery low | The laptop's or the linked phone's battery falls below a level, off the charger |
| Wi-Fi lost | This computer's Wi-Fi drops |
| Room empty | Nobody has moved for some minutes |
| Someone comes in | Somebody moves in a room that was empty a minute or more |
| Presence | The room turns active, greeting, resting or dark |
| Music changes | A song starts, stops or changes |
| Projector moved | The camera finds that a projector no longer fits its scan |
| Inbound webhook | Another service calls lumap: see [Connect your smart home](smart-home.md) |

*Room empty* and *Someone comes in* need a camera, and either *Wake on camera motion* turned on
([Presence](presence.md)) or a [camera zone](../interactive/zones-and-gestures.md). Battery and Wi-Fi are read on Windows.

A **topic** is the name a message goes by, such as `doorbell`, so that a rule can wait for that message
only. Left empty, a trigger means any: any zone, any gesture, any message. A rule for a notification
shows no more than [its app may show](notifications.md#what-each-app-may-show).

### Let another service start a rule

Home Assistant, a phone shortcut or anything else that can call a web address can start a rule. That call is
a **webhook**. See [Connect your smart home](smart-home.md#let-another-service-start-a-rule).

### What a show may call from your computer

A show somebody sent you can hold rules that call addresses on your home network. lumap makes none of those
calls until you say yes. See [What a show may call](smart-home.md#what-a-show-may-call-from-your-computer).

## Conditions

By default a rule rests while a show runs. Tick *Run during show* to let it work then too.

You can add *+ If between hours*, *+ If ambient*, *+ If show running* and *+ If after sunset*. All of them
must be true. On the card they read *Between hours* and so on.

## Actions

| THEN DO | What it does |
|---|---|
| *+ Atmosphere*, *+ Style pack* | Puts up a whole scene, or changes how clocks and panels are drawn |
| *+ Ambient*, *+ Show piece* | The ambient scene on or off, or one piece of it |
| *+ Show surface*, *+ Flash surface* | Shows or hides a surface, or sends a bright pulse over it |
| *+ Wall toast* | A short message on the wall for a few seconds |
| *+ Blackout* | The wall black, or back |
| *+ Lamp mode*, *+ Flash LED*, *+ Rumble* | The room lamp, the controller's light, the controller's buzz |
| *+ Big moment*, *+ Pet acts* | A room effect's [big moment](../design/room-effects.md#big-moment-now), or what the pet does |
| *+ Cue GO* | Plays a cue |
| *+ Change setting* | Any setting, such as the scene's brightness: a number, on or off, or words |
| *+ Call Home Assistant / Webhook* | Calls your smart home |

A rule is held to the same limits as you. A hand-gesture rule never starts a recording (use `R` or
the Recording card), never turns hands back on, and never blacks the wall out unless *A hand sign
may black the wall out* is ticked on the Camera card. Flashes and messages stay dark in a blackout and are held down in
the [quiet hours](room-switch.md#quiet-hours). A rule cannot change the ambient scene while
[you have taken the room over](presence.md#the-manual-override), nor put up an atmosphere while a show has
the room. The live trace says when that happened.

## When rules end, hold state, and catch up

Under *Change*, a rule says how it ends:

| Choice | What happens |
|---|---|
| *Keep changes* | Nothing is put back |
| *Revert when done* | It is put back when the reason is over, such as somebody coming back into an empty room |
| *After duration* | It is put back after some minutes |
| *Until event* | It is put back at sunrise, when a show starts, or at another event |

- **Two rules on one thing:** when the newest ends, what the one before it had set comes back.
- **You always win.** If you change something a rule is holding, the rule leaves it as you set it.
- **Lost time:** tick *Catch up on start/wake* and a rule whose moment passed while lumap was closed or the
  computer slept runs when it is back. Without it, the live trace says how late it was.
- **After a restart:** a rule that was holding something still holds it, if the show was saved since.

## If it goes wrong

- **Nothing happens:** read the live trace on its card.
- **It says a show was running:** tick *Run during show* if you want it then.
- **It did less than it should at night:** see [Quiet hours](room-switch.md#quiet-hours).
- **To test a message:** open *Connect other things*, fill in *Alert name* and *Message*, and press
  *Send test alert (for real)*. Every rule that waits for it runs.

## Related

- [Three automations to start with](automation-recipes.md)
- [Connect your smart home](smart-home.md)
- [Automations, tries and Undo](automation-undo.md)
- [Presence and the manual override](presence.md)
