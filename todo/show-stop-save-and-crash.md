---
id: show-stop-save-and-crash
title: Show: Stop can be taken back, saving never keeps a blackout, and a crash comes back live
status: open
priority: 1
area: app
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. 'Stop all' cannot be taken back: the scrub and Resume are refused once stopped (state/music.rs 300-305, 400) and GO jumps the song to the next part; Space after Pause skips to the next part (music.rs 90-91). Ctrl+S during a show, or Save at closing after one, writes the live state into the file: blackout, faded-out layers, paused films (session.rs 121, project/mod.rs 219, control.rs 158); /output/.../enabled sent live is written too. A restart during a party returns the person's own show, not live (comeback.rs 32); a non-graphics panic ends the show with the desktop on the wall (recover.rs 189); a resumed cue restarts from its start after 25-30 s frozen (recover.rs 59, watchdog.rs 16). A projector unplugged mid-show is one line of small grey status the next status replaces (displays.rs 320, show_mode.rs 363). Keep this show pressed early keeps the placeholder; the show made to the songs replaces it without marking it unsaved and the end asks nothing (party.rs 601, 618; session party.rs 418, 390, 236). A cue stores levels only: no address for a surface's content, level, master or blackout (cues.rs 127; see cues-remember-each-lamp). Split when taken: stop/resume; save writes the show as designed, not as it stands live; recovery holds black, not the desktop, and resumes at the clock; unplug is a notice that stays; Keep this show keeps the show on the wall.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
