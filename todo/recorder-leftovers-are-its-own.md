---
id: recorder-leftovers-are-its-own
title: The recorder tidies only files it made, and a long film is not called a dead disk
status: open
priority: 2
area: record
files: [crates/lumap-sources/src/recorder/files.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. Leftover cleanup matches any *.recording.mp4 in a folder the person chose and takes a card pull's part file for a leftover (recorder/files.rs 216-259, card_film.rs 140). A long film is reported its disk stopped answering and gets no music (recorder/mod.rs 527-543: set killed only when something was killed). A film loses its show's music when the setlist swaps shows (app record/app.rs 90-97). A recording that moves folder is cropped twice (recorder/writer.rs 502-509). Session tests delete every *.wav in the machine's temp folder (voice.rs 700-708, 950-962): use a folder of their own. Also: SetParam /record/start from MCP or the Assistant starts a recording though the rights table says never for the companion.

## Checked against the bar (2026-12-22)

This is a review's list of six separate faults. Each is small; together they are more than one
change should carry, and one of them (the last) is about rights and needs a second reviewer.

Where it lives (seen by grep, 2026-12-22): `crates/lumap-sources/src/recorder/` (`files.rs`,
`card_film.rs`, `mod.rs`, `writer.rs`, `tests.rs`), `crates/lumap-app/src/editor/record/app.rs`,
the OSC addresses `/record/start` and `/record/active` in
`panels/steps/osc_addresses.rs` (121, 134). `voice.rs` was not looked for: find it by grep for
the `*.wav` cleanup before starting. Line numbers are from 2026-12-20.

What a person meets, and what they should meet instead:
1. Leftover cleanup: lumap deletes or renames any `*.recording.mp4` in the folder the person
   chose, also one they put there, and a card pull's part file. It must touch only files it
   made in this or an earlier run (a marker beside the file, or its own name pattern), and
   never a file that is still being written. Deleting someone's film is the worst case here.
2. A long film: the person reads that the disk stopped answering, and the film has no music.
   It should finish, with music, and say "Finishing the recording" until it has.
3. Setlist: a film made across a change of show keeps the music of the show it started in.
4. A recording that moves folder is cropped once.
5. Tests use a folder of their own, never every `*.wav` in the temp folder (a developer's own
   files are at risk today).
6. `/record/start` from MCP or the Assistant must be refused, as the rights table says
   ("never for the companion"), with an answer the caller can read. Decided (D2): a recording
   starts only from a person (a key or button on this computer, or the owner's phone link),
   never a hand sign, a guest link, OSC from the network or an AI.

UI/UX: no new controls. The words that change: (2) no false "disk stopped answering"; (6) the
Assistant or companion says "I am not allowed to start a recording. Press Record now in
Perform, or R." Nothing changes on the wall.

Done looks like: one test per item through the recorder's real entry (`Recorder` with
`FakeEncoders`): a foreign `x.recording.mp4` survives a start; a film longer than the limit
finishes with music; a setlist swap keeps the music; a moved recording is cropped once; the
session tests leave a planted `other.wav` alone; an MCP `SetParam /record/start` is refused.
CHANGELOG line under fixes; `docs/perform/recording.md` if any sentence there is now wrong.

Split when taken: A. items 1 and 5 (files lumap must not touch); B. items 2, 3 and 4 (the
film itself); C. item 6 (rights; reviewed by someone who did not write it).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D2 decided and written into item 6: a recording starts only from a person; the rule is stated in keys-that-act-in-a-live-show.

Note (2026-12-22, worktree-agent-aaf1aa1de2ffaefd1): 2026-12-22, by reading, for item 6: OSC may no longer start a recording (run_osc in state/osc_queue.rs refuses what starts_a_recording in state/control.rs says could). Still starting one without a person, against D2: MCP and the Assistant (SetParam); Camera learn, whose list offers /record/toggle for a zone or a hand sign (panels/steps/watch.rs, sent by live_camera.rs through handle_control); a rule whose action is /record/start (rule_param in state/rules.rs), which an OSC /notify or GO can set off. The Show role's phone link may also set /record/ (lumap-control web/roles.rs), and D2 says the owner's link.
