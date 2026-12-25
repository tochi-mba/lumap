---
id: consent-quirks-to-confirm
title: Confirm or drop two consent quirks named in a review
status: open
priority: 3
area: session
files: [crates/lumap-session/src/state/consent_keep.rs]
depends: []
added: 2026-12-21
---
Two claims the fetch-count task could not confirm in the code: a failed tick still counts as touched, so saving writes off over the file's yes; each Atmosphere recall that drops a widget writes the consents book once. Confirm each with a test, fix or document, or drop.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-session/src/state/consent_keep.rs`
(`keep_consents`, `keep_consents_at`, `keep_consents_before_closing`, `only_ticks_turn_on`,
`first_save_keeps_only_ticks`, `forget_gone_widgets`); the book itself is
`crates/lumap-session/src/consents.rs`; existing tests are in
`crates/lumap-session/src/consents/tests.rs` and `state/consent_review_tests.rs`.

The two claims, in plain words:
1. A person clicks a consent tick, the click fails (the book could not be written), and
   the tick is still counted as "touched by the person". The next save then writes "off"
   over a "yes" that was in the file.
2. Each time an Atmosphere is recalled and a widget drops out, the consents book is
   written to disk once: many writes for one click.

Done looks like: for each claim, a test that sets the situation up through the editor's
real calls (a tick through `by_consent_control` with a book that refuses to write; an
Atmosphere recall that drops three widgets) and asserts what should hold: a yes on disk
stays yes; the book is written once. If a test fails, fix the fault in the same change. If
it passes, keep the test and close the task. Nothing is "documented as intended" without
the owner agreeing, because both touch what a person allowed.

UI/UX: if claim 1 is real, a person would see a camera or internet permission they gave
come back as off after a restart, with no word. The cure includes the word: when a tick
cannot be kept, the tick springs back and a line says "lumap could not save that choice
(the file could not be written). It is unchanged." Check the existing wording in
`consent_keep.rs` (`tick_not_kept`) and use it. No other UI.

Docs: none unless behaviour changes; then `docs/rig/camera.md` (consents) and CHANGELOG
under Fixed. A reviewer reads it: it is about what a person allowed.

Size: one small change.

## Docs & ADRs to update
None expected.
