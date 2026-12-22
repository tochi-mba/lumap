---
id: make-the-show-gives-back-what-it-took
title: Make the show: your own surfaces are as they were when it is removed, and it asks before it loses edits
status: open
priority: 1
area: music
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Blocker. Every scene cue writes opacity 0 to the user's own surfaces unless keep_surfaces is on, and it defaults to off (lumap-core autoshow/mod.rs 783, 902); the switch sits in the Beat & energy card, which is not drawn without songs (beat_strip.rs 35), so a silent show can never keep them. After the show has run the surfaces stay at 0: Remove made show says 'Your own surfaces and cues are as they were.' (state/music.rs 836) but restores nothing; Undo keeps cue-moved values by design (undo_live.rs 105); Save writes them (session.rs 121) - confirm with a test first. Make the show again discards every edit to made cues without asking (mod.rs 753); moving a surface afterwards leaves the looks at the old corners and the show is not marked out of date (beatmap.rs 648). Music over 60 minutes is cut with a fade while the box says 'As long as the music (90:00)' (mod.rs 737, music.rs 856). Songs can be dragged or removed while it listens and the old order's score is stamped as current (soundtrack.rs 106, new_show.rs 192). Done: what the user's surfaces were is kept and put back on Remove and on stop; Keep my surfaces is asked at Make the show, always visible; remaking asks when cues were edited by hand; the list is held while listening; the hour limit is said or lifted; tests for each.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
