---
id: session-pin-works-only-after-it-is-shown
title: The PIN beside the QR code works only for a while after it is shown
status: open
priority: 1
area: remote
files: [crates/lumap-control/src/web/auth.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs]
depends: []
added: 2026-12-22
---
**One machine can already try this PIN without any limit: a program on this computer, and one on a network larger than 1024 addresses (last note below).** Found by reading, 2026-12-22 (while writing pairing-pins-of-eight-digits). The session's own PIN (crates/lumap-control/src/web/auth.rs, `pair_pin`) gives the bare Full token and is taken for as long as the remote runs, whether anybody looked at it or not. With 8 digits, 254 addresses find it in 10 minutes with odds of about 1 in 16 000, but in 8 hours about 1 in 740 and in a day about 1 in 250 (25 tries in 7.5 minutes, then a quarter of an hour of silence, which forgets them). lumap can run for weeks. Wanted: the PIN is taken only for 10 minutes after **Hold to show PIN** was last pressed, and is new at the next press after that; the QR code and links go on working. Nobody is locked out: a phone that needs the PIN has a person at the computer. Done: tests with a clock (taken after a press, refused before any and after 10 minutes, no word that tells a right PIN from a wrong one), a UI test of the press. UI/UX: say "works for 10 minutes" beside the PIN. Docs: docs/interactive/phone-remote.md, docs/reference/troubleshooting.md, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, second reading of pairing-pins-of-eight-digits): priority 1. The figures are right for up to 1024 addresses. Past that there is no limit at all: `pair_pin` keeps 1024 addresses and lets go of the one heard from longest ago that is not waiting, so a program with more addresses than that (a network larger than a home's 254) types four wrong PINs from each in turn and never waits. At 1000 tries a second a day of that finds the PIN more often than not. Changing the PIN after ten wrong tries does not help: every try is 1 in 100 million, whichever PIN stands. So do both: the 10 minutes after it was shown, and at 1024 addresses a new one waits, as `PinGuard::may_try` has it (nobody is locked out for good: the QR code still works). `RemoteAuth::pin` is read only while the button is held, so it can note when. Also let a role PIN that was used or is over go from the card: `batch7_sync.rs` keeps showing the last one made, now 32 points high.

Note (2026-12-22, last reading): Without limit today, from one machine. (1) A program on this computer: the remote's door binds 0.0.0.0 and takes connections from the computer itself, where any address in 127.0.0.0/8 can be the sender's (Linux and Windows; a Mac by default has only 127.0.0.1). On every system it can also connect to the https relay's door on 127.0.0.1 and write any address it likes in the 21 bytes before the request (crates/lumap-control/src/web/intake.rs, accept_tls_relay: no secret, only the letters LMP1). (2) A machine on a network with more than 1024 addresses, taking one after another. pair_pin (auth.rs) then lets the oldest go, so nothing waits. At 1000 tries a second that is an even chance in 19 hours, at 100 a second 1 in 12 in a day. Not by IPv6: lumap does not listen on it. Both guards count the whole address, so if it ever does, count the /64. As well as the two cures above: count all of 127.0.0.0/8 as one address, and give the relay a random word made at each start that its first bytes must carry. The role PIN's guard (pin_guard.rs) makes a new address wait past 1024, so it keeps its limit.
