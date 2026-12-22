---
id: make-the-show-gives-back-what-it-took
title: Make the show: your own surfaces are as they were when it is removed, and it asks before it loses edits
status: open
priority: 1
area: music
files: [crates/lumap-core/src/autoshow/mod.rs, crates/lumap-core/src/autoshow/rebuild.rs, crates/lumap-session/src/state/beat.rs, crates/lumap-session/src/state/music.rs, crates/lumap-app/src/editor/panels/steps/beat_strip.rs, crates/lumap-app/src/editor/panels/steps/soundtrack.rs, crates/lumap-session/src/state/undo_live.rs, crates/lumap-core/src/soundtrack.rs, crates/lumap-session/src/state/new_show.rs, crates/lumap-session/src/state/session.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Blocker. Every scene cue writes opacity 0 to the user's own surfaces unless keep_surfaces is on, and it defaults to off (lumap-core autoshow/mod.rs 783, 902); the switch sits in the Beat & energy card, which is not drawn without songs (beat_strip.rs 35), so a silent show can never keep them. After the show has run the surfaces stay at 0: Remove made show says 'Your own surfaces and cues are as they were.' (state/music.rs 836) but restores nothing; Undo keeps cue-moved values by design (undo_live.rs 105); Save writes them (session.rs 121) - confirm with a test first. Make the show again discards every edit to made cues without asking (mod.rs 753); moving a surface afterwards leaves the looks at the old corners and the show is not marked out of date (beatmap.rs 648). Music over 60 minutes is cut with a fade while the box says 'As long as the music (90:00)' (mod.rs 737, music.rs 856). Songs can be dragged or removed while it listens and the old order's score is stamped as current (soundtrack.rs 106, new_show.rs 192). Done: what the user's surfaces were is kept and put back on Remove and on stop; Keep my surfaces is asked at Make the show, always visible; remaking asks when cues were edited by hand; the list is held while listening; the hour limit is said or lifted; tests for each.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

Where it lives, found by grep on 2026-12-22 (the line numbers above have moved; the files are
now in the front matter): the show maker in `crates/lumap-core/src/autoshow/mod.rs` and
`rebuild.rs` (`keep_surfaces`); `set_keep_surfaces` in `crates/lumap-session/src/state/beat.rs`;
the switch in `crates/lumap-app/src/editor/panels/steps/beat_strip.rs`; `make_show`, the
removal and its sentence ("The made show is gone. Your own surfaces and cues are as they
were.") in `crates/lumap-session/src/state/music.rs`; the buttons "Make the show", "Make the
show again" and "Remove made show" in `crates/lumap-app/src/editor/panels/steps/soundtrack.rs`
(also in `cue_menu.rs` and `music_menus.rs`); undo of cue-moved values in
`crates/lumap-session/src/state/undo_live.rs`; the songs in `crates/lumap-core/src/soundtrack.rs`
and `crates/lumap-session/src/state/new_show.rs`; saving in
`crates/lumap-session/src/state/session.rs`.

First step, as the to-do says: a test that proves the fault. Make a show with a surface at
opacity 1, run it, remove the made show, and read the surface's opacity. Everything read "from
the code, not run" above is a claim until a test shows it.

UI/UX.
- "Keep my surfaces" is asked at the moment it matters: beside "Make the show", always
  visible, with or without songs, as a tick box with one line under it: "Your own pictures
  stay on while the made show plays." Off means they are faded out while it plays and come
  back after.
- After the show stops, and on "Remove made show", the person's surfaces are as bright as
  they were before. The sentence that says so must be true; keep its words.
- "Make the show again" after cues were changed by hand asks first: "You changed 3 of the made
  cues. Making the show again replaces them." with "Make it again" and "Keep mine". No edits,
  no question.
- A surface moved after the show was made: the song strip says "The show was made before you
  moved Door. Make it again to follow it." with the button.
- Music longer than an hour: the box must not say "As long as the music (90:00)" and then cut
  at 60. Either lift the limit or say "The first 60 minutes (the music is 90:00)".
- While lumap listens to the songs, the list cannot be dragged or have songs removed; the
  handles are disabled and their hover says "Wait until lumap has listened to the songs".
- Each of these is one undo step. Removing the made show already is; keep that.
- During a show none of these buttons work, as today; the reason is on hover.
- The tick box, the question's buttons and the disabled handles have spoken names; a disabled
  control says why in words.
- Phone remote: nothing new.
- Words to update: `docs/perform/show-maker.md`, `docs/perform/music.md`,
  `docs/reference/troubleshooting.md` ("My pictures went dark after the show"),
  `CHANGELOG.md`.

This changes what happens to a person's own surfaces and their saved file, so it gets a
reviewer who did not write it.

Done looks like: a test for each line of "Done" above, driven through the buttons in
`crates/lumap-app/src/editor/ui_tests/soundtrack_tests.rs` and `music_tests.rs` where a button
exists, and through the editor's own calls otherwise; the save test reads the file from disk.

Split when taken.
1. The proof test, then surfaces kept and put back on stop and on Remove, and "Keep my
   surfaces" at "Make the show".
2. Remaking asks when cues were edited; a moved surface marks the show out of date.
3. The hour limit said or lifted; the song list held while listening.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22 (list audit C4): remaking does not ask. Cues edited by hand are kept and said in one line, as change-this-part-keep-the-rest designs it; do that part there.

Note (2026-12-22, worktree-agent-ad3db44d73073e41b): Surfaces given back on stop, end, remove and in the saved file: written 2026-12-22, not built or run, needs a second reader: see docs/plans/untested/make-the-show-gives-back-what-it-took.md. Still to do: Keep my surfaces beside Make the show; a moved surface marks the show out of date; the hour limit; the song list held while listening.

Note (2026-12-22, worktree-agent-ad3db44d73073e41b): Lead's decisions 2026-12-22 on the second reader's questions, not written yet: (1) Stop also brings the person's surfaces back over 2 s, the same eased rise as the end of the show, never a jump to full (appearing is always eased). (2) 'Stop all' is enabled whenever a made show is holding the person's surfaces dark, also when a made scene holds without following on, so nobody is left with a dark wall and only GO or Remove. (3) The Stop all hover text and the glossary say that the person's surfaces come back. Known gaps left as they are: a hand setting exactly 0 while the show holds 0 is not seen as the person's; a rule that holds a surface's opacity across a scene change is taken for the person's.
