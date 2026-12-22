---
id: remote-terms-follow-ups
title: The phone's ? keeps its list between visits, and the thumb bar's words are explained
status: open
priority: 3
area: remote
files: [crates/lumap-control/assets/remote-terms.js]
depends: []
added: 2026-12-20
---
The phone remote's ? fetches the term list (about 120 KB) on the first tap of each page load: keep a copy keyed by the app version so it is instant and still there when the computer drops out. GO, Hold to Blackout and Launch in the thumb bar are explained only on nearby cards, since a ? there would be dangerous: a long press on the role tag could open a 'Words on this page' sheet from the same list. Also crates/lumap-app/src/editor/ui_tests/terms_tests.rs still parses docs/terms.json itself: use lumap_core::terms::all().

## Checked against the bar (2026-12-22)

Three small things in one file; the first two are what a person on the phone notices.

Where it lives (seen by grep, 2026-12-22): `crates/lumap-control/assets/remote-terms.js`, its
page test `tests/remote/terms.test.mjs`, the words `lumap_core::terms`
(`crates/lumap-core/src/terms.rs`), and
`crates/lumap-app/src/editor/ui_tests/terms_tests.rs`.

UI/UX:
- The "?" opens at once on the second visit: the list is kept on the phone, keyed by the app's
  version, and is thrown away when the version changes. If the computer cannot be reached and
  there is a kept list, "?" still works; with none it says "The word list could not be
  loaded. Try again when the wall's computer is back." and not an empty sheet.
- A long press (about 600 ms) on the role tag opens "Words on this page": GO, Hold to
  Blackout and Launch, each with one plain sentence from the same list. It must never trigger
  the thumb bar's buttons. Because a long press cannot be discovered, the role tag gets a
  small "?" mark, and the sheet is also reachable from the "?" on the nearest card. A
  keyboard or switch user reaches it by focusing the tag and pressing Enter.
- The sheet closes by its "Close" button, by Esc and by a tap outside; focus goes back to the
  tag.
- Nothing changes on the wall.

Done looks like: page tests that (a) the second "?" tap after a reload makes no fetch, (b) a
changed version fetches again, (c) offline with a kept list still opens, (d) a long press on
the role tag opens the sheet and no thumb-bar action fires; and `terms_tests.rs` reads
`lumap_core::terms::all()` and no longer parses `docs/terms.json` itself. Guide:
`docs/interactive/phone-remote.md`; CHANGELOG line.

Size: one change.

## Docs & ADRs to update

- docs/interactive/phone-remote.md; CHANGELOG.md.

Note (2026-12-22, phone-page-writer): Written 2026-12-22, not built or run: see docs/plans/untested/remote-terms-follow-ups.md
