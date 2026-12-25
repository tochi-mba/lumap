---
id: a-programs-question-does-not-open-the-microphone
title: A program's question does not open the microphone without the name or the button
status: open
priority: 1
area: security
files: [crates/lumap-session/src/state/companion_mic.rs, crates/lumap-core/src/companion/privacy.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by reading the code, not run, while closing camera-opened-by-overheard-talk-after-an-alert. A program that posts /api/companion/say with the mood alert makes the companion ask something; Editor::sync_question_and_face then opens the 6 second follow-up window, and decide_utterance passes on any speech heard in it, without the companion's name and, in hold-to-talk mode, without the button. The words go to the program as a user_speech event and as a message, and it can ask again and again. The camera's picture no longer follows from it, but what people in the room say still does. Wanted: only a question lumap asked because of a person's own words opens the window; after a program's question the companion waits for its name or the button. Done: a test posts the alert over the remote with the microphone open, in both modes, then overheard talk, and no user_speech event is made; an answer to lumap's own question to a person ('the left shelf') still works without the name. Security: built, tested and read by someone who did not write it before it lands.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
