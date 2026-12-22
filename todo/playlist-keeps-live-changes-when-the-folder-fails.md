---
id: playlist-keeps-live-changes-when-the-folder-fails
title: A playlist never drops the live changes of a show whose folder cannot be written
status: open
priority: 1
area: session
files: [crates/lumap-session/src/state/keep.rs, crates/lumap-session/src/state/session.rs]
depends: [autosave-failing-does-not-retry-every-frame]
added: 2026-12-22
---
Decided and found 2026-12-22, by reading, not run. autosave-failing-does-not-retry-every-frame makes a folder that cannot be written be tried again when the show ends or on the person's own Save. The lead decided that a playlist moving to its next show is NOT 'the show ends' (a retry there could hold the change of show), so for a playlist the live changes of the show that just left the wall have to be kept somewhere else, and today they are not always. A first writing of that exists and was read once: commits 7e555b53 and 230a820d on the local branch worktree-agent-af24922895334f7d4 (not in the pull request; start from them or from their plan section 'The last reading' in docs/plans/untested/autosave-failing-does-not-retry-every-frame.md, do not start from nothing). What its reader found, which this task must cure and prove with real runs before it lands: (1) a playlist never offers an earlier evening's safety copy, so that copy counts as somebody else's and this evening's live changes are not kept beside it (safety_copy.rs keep_in_own_folder); for shows already off the wall write_left (keep.rs) tries once, drops the changes and only reports a problem, and closing lumap straight from the show then asks nothing: the changes are lost. The same happens if the settings folder fails too. (2) Earlier::and merges two rounds of the same show with a three-way merge by id: an unsaved change of ORDER (surfaces, cues) from the first round is lost at the next change of show; where both rounds changed a value the later wins without a word; a surface renamed or deleted in round one and moved by a cue in round two comes back in the copy. (3) The copy holds the levels the cues left, so it is offered, and closing asks, though nobody edited; 'It is in lumap's safety copy' can be untrue if the last write there failed. (4) When the live session ends, each waiting show's file is read twice before any write, on the draw thread: a dead share costs up to two time-outs a show, and closing hangs that long. Done looks like: a table of every row (folder unwritable, folder away, settings folder unwritable, lumap closed from the show, power cut) with what is kept where, and one test a row that runs; nothing a person changed live is ever kept nowhere without lumap saying so before it closes; no write to a dead folder on the draw thread during a show; when the folder is truly away and the playlist cannot open its next show, the notice names the safety copy. This is the saving kind: it is built and tested by its own builder with real runs, never written-only, and read by someone who did not write it. UI/UX: plain words, one notice, never a dialog over a live show.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a023d2264b495b5d9): Written 2026-12-22, not built or run: see docs/plans/untested/playlist-keeps-live-changes-when-the-folder-fails.md. The merge of two rounds in the parked commits was not taken.

Note (2026-12-22, last-reader-a023): Last reading 2026-12-22: STOP. A live change the show's file refuses (a projector renamed there on another computer) is lost without a word: put_in only logs it, then write_own_kept (state/keep.rs, the 'or nobody_edited' condition) clears dirty and deletes the copy, and Left::write (state/left_shows.rs) deletes the copy of a show that left the wall. New in 4350804a. Test first: rename the output in the file while live, for both paths. Also skip empty files in both loops over written_places. See the plan, Last reading.
