# The Perform pages, written again

Words only. No code was changed, no cargo command was run, and no app was opened.

## Files changed

- `docs/perform/`: beat-cut, console, control, cues, go-live, music, party, recording, self-running-list,
  setlists, show-maker, when-something-fails (all twelve rewritten).
- `docs/perform/go-live-check.md`: new. The check as tables, split out of go-live.md for length.
- `docs/nav.json`: one entry for the new page.
- `todo/docs-rewrite-perform-pages.md`: cut down to what is left.

The website was NOT made again: `site/docs.html`, `site/docs/`, `site/sitemap.xml` and
`docs/reference/glossary.md` are stale until `cargo xtask docs` is run.

## Tests written

None: these are pages. The lead must do this first, or `check-site-docs` fails: delete the eight
lines listed under "Second reading" from `docs/ordinary-names.txt`. No page and no screen says them now. (The writer was told to stay out of that file.) Then run:

    cargo xtask docs
    cargo xtask check-site-docs
    cargo xtask check-docs
    cargo xtask check-em-dashes
    cargo xtask site
    python3 scripts/todo.py check

A rough Python copy of the label, name, link and length checks was run over docs/perform/ and found
nothing. It is not the gate.

## To check by hand in the app

- Go through each numbered list once with the app open: cues, self-running-list, music, show-maker,
  control (OSC and MIDI learn), setlists, recording, beat-cut, party, console (the countdown).
- Press `F10` with a show that has faults. Each line that comes has a row in go-live-check.md, and the
  button is the one the row names.
- Go live and try each row of "Keys that work while live".

## To check on the real rig

- Pull a projector's cable, a controller and the camera during a show: is it as when-something-fails.md says?
- **Put it back** on the LIVE LOCK bar after **Stop all**, with a bumped projector.
- Record with two cameras and the sync flash, then make a beat cut.

## Decisions that are not in the app yet

The pages say what the app does today. Where the decisions of 2026-12-22 differ:

| Decision | Today, and on the page |
|---|---|
| D3: `M` mutes all sound and is not saved | `M` switches the ambient sound only, and the change is kept in the show |
| D3: Blackout leaves the music playing | Blackout makes the songs silent; they run on unheard |
| D3: a game restart is a hold, not `R` | `R` starts the game again at one press |
| D3: `K` for lyric markers | No such key |
| D3: `R` starts a recording and says so | `R` starts it at one press; live, a second press within two seconds is needed to stop |
| D2: no recording from OSC or a hand sign | `/record/start`, `/record/stop` and `/record/toggle` work over OSC. control.md and recording.md say so since the second reading |
| D6: black after a lost graphics card, and "Carry on from here?" | The desktop can show for some seconds, and the show comes back live by itself |
| D10: a saved spot is a "Place" | The app says "room spot", and so do the pages |

## Least sure of

- That Windows shows the desktop, and for how long, while lumap restarts: carried over from the old page.
- That the 1920x1080 film size is tried for USB cameras only, and the size choice as a whole: old page.
- "Nothing until you ask" for a projector bumped during a live show: read from the lock bar and the check,
  not from every place that watches the camera.
- Which display party windows take, and that Windows asks about the network: old page.
- Typical tempos in show-maker.md (about 70 and 120) are general knowledge, not from the code.
- That `Ctrl+S` during a show writes Master, Blackout and opacities as they stand: read from `save_as`,
  which copies the whole project; not tried.
- "Looks out of focus get aurora": old page.

## Left on the to-do

The pictures and their callouts (they wait for `docs-screenshots-five-workspaces`), and five uneven labels
in the app.

## Second reading

By a reader who did not write the pages, from the source only. No cargo, no app.

**Checked.** Labels, buttons, keys, numbers and behaviour of the thirteen pages against `crates/`, hardest on the
live keys, Blackout, what is saved live, the go-live check, recording, OSC and "when something fails". The rules
of `check-docs` and `check-site-docs`, read in `xtask/` and run as a rough Python copy on this tree and on the
base. Links and anchors into these pages from other pages, the app's help and `docs/nav.json`: all resolve. The
new page's front matter, title and place in the menu: fine.

**The four carried-over statements**

| Statement | Settled |
|---|---|
| The desktop shows while lumap restarts | Holds, as "can": the old process ends with its windows before the new one opens them. The table now says "Often" |
| 1920x1080 only for USB cameras | Holds: `shot_sizes` is reached only when the camera is no phone or action camera (`editor/record/film.rs`). Reworded |
| Out-of-focus surfaces get aurora | Holds: `autoshow/mod.rs`, `layer`, swaps every thin look for `AURORA`. Reworded: other looks stay |
| Party windows and the Windows network question | Windows: hold (`place_the_party`). The network question is not in the source: cut, with a link to Troubleshooting instead |

**Fixed** (line numbers after the change)

- go-live.md:61: Blackout silences the ambient sound too.
- go-live.md:74: keys that a running game leaves, and those it takes.
- go-live.md:76: in a projector window only `Space`, `B` and `Escape` work.
- go-live.md:97: a save after the show writes Master and Blackout too.
- go-live.md:102: warning: a save with Blackout on makes a show that opens dark.
- go-live-check.md:10: the line about a computer screen comes last, not first.
- go-live-check.md:44: the quick check runs once a show, and needs an open projector window.
- go-live-check.md:83: not every line with a button has a **?**.
- when-something-fails.md:16: lumap can move the picture itself in a quiet ambient hour, when that is switched on (also said in the section).
- when-something-fails.md:30: the third limit; and after the last restart the wall does not simply stay as it is.
- when-something-fails.md:56: a way out when neither button can be pressed (see below).
- when-something-fails.md:19: only files on this computer are tried again.
- console.md:27: Blackout, as above.
- console.md:33: the small monitors are there only before live.
- console.md:38: the projector pill is there only while live.
- control.md:34: lumap listens on 9000 from the first start, so there is no **Start listening** to press then.
- control.md:46: warning: the tick lets everybody on the network run the show and the recording.
- recording.md:20: **Test shot** is grey during a live show.
- recording.md:44: a controller can start and stop a recording at one press, also live.
- recording.md:95: where a film goes on when its disk is gone.
- recording.md:104: which cameras get the bigger picture.
- show-maker.md:77: see above.
- party.md:36: see above.
- party.md:67: it can still open a camera, to record, when every live show is recorded.

**`docs/ordinary-names.txt`: delete these EIGHT lines** (not three). `check-site-docs` fails on each with "is on
no page and no screen now". The first three were labels of the old pages; the last five stood only in their
italics.

    Countdown (s)
    Gap (s)
    Master to 0%
    Next
    Power
    Remote
    Show 2 starts in 5 s
    Wide

At this commit they are lines 490, 805, 1138, 1253, 1496, 1616, 1865 and 2420. Match the whole line, and let the
gate confirm the list: it was found with a copy of the rules, not the gate.

**For the lead: a likely fault in the app, not in the pages.** In a list run by hand, after GO on any cue but the
last, **Put it back** is grey ("Stop the show first") because `show_has_the_room` counts `cues.since`
(`state/ambient.rs`), while **Stop all** is grey too ("Nothing is running") because the bus looks only at the
transport, the fade and the countdown (`steps/bus.rs`). So nothing on the live screen frees the wall. The page
gives a way round by the editor. Try it on the rig, then make a to-do.

**Could not be decided by reading**

- How long the desktop shows during a restart, and whether Windows shows it at all.
- Whether the way round for **Put it back** works on a real wall.
- The tempos 70 and 120, and that Bitfocus Companion, Lemur and QLab are as described: general knowledge.
- self-running-list.md says cues can be changed "while the show plays". That is in the editor, not while live.

**Tests:** none in this change, so nothing to fail without it.

**Verdict: ready for the lane**, once the eight lines are deleted and `cargo xtask docs` is run.
