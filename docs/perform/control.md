---
updated: 2026-12-30
related: [../reference/osc.md, ../reference/shortcuts.md, ../interactive/phone-remote.md, console.md]
---
# OSC and MIDI

Run the show from a fader box or from another program.

There are three ways: the keyboard, a box with faders and buttons (**MIDI**), and another program (**OSC**). All
three are on the **Control** tab, on the right in **Perform**. For a phone, see
[Phone remote](../interactive/phone-remote.md).

## The keyboard

It is always on. `Space` is GO, `B` is Blackout and `?` lists the rest. The keys that work during a show are in
[Go live](go-live.md#keys-that-work-while-live).

## OSC

OSC is how other programs send lumap small messages such as "master to half". Programs that use it:

- **QLab**, on a Mac, which runs sound, light and film from one list;
- **TouchOSC** and **Lemur**, apps with buttons and faders you lay out yourself on a tablet or phone;
- **Bitfocus Companion**, for boxes of little buttons like the Stream Deck. (It has nothing to do with lumap's own
  [AI Companion](../interactive/companion.md).)

Two words you need. An **IP address** is the number by which a computer is found on your network. For a program on
the same computer it is always `127.0.0.1`. A **port** is a numbered door of the computer: the other program must
send to the number lumap listens on.

### Send your first message

1. Open the **Control from other apps (OSC)** card.
2. Look at **OSC port**. lumap listens on 9000 from the start. If the card says that it is not listening, press
   **Start listening**.
3. If the other program is on another device, such as a tablet, tick
   **Accept messages from other devices on this network**. Without it, only programs on this computer are heard.
4. In the other program, type this computer's IP address and the port.
5. Press **Copy /cue/go**, and paste it into the other program as the address to send.
6. Send it.

You should see the show go to its next cue, and the number of messages on the card go up.
Blackout and transport messages (`/show/blackout`, `/cue/go`, `/cue/<id>/go`, `/cue/back`,
`/cue/stop`, `/cue/pause`, `/cue/resume`) run first and are never dropped behind a fader flood.
Repeated fader updates to the same address collapse to the newest value.

If a message is mistyped or refused, the status bar (and the live screen's status line, never the
projector) shows how many were refused and the last one in words. Click it to open the list (and
**Clear list** empties it). The sender receives `/lumap/error` with the same sentence.

lumap remembers the port. **Stop listening** closes it, and it stays closed until you start it again.

**Warning:** with that tick, every device on the network can press GO and black out the wall.
Starting or stopping a show recording over OSC is allowed only from this computer (`127.0.0.1`),
never from the network. Use the tick only on a network that is yours, not on the guests' Wi-Fi.

### The addresses most shows use

```text
/cue/go
/cue/opening/go
/show/blackout 1
/show/master 0.5
/surface/wall-left/opacity 0.4
```

The number after an address is the value. An address with nothing after it means "yes". Some values are words, and a
colour can be a **hex colour**: six letters and numbers for red, green and blue, such as `#F5A524` for amber. Every
address, with an example, is in [OSC addresses](../reference/osc.md).

### Send changes back

**OSC feedback** keeps the other side in step: when a value changes in lumap, the fader on the tablet moves too.

1. In **Send changes to (address:port)**, type the other device's address and port, such as `192.168.1.20:9001`.
2. Press **Send changes back**.

When the cue changes, lumap also sends `/cue/active` and `/cue/next` with the cue ids (or empty
when there is none) so a control surface can follow along.

To turn it off, empty the box and press the button again.

**A message lumap refuses** is not silent. The status line says how many and why, for example
*1 OSC message refused. Last: /surfce/wall/opacity is not an address lumap knows*, after what it
said already, and the same sentence goes to the *Send changes to* address as `/lumap/error`, at
most once a second. Sending a value that is set already is not refused.

**Blackout comes first.** `/show/blackout` runs before anything else that is waiting and is
never thrown away, however many fader values a controller is sending. Of several sent at once
the last one counts. GO, Back, stop, pause, resume and seek do not wait behind them either, and run
in the order they were sent.

## MIDI learn

**MIDI** is the language that fader boxes, pads and keyboards speak. **MIDI learn** ties one of their controls to
something in lumap.

1. Plug the controller in, and open the **MIDI** card.
2. Press the **Connect** button that shows its name. If there is none, press **Refresh MIDI ports**.
3. Choose a **Learn target**: what the control is to move.
4. Press **Learn fader**, **Learn button** or **Learn switch**.
5. Move or press the control.

You should see the control in the list under "Mapped controls". It is saved in the show.

| Kind | Use it for |
|---|---|
| **Learn fader** | Levels, such as Master. **Fader from** and **Fader to** set the values at its two ends |
| **Learn button** | Things that happen once, such as GO |
| **Learn switch** | Things that are on while you hold it, such as Blackout |

**Forget** removes one control. **Cancel learn** stops waiting for one. For something that is not in the list, open
*Details: any address* and type its OSC address in **Learn address**.

If the controller is pulled out, the MIDI card says **Controller unplugged** and lumap connects it
again by itself (**Controller back**) when it is plugged back in, in every workspace and during a
show. One you disconnected yourself stays off.

## The quick way: right-click

Right-click a slider or a switch, such as **Master** or a surface's opacity.

| Choose | What it does |
|---|---|
| **Reset to default** | Puts the value back |
| **MIDI Learn** | Waits for a control and ties it to this slider |
| **Camera Learn (zone / gesture)** | Ties it to a place in the room or a sign with the hand |
| **Clear MIDI binding**, **Clear Camera binding** | Unties it, when something is tied to it |
| **Copy OSC path** | Copies its address for another program |

On **Master** there are three more: **Master to 0% (black)**, **Fade master to black** and **Fade master back**. The
fades take three seconds and work during a show too. A hand on the fader stops them.

On **Blackout**, **Hold the wall** freezes the picture and **Let it follow again** lets it go.

While the show is live, nothing new can be tied.

## Undo and what is moved live

**Undo takes back what you edited.** A value that a controller, a phone or a cue has moved since stays where it is
now. Redo does the same.

So you can undo a surface you added an hour ago, and the faders of this evening stay where the hands
on them left them. If you set a value yourself and a controller moved it after that, Undo leaves it
too, and the status line says so: *Undone. Logo opacity stays as it was set live.* If you set it after
the controller did, it is your edit, and Undo puts it back to where the controller had it. A film
that plays goes on playing.

What a cue set goes with the cue: undo the step that made the cue (*Make the show*, for one), and what
it had set goes back too, unless a hand or another cue has moved it since.

## If it goes wrong

- [OSC messages do not arrive](../reference/troubleshooting.md#osc-messages-do-not-arrive)
- [A MIDI controller is not listed or stops answering](../reference/troubleshooting.md#a-midi-controller-is-not-listed-or-stops-answering)
