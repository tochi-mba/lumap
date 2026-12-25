---
id: look-sing-to-the-door
title: New look: Sing to the door, and sand draws the note
status: open
priority: 1
area: library
files: [crates/lumap-core/src/looks.rs]
depends: []
added: 2026-12-21
---
Grains of light on a door or panel gather into the pattern of the note you sing or play (Chladni figures: the still lines of a vibrating plate), and burst into the next when the note changes. The mic only, so there is no camera delay. Each surface has its own shape and so its own patterns. Says once that the microphone is on and that sound stays here. Music works too; in silence the last pattern settles slowly. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** nothing of it is in this tree ("Chladni" was not found by grep in crates/). The work is on a local branch on the owner's computer (see the note below); it must be pushed before anybody else can take this. A new look needs: a `GeneratorKind` in crates/lumap-core/src/project/source_types.rs and generators.rs, one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (`the_docs_count_the_looks_right` pins 59: change README.md, docs/design/looks.md and site/index.html with it), and its drawing under crates/lumap-sources/src/generator/. There is no live microphone reader in the tree; todo/light-blow-it-out.md wants one too: one reader for both.

**On the wall:** thousands of small grains of pale light scattered over the door, on black. Sing or play one held note and the grains run together into lines and loops: the still lines of a plate ringing at that note. Change the note and they burst apart and settle into the next figure. A low note gives a few broad lines, a high one a fine net. Each surface's own shape gives its own figures.

**Starts and ends:** it begins as scattered grains at rest. A figure forms over about a second after a note is held. In silence the last figure settles slowly and stays. It has no end.

**Music and people:** the microphone hears the room: a voice, a guitar, a speaker. No camera, so no delay. Music works too. With several people singing the loudest note wins. With no microphone it follows the show's own music or the computer's sound; with none of those it draws slow figures by itself, so the tile is never dead.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter, a tile "Sing to the door" with a picture of grains gathered into a figure. Blurb: "Sing a note and sand of light draws its pattern. For a door or a flat panel."
- The microphone, said once, before it opens: "Sing to the door listens through this computer's microphone while it is on the wall. The sound stays on this computer: nothing is saved or sent." **Allow the microphone** / **Use the music instead**. The answer is kept (the "consent book" of the note below) and can be changed in the look's settings and in Settings.
- While it listens the editor shows it in words ("Microphone on: Sing to the door"). Off the wall, the microphone closes.
- Mistakes, each with a next step: no microphone: "No microphone found: following the music instead". Windows refused it: "Windows did not let lumap use the microphone. Allow it in Windows' privacy settings, then press Try again." Too quiet: "Sing louder or come closer" after ten seconds of nothing, shown in the editor, not on the wall.
- Talking must not move the door: the note below says it still does 75 % of the time. That is the open fault and it decides "done".
- Dial: "How easily it answers". One press puts it on; one undo takes it off.
- Live show: a source like any other; Blackout covers it; nothing of the editor on the wall. In a live show the microphone pill stays visible in the editor.
- Phone remote: nothing new.
- The cases the to-do's last sentence lists, each to be written down as tried, with what happened: several controllers, no controller, no camera, in the effect kit, on a dark wall, and left running for hours (no drift, no memory growth).
- Spoken names for the question's two buttons and the dial.

**Safety:** grains are pale, never full white, on black. The burst when the note changes is movement, not brightness: the frame's total light may not step by more than a small share in one frame, and never three times a second (a singer who wobbles between two notes must not make it flicker: hold a figure at least a third of a second). It must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed`.

**Frame time:** 8 ms a frame at 960x540 with the default number of grains, measured in a release build over 600 frames (median, worst, first frame apart), the microphone's work on its own thread. Give the number of grains that still holds 8 ms.

**Privacy:** it opens a microphone. The note below already asks for an independent privacy review before merging; the reviewer reads what leaves the microphone's thread (a note and a loudness, never samples).

**Done looks like:** recorded-shape clips in a test: a held note forms its figure within a second, a change of note changes it, and speech, a door slam and silence do not (speech under 5 % of the time, against 75 % now); a UI test presses the tile, answers **Use the music instead** and finds the microphone unopened, then allows it with a fake microphone and reads the pill; renders of three notes on a door and on a wide panel were looked at; the six cases above written up; docs/design/looks.md; CHANGELOG.md "New look: Sing to the door".

**Split when taken:** 1. The figures and the grains, driven by a note given in a test and by the show's music (no microphone). 2. The microphone reader with its question, pill and review. 3. Telling a sung note from talk.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/sing-to-the-door at 23355f1f in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example sing_sheet), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Opens the microphone behind the consent book: needs an independent privacy review before merging. Talking still moves the door 75 % of the time.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
