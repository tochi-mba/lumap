---
id: lost-device-on-the-real-rig
title: Watch a real graphics device loss on the Windows rig
status: open
priority: 1
area: render
files: [crates/lumap-session/src/recover/lost.rs]
depends: []
added: 2026-12-21
---
Hardware check, owner's rig (2026-12-21). The lost-device restart was never seen on real hardware; CI cannot cause one. Force a driver reset on the rig (for example dxcap -forcetdr) with a show live and confirm the callback fires, lumap starts again with the show and its projector windows, and the cap holds. Decided (D6, owned by show-stop-save-and-crash): the wall holds black while waiting and after the cap, never the frozen picture or the desktop, and the laptop asks 'Carry on from here?' when it is back; check that on the rig. Hiding the projector windows is possible from the UI thread. Rebuilding the device in place needs eframe support.

## Added 2026-12-22 (todo review: UI/UX and what to bring back; read from the code, not run)

Where it lives. `crates/lumap-session/src/recover/lost.rs` (`DeviceLost::report`,
`after_device_lost`, `WHY_LOST`), with the cap in `recover/cap.rs` and the card that tells
the person afterwards in `recover/card.rs`.

This is a hardware check on the owner's Windows rig. An agent cannot do it and must not
operate the projector: it is the owner's to run, each time. What an agent can do is write
the card `tryout/a-graphics-device-loss.md` with the steps below, so the check is one page.

The card, step by step: 1. open a show and go live on the projector; 2. force a driver reset
(`dxcap -forcetdr`, from an administrator prompt); 3. watch the wall and the laptop and note
the time for each of: the wall freezes, lumap closes, lumap is back, the projector window is
back, the show is running; 4. look for "the graphics card was lost" in the log;
5. repeat until the cap stops it, and note what the wall shows then; 6. do it once with
blackout on and check that the wall is still black when lumap is back.

UI/UX: the decision is made (D6: black, then the laptop asks; show-stop-save-and-crash owns it). Write down what was seen against it:
- What the wall shows while lumap is away. Today: the frozen picture, then the desktop. A
  desktop on the wall in front of guests is the worst case; black is the safe one. Hiding the
  projector windows is possible from the UI thread, as the to-do says.
- What the laptop says when it is back, in plain words: "The graphics card stopped for a
  moment. lumap started again and your show is back." and, at the cap: "The graphics card
  keeps stopping. lumap has stopped trying. Restart the computer, then open lumap."
- Blackout must hold across the restart.
- The expert's line: the log names the driver reset and the count.

Done looks like: the card filled in with the times and what the wall showed; a decision on
the wall written here; a new to-do for any code change that decision needs (this one is the
check, not the fix); `docs/perform/when-something-fails.md` and
`docs/reference/troubleshooting.md` say what a person will see. No code is expected from
this to-do, so there is nothing for CI to test.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D6 decided: black while lumap is away, never frozen or the desktop; the laptop asks 'Carry on from here?' and one key says yes. This rig check tests that instead of asking for the decision.
