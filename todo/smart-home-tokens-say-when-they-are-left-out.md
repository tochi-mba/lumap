---
id: smart-home-tokens-say-when-they-are-left-out
title: A smart-home token lumap will not take from a show is named, not dropped in silence
status: open
priority: 3
area: security
files: [crates/lumap-session/src/state/private_here.rs, crates/lumap-session/src/state/private_here/store.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** The audit called these phone tokens; the limits found are for the smart-home access tokens a show file carries. `MOST_OFFERED` (64) and `LONGEST_TOKEN` (8192 bytes) are in `private_here.rs`; `add_token` in `private_here/store.rs` skips a token over either limit and returns nothing. No such limit was found on the phone remote's own tokens. Safety alert sources have the same limits (`MOST_OFFERED`, `LONGEST_NAME`) in `add_offered` and `offer_safety_sources`.

**What a person meets.** An old or odd show opens, lumap asks about some addresses and not about one. Its smart-home call then fails and nothing says why.

**Done looks like.** `add_token` reports what it left out, and the person reads it once. Tests in the session crate open a show file with 65 tokens and one with a token of 8193 bytes, through the normal open, and find the sentence and the address, never the token.

**UI/UX.** One line where the question about tokens is asked: "lumap did not take the access token for <address>: it is too long. Type it again under Smart home." The token itself is never shown, logged, sent to the phone or drawn on the wall. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/ambient/automations.md` if it describes tokens in a show.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
