---
id: words-and-ways-found-by-the-tryout-review
title: One check with three names, developer words on screen, and the phone remote three levels down
status: open
priority: 2
area: ui
files: []
depends: []
added: 2026-12-22
---
Found by the review of tryout/ on 2026-12-22, read from the code, not run. (1) One check has three names: 'Check position' (guide), 'Did it move?' (the button), 'Check with the camera': one name everywhere, in one-word-for-one-thing. (2) Developer words on screen: 'Speak aloud (TTS)', 'Copy Companion API URL', 'Inbound webhooks (/api/hook)', 'OSC: /ambient/night', 'Subwoofer (<80 Hz)', 'Crossfading 400 ms', 'Second view': plain words first, the technical one behind 'Show technical details' (quiet-screen-until-you-ask). (3) The phone remote is three levels down (Perform, Control, Phone remote) and Speakers are in Settings, while most phone features sit under Room, More, then a group: a lot of taps in the dark. (4) The phone page says 'Phone Pocket' in messages while the group is 'Kept on this phone'; 'Wall item', 'Arrange & surface', 'Paste & Send Clipboard' are in another voice. (5) Blackout needs a hold on the bedside page and one press elsewhere: say 'Hold for blackout' there. (6) Joining a Wi-Fi camera's own network drops the laptop's home Wi-Fi with one adapter and nothing warns first. (7) Capitals are not consistent: 'Add Follower', 'Save room as Atmosphere', 'Wall Buttons', 'Path Light' beside sentence-case labels. (8) The guide disagrees with the app in docs/get-started/window.md and docs/rig/controllers.md (see docs-dead-labels-and-the-list-that-excuses-them, which is fixing those). UI/UX: this whole task is wording and placement; every renamed control keeps its accessible name in step and its UI tests follow. Split when taken: wording (1, 2, 4, 5, 7) in one change; placement (3) and the Wi-Fi warning (6) each their own. Done: a UI test finds each new label; grep finds none of the old ones in crates/, docs/ or tryout/.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
