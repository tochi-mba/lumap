---
updated: 2026-12-22
related: [../reference/osc.md, ../interactive/phone-remote.md]
---
# OSC and MIDI

Run the show from a fader box or from another program.

## OSC

[OSC](../reference/glossary.md#osc) is how other programs send lumap small messages such as "master
to half". Show programs use it (**QLab** on a Mac, which runs sound, light and film from one list),
so do apps with buttons and faders you lay out yourself on a tablet or phone (**TouchOSC**,
**Lemur**), and so does **Bitfocus Companion**, the program for boxes of little buttons like the
Stream Deck. (It has nothing to do with lumap's own [AI Companion](../interactive/companion.md).)

The *Control from other apps (OSC)* card in Perform, Control: set the port and *Start
listening* (lumap remembers it, 9000 at first), *Stop listening* to close it. A **port** is a numbered
door of the computer: the other program must send to the number lumap listens on. It also asks for
this computer's **IP address**, the number by which it is found on your network. On the same computer
that is always `127.0.0.1`. The card says
how many messages have changed something, and *Copy /cue/go* copies an address to try. `--osc-port` overrides the remembered port for one run (`0` disables).
OSC keeps running when you open or start another show. Values that are not finite numbers
(NaN, infinity) are refused. The card's *OSC addresses* list
every address. One message per parameter, the first argument is the value; a message with no
arguments means `true`.

The ones most shows use:

```text
/show/blackout 1
/show/master 0.5
/surface/wall-left/opacity 0.4
/cue/go
/cue/opening/go
```

Some values are words, and a colour can be a **hex colour**: six letters and numbers for red, green
and blue, such as `#F5A524` for amber.

Every address, with its range and an example, is in [OSC addresses](../reference/osc.md).

**OSC feedback**: type `host:port` into *Send changes to (address:port)* on the OSC card and *Send
changes back*.
Every change (from the UI, cues, MIDI or the remote) is sent back as the same address and
value, so a TouchOSC or Lemur layout follows the app. The other app may be on this same computer, on
a port of its own. lumap's own port on this computer is refused, however it is written
(`127.0.0.1`, `localhost`, the computer's address or its name): lumap would hear every change it
sends and send it again without end. The card says so as you type it, and the destination you had
before stays. An address for everybody on the network (broadcast or multicast) is refused on that port
too, and so is one lumap could not check: use another port then. If you start OSC later on the port you send to, lumap sends nothing there and the card
says why. A name instead of an address is looked up while lumap goes on.

**A message lumap refuses** is not silent. The status line says how many and why, for example
*1 OSC message refused. Last: /surfce/wall/opacity is not an address lumap knows*, after what it
said already, and the same sentence goes to the *Send changes to* address as `/lumap/error`, at
most once a second. Sending a value that is set already is not refused.

**Blackout comes first.** `/show/blackout` runs before anything else that is waiting and is
never thrown away, however many fader values a controller is sending. Of several sent at once
the last one counts. GO, Back, stop, pause, resume and seek do not wait behind them either, and run
in the order they were sent, up to eight each time lumap draws the picture. Stop and pause run at
once, and so does stopping a recording. A GO, Back or resume sent before a stop or a pause that has
not run yet is dropped.

**OSC cannot start a recording.** `/record/start`, `/record/toggle` and `/record/active 1` no
longer work over OSC, from this computer or from another one: a message does not say who sent it,
and a recording films the people in the room. Start one with **Record now** or `R`, a MIDI button,
or the phone remote. `/record/stop` and `/record/active 0` still stop one, and lumap still sends
`/record/active` back for a light on your controller. An automation you made whose action is
`/record/start` does still start one, also when an OSC message sets it off.

## MIDI learn

1. The MIDI card in Perform, *Control*. The ports list themselves every few seconds
   (*Refresh MIDI ports* lists them at once): a controller that is plugged in gets a
   **Connect** button of its own, or pick one and *Open MIDI port* (saved in settings). A port
   that does not open, or a controller pulled out since, is said on the card, on the bar across
   Perform and in the check before going live. Plugged in again, the controller is opened
   again by itself (in a live show too) and the status line says so; one you disconnected
   by hand stays closed.
2. Pick a **Learn target** (master, blackout, GO, stop, the music and ambient levels, every
   cue, every surface's opacity and every projector's brightness), or
   type any OSC address in *Learn address* under *Details: any address* (*MIDI learn opacity* in a surface inspector fills it
   in). *Fader from* and *Fader to* are the values at the bottom and the top of the fader's
   travel: 0.2 to 0.8 keeps a level between those, and a *from* above the *to* turns the fader
   upside down. Then **Learn fader** (0-127 scaled over that range), **Learn button** (sends
   `true` on press, for GO and restart) or **Learn switch** (`true` on press, `false` on
   release, for blackout and visibility).
   Learning still waiting when the show goes live learns nothing, as the show is locked: the
   control you press does what it is already mapped to.
3. Move the control. While lumap waits for it nothing on the wall changes, not even what that
   control did before. `Escape` stops the waiting. The mapping is saved in the project. Each
   mapped control has a row: a fader's range can be changed there, and *Forget* removes that one
   control and leaves any other control on the same address alone.

**Touching a fader never makes the wall jump brighter.** A fader that stands somewhere else than the
value does nothing until it gets there; its row says *Move the fader up to meet 60 %, or pull it down
to dim*, and a message says so the first time. From then on it moves the value, until something else
does (a cue, the phone, the screen): then it has to meet it again. Making it darker does not wait:
pull a fader down that stands below Master, an opacity, a surface's level, a projector's brightness or
colour, the ambient brightness, a lamp's brightness, or a source's peak, intensity or glow, and the
light follows from the third step down. Less than that is taken for a fader that trembles, so a fader
that stands at its end, or two steps from it, has to go up a little first. To go dark at once, use
Blackout (`B`, or a Blackout button on the controller): a fader dims by being pulled. The first touch
after lumap starts or the port is opened only tells it where the fader stands. A fader whose range
starts above the value raises it from where it is, by as much as you move the fader; one whose range
ends below the value takes hold only when you pull it down. Less opacity on a dark layer shows more of what is
behind it, which can be brighter. The faders of older shows do the same.

Knobs that turn round and round without an end, and faders that send pitch bend, are not supported
yet.

Quicker: right-click any parameter slider or switch (Master, Music level, a surface's
Opacity, Level and Visible, a projector's colour and blend, a source's speed, a room effect's
tuning, the ambient brightness and each piece's and layer's, and the sliders of a banner, a
glow, a pet, an illusion, a widget and the status and now-playing panels) for **Reset to default** (one undo step), **MIDI Learn** (over the slider's own
range), **Camera Learn (zone / gesture)**, *Clear MIDI binding* and *Clear Camera binding*
when something is tied to it, and **Copy OSC path**. Master's menu also has *Master to 0%
(black)*, and both it and the top bar's *Blackout* button (with *Toggle blackout*, *Hold
wall snapshot* and *Master to 0%*) have *Fade master to black* and *Fade master back*: Master
down over three seconds and back to where it was, live in show mode, stopped wherever it is by
a hand on the fader. The output pill has *Open all placed windows*, *Identify all* and *Stage
Layout*.

## Undo and what is moved live

**Undo takes back what you edited. A value that a controller, a phone, the desk or a cue has moved
since stays where it is now.** Redo does the same.

So you can undo a surface you added an hour ago, and the faders of this evening stay where the hands
on them left them. If you set a value yourself and a controller moved it after that, Undo leaves it
too, and the status line says so: *Undone. Logo opacity stays as it was set live.* If you set it after
the controller did, it is your edit, and Undo puts it back to where the controller had it. A film
that plays goes on playing.
