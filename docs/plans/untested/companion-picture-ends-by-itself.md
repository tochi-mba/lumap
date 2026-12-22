# companion-picture-ends-by-itself: the companion's picture ends after 30 s, and a followed link cannot ask for it

**THE DANGEROUS KIND (the camera's picture, tokens, phone links, the companion's doors).** Written by
reading; **no Rust line here has been compiled or run**. It must not land until the commands below
pass and a second agent, who did not write it, has read it. It stands on
`remote-links-that-do-not-bite`, which has not landed either.

What did run (2026-12-22): `node --test tests/remote/*.test.mjs`: `# tests 226`, `# pass 226`,
`# fail 0`.

The claims, checked line by line, are **true**: the slot had no end time; `serve_special_get` never
woke the app; the MCP door copied the picture before `served.wake.notify()`; and the cookie alone
(`SameSite=Lax`) opened `events` and `view.png`.

What a developer must now send: the token in a header, `Authorization: Bearer <token>` or
`X-Lumap-Token: <token>`, on `GET /api/companion/events` and `GET /api/companion/view.png`. `?token=` on
those two is refused, and the refusal says what to send. The guide named `?token=` for the MCP
endpoint only, which is unchanged.

## Files changed

- `crates/lumap-control/src/web/companion.rs`: the end time, both checks' one function, the header
  rule, the refusal words; four methods and the view's answer moved here from `mod.rs`, which was at
  995 lines and is now at 953.
- `crates/lumap-control/src/web/mod.rs`, `batch7_routes.rs`, `mcp_route.rs`, `crates/lumap-control/src/mcp.rs`:
  the end time is passed beside the slot. The slot's type is unchanged.
- `crates/lumap-control/assets/remote-companion.js`: the page's Live view asks with its own header
  (`X-Lumap-Client`) and shows a blob; a refusal takes the last picture off the page.
- Tests: `web/companion_view_tests.rs` (new), `web/phones_owner_tests.rs` (names it),
  `tests/remote/harness.mjs`, `tests/remote/remote.test.mjs`.
- `docs/developers/companion.md`, `docs/rig/camera.md`, `CHANGELOG.md`, the to-do.

The session publishes through `view_png_target()`, from a drawing thread, so the 30 s are set when
it asks for the slot, for each picture. An ended picture is dropped at that moment, never revived.

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-control --all-features -E 'test(/companion_view_tests/)'`

- `the_companions_picture_ends_by_itself_at_both_doors`
- `a_picture_put_in_by_the_drawing_thread_ends_too_and_an_ended_one_never_comes_back`
- `a_followed_link_reads_neither_the_companions_events_nor_its_picture`

The first two need the new field, so they do not compile without the change; with the check taken
out of `drop_ended_view` they get 200. The third gets 200 without `a_link_could_have_asked`.

Then `cargo nextest run -p lumap-control -p lumap-session --all-features` and
`cargo nextest run -p lumap-app -E 'test(live_http_remote_roundtrip)'`,
clippy with `-D warnings`, `node --test tests/remote/*.test.mjs`, and `cargo xtask docs` (the
`site/docs` pages are stale until then).

## To check by hand in the app

- The phone page, Companion, *Live view: On*: the picture shows and moves, on http and on the secure page.
- Leave lumap idle for a minute with a program reading `view.png` once: the old picture is not given.

## To check on the real rig

- An iPhone and an Android phone show the Live view: it is a blob now, and only the fake page was run.

## Least sure of

- `companion_view_tests.rs`, `server.wake.attach(move || Box::new(move || ...))`: the box's type is
  inferred from `attach`; and `X-Lumap-Client: ` with nothing after it must reach the server as an
  empty header.
- Private fields read from a child module (`RequestMeta`, `Served`, `RemoteServer` in `companion.rs`).
- `GET view.png` now wakes the app, which it did not: without it a sleeping app would never draw
  the picture that replaces an ended one. One frame for each read, as the MCP door always did.
- The refusal says nobody has asked in the last 30 s. That is exact only once the session publishes
  after a person's words (`companion-view-waits-for-a-person`); until then a first read is
  refused in the same words and the next one is answered.
- 30 s from the picture, not from the person's words: up to about 60 s after them in the worst case.
- `X-Lumap-Client` is not a secret. It is enough because another site's script cannot add a header
  without a preflight, and lumap answers none.

## Left on the to-do

The exported SDK clients send no token, so they are answered 401 on every route, before and after
this (`sdk.rs` is another crew's). The session handing over its own end time.

## Second reading 2026-12-22

By reading only; nothing compiled or run but the page tests (226 pass, before the fixes; the fixes touch no page file).

- Both doors go through `view_still_given`, which refuses and empties the slot. But it emptied it only
  when somebody asked, so an idle lumap kept the last picture for ever. **Fixed:** the server's loop
  (`intake::serve_in_lanes`, about every 50 ms) empties an ended slot; test
  `an_ended_picture_leaves_the_memory_when_nobody_asks_for_it`.
- A refused read (401, 403) returns before `serve_view` and wakes nothing. A permitted read asks for a
  frame, as every POST and MCP call already did.
- The move out of `mod.rs`: `recent_view_request` and `recent_events_read` are unchanged; the other
  functions differ only by the end time, the wake and the refusal's words. No file is over 1000 lines.
- The exported SDK clients send no token (read in `sdk.rs`): 401 before and after. The guide for them did
  not say so; it does now. The header rule moved to *Changed* in the CHANGELOG.
- The words "nobody has asked the companion anything in the last 30 seconds" are not true until
  `companion-view-waits-for-a-person` is in: today a program that keeps reading gets new pictures with nobody
  talking. Land them together. `view_png_target()` also gives the picture still in the slot 30 s more
  each time a new one is asked for. Both are on the to-do.
- Compiler: `attach` takes `impl FnOnce() -> Box<dyn Fn() + Send + Sync>`, so the test's box coerces.

For the lane, first: `cargo nextest run -p lumap-control --all-features -E 'test(/companion_view_tests/)'`.
Most likely to fail to compile: `companion_view_tests.rs` (`wake.attach`, names through `use super::*`),
`companion.rs` (`&mut slot` of a guard to `drop_ended_view`), `mcp_route.rs` (the new argument).

## The last reading 2026-12-22

By reading only; nothing compiled or run but `rustfmt --check`. Read: commit 26368629 and every function
it touches, whole. No code changed.

- **When the slot is emptied:** at the top of each turn of `serve_in_lanes`, on the one thread that sorts
  requests. A turn ends when a request comes or after 50 ms without one, so it runs with no request at all.
- **The lock:** one `lock` and one clock read a turn, so one for each request too. Everybody else holds
  that lock only to copy or put in the picture's bytes; drawing and encoding are done before it is taken.
  Answers and the event streams run on other threads, so no stream waits for it.
- **The clock:** the end and "now" are read under the same lock. A clock put back so that more than 31 s
  seem to be left empties the slot. One put back by less lets that picture live up to 31 s more from then.
  A clock put forward empties it early, and the next read gets a new picture drawn.
- **Never too early otherwise:** the session draws while somebody read in the last 15 s, and each drawing
  gives the slot 30 s from its start. Both doors already refused at the same second, so nothing that was
  given before is refused now.
- The new test fails without the call in the loop: nothing else empties the slot when nobody asks.
