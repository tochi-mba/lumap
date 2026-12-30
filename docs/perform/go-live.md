---
updated: 2026-12-30
related: [go-live-check.md, when-something-fails.md, console.md, cues.md, ../developers/film-kit.md]
---
# Go live

Check the show, lock the editor and open the projectors.

## In short

1. Press **Go live** in the top bar, or `F10`. A sheet lists what the show needs.
2. Press the button beside a line that is not ticked, to put it right.
3. Press **Go live now**, or `F10` again.

To stop, press `Escape` twice within two seconds.

The sheet is called *Before you go live*, or *Ready to go live* when every line is ticked. The
lines are advice: when some are not ticked the button says **Go live anyway**, and it always works.
**Not yet** closes the sheet.

## Before you go live

The sheet has one line for each thing the show needs. lumap shows only the lines that matter for your
show: the camera lines come with a scanned room, the film line with a film, and so on. The ones that
need you come first, most with a button that puts them right.

[The go-live check](go-live-check.md) has every line, what it means and what its button does.

## What happens when you go live

- Editing is locked, so nobody can move a surface by mistake.
- Every projector that is on opens on its display. One that is off opens black if it has a display to
  itself, so a cue can light it later. If not, it stays dark, and the status line says so.
- Test patterns and guide lines come off the wall.
- If a built-in room game is playing, lumap asks **End the game and start the show?** before
  entering show mode. **End game and start show** ends the game and starts the show; **Keep playing** or `Escape`
  cancels and leaves the game running. Blackout (`B`) still works while the question is open,
  and `Space` does not dismiss it.
- Unsaved edits are written to a draft.
- [Perform](console.md) stays on the screen, under the **LIVE LOCK** bar.

You can also start live from a terminal, with `lumap show project.lumap.toml`.

## The live console

- **The LIVE LOCK bar**, at the top: the show's name, **BLACKOUT** with *Press B to bring the light
  back* when blacked out, **Put it back** for a bumped projector, **Record show**, **Hands on** /
  **Hands off**, **Practice wall** and **Unlock editor**.
- **The safety bus:** **GO**, **Back**, **Stop all** (works after a GO by hand too, so a bumped projector can be stopped before **Put it back**), **Take it back** (for 10 seconds after Stop all), **Start again from here** (after that, with the **Show position** scrub), the countdown, the clock, the fade bar,
  **Blackout**, **Master**, **Music level** and the sound meter. The [console page](console.md) explains
  each.
- **The health pills:** projector, camera, MIDI, OSC, remote, sound and power. Under them is the last
  message from a controller, so you can see a fader arrive.
- **On the left:** the cues. **GO** or **Play** on one works. Storing and editing wait for the unlock.
- **In the middle:** the picture of every projector, large.
- **On the right:** **Ambient & sound**, **Ambient level**, a button for each
  [big moment](../design/room-effects.md#big-moment-now) on the wall, the songs, the **Setlist** and
  the phone remote with its QR code.
- **At the bottom:** how many projector windows are open, and *Smooth* or how many pictures were missed.
- **If a projector is unplugged mid-show:** a persistent notice stays on the laptop console (with a warning icon and **Dismiss**) until you dismiss it or plug the projector back in. It never takes focus and never appears on any projector.

![The go-live check sheet listing show readiness lines before locking the editor.](../images/studio-redesign/golive.png)

## Keys that work while live

| Key | What it does |
|---|---|
| `Space` | GO: fades to the next cue. After Pause, resumes from where it paused instead of skipping |
| `B` | Blackout on and off, whatever dialog is open on the laptop. The songs and the ambient sound go silent with it, and run on |
| `H` | Turns hand signs on or off. Zones and Blackout still work |
| `A` | The ambient scene now, or away, when the show has one |
| `M` | The ambient sound on and off. The songs play on. The change is kept in the show |
| `R` | Starts a recording. Press it twice to stop one |
| `E` | [Big moment now](../design/room-effects.md#big-moment-now) |
| `?` | The list of shortcuts |
| `Ctrl+S` | Saves the show |
| `Ctrl+Shift+M` | The practice wall, on and off |
| `Ctrl+Z` | Brings back paint that was just wiped, and nothing else |
| `Escape` twice | Leaves show mode |

`F10`, `Ctrl+K`, the number keys, New, Open and Save as wait for the unlock. While one of lumap's own
games runs, the game has the keys: `R` starts it again and `Space` launches. `B`, `?`, `Escape`,
`Ctrl+S` and `Ctrl+Shift+M` still work as above. `A`, `M` and `E` do not, and `R` does not record.

In a live show, `B` always turns the wall black and `B` again brings it back, whatever is on the
laptop's screen. Held keys do not repeat for `B`, `Space` or `Escape`.

## Leave show mode

Press `Escape` twice within two seconds. Or press **Unlock editor**, then
**Tap again to unlock editor**.

The projectors stay open and the show plays on. You are back in the editor.

If you press the window's own X, lumap asks: *A show is running*. **Keep running** goes back.
**Stop show & close** ends it. X pressed again within three seconds closes at once. To never be asked,
tick **Allow closing while a show is running** in Settings.

## What is saved while live, and what is not

| What was changed during the show | Is it kept? |
|---|---|
| A projector's own settings, from a phone or a controller: brightness, blend widths | Yes, by itself, about two seconds after the last change |
| The ambient scene and its sound, also with `M` | Yes, by itself |
| Automation rules | Yes, by itself |
| Master, Blackout, Music level, a surface's opacity | No, unless you save, during the show or after it |
| Edits you made before you went live and did not save | They wait in the draft until you save |

This needs a show that has a file. In one that was never saved, `Ctrl+S` gives it one without asking.

**Warning:** before you save, lift the **Blackout** and bring **Master** back up. A save writes them as they are at that
moment, so the show would open dark the next time.

## The displays stay on

While a projector window is open, lumap keeps the displays from going to sleep and the computer from
locking itself. This works on Windows and macOS. On Linux, turn screen blanking off yourself. A lock
that a company forces after a fixed time is not lumap's to prevent.

## If the computer sleeps

A lid closed by mistake does not run the show without you. While the computer sleeps, or something holds
lumap up for more than two seconds, the show stands still. Then it goes on from where it was: the look,
the film, the fade, the song and any countdown. The status line says for how long nothing was drawn.

What belongs to a time of day keeps to the clock: clocks on the wall, quiet hours and timed rules. A
computer screen shown on the wall is covered when the computer wakes. Uncover it when you want it seen.

To move on, press **GO**, or drag **Show position** to where the show should be.

If something else goes wrong, see [When something fails in a show](when-something-fails.md). For a film
made in another program, see [The film kit](../developers/film-kit.md).
