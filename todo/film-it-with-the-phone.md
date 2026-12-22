---
id: film-it-with-the-phone
title: Film the show with the phone's own camera; lumap lines it up and lays the clean music under it
status: open
priority: 2
area: record
files: [crates/lumap-sources/src/recorder/angles.rs, crates/lumap-sources/src/recorder/takes.rs, crates/lumap-app/src/editor/panels/steps/record.rs]
depends: [long-films]
added: 2026-12-15
---

The plan: Film it with the phone's own camera.

**What:** film the show in the phone's normal camera app, then give lumap the film. lumap lines it
up and puts the clean music under it.
**Why you would notice:** this is the film worth sharing: full quality, locked exposure, no Wi-Fi
in the way. It works on every phone, with no app and no certificate.
**How:** **Add a film from a phone** on the Recording card shows a code. The page has one file
button. The upload goes to disk in pieces on its own listener. Lining up: take the phone's sound,
match its loudness changes with the songs lumap played (heard times are known), then refine on the
waves; refuse an unclear match and ask for it by hand. With no music, match the brightness of the
film to the show's. It then joins the takes as another camera, so the beat cut can use it. Before
the show the card shows the recipe: "Hold your finger on the bright wall until it says AE/AF Lock,
then slide the brightness down a little."
**Files:** new `lumap-sources/src/recorder/phone_film.rs`, `lumap-control/src/web/film_in.rs`;
`angles.rs`, `sound.rs`, `takes.rs`, `record.rs`.
**Needs:** the journal from `long-films`, so a film can be added the next day.
**Risk and fallback:** an iPhone may shrink a film picked from Photos; say "pick it from Files for
full quality" if it arrives smaller than 1080p (developers' reports differ by version). Copying by
cable or sharing to the laptop also works: **Choose a file**.
**Done when:** a test lines up a noisy, shifted copy of a song to within 40 ms and refuses a
different song; a 4 GB upload does not stop the remote.
**Size:** medium to large. **Value** 5. **Sure** 4.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.

Added 2026-12-22 (to-do review).

Checked: the card is the "Recording" section in `crates/lumap-app/src/editor/panels/steps/record.rs`
(`section_line(ui, "Recording", ...)`); `phone_film.rs` and `web/film_in.rs` do not exist
yet; the phone's routes are in `crates/lumap-control/src/web/` with roles in `roles.rs`.

UI/UX:
- On the Recording card, a button "Add a film from a phone". It shows a QR code and the
  words "Scan this with the phone that filmed the show." Beside it, "Choose a file" for a
  film already on this computer.
- The phone's page has one big button, "Choose the film", then a progress bar with the
  percent and "Keep this page open". When done: "Sent. You can close this page."
- On the laptop the card shows "Getting the film 40 %", then "Lining it up with the music",
  then "Lined up" with a small play button to check it. If the match is unclear: "I could
  not line this film up by its sound. Slide it until the clap matches." with a slider (and
  the offset in seconds for the expert).
- Mistakes, each with a next step: a film from another evening ("This film does not sound
  like this show. Pick the right take or line it up by hand."); the phone leaves the Wi-Fi
  (the upload goes on from where it stopped when the page is opened again); the disk is full
  ("Not enough room for this film: it needs 4.1 GB, 2 GB are free." before the upload
  starts); a film smaller than 1080p ("pick it from Files for full quality").
- Before the show the card shows the recipe in the text above, as a tip that can be closed.
- Who may send: only a link the owner made for it (a token for this upload alone, ended when
  the film is in or after an hour); a guest link cannot. A reviewer reads this part: it
  writes large files to a person's disk from the network.
- During a show the upload must not slow the wall or the remote; it is not offered on the
  projector. Removing an added film asks first and can be undone until lumap closes.
- Guide: `docs/perform/recording.md` (a section "Film it with your phone"); `CHANGELOG.md`.

Done looks like, added: an HTTP test posts a film in pieces to the real route with the right
token (accepted) and with a guest token (refused); a UI test in
`crates/lumap-app/src/editor/ui_tests/record_tests.rs` presses "Add a film from a phone" and finds the code, and adds
one through "Choose a file" with the scripted chooser.

Split when taken:
1. Lining up by sound (`recorder/phone_film.rs`, pure, with its tests) and "Choose a file".
2. The phone's upload page and route.
3. The film joins the takes for the beat cut.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/phone-camera.md` -- phone camera streaming, still capture, orientation, and fallback behavior.
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-film-it-with-the-phone.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
