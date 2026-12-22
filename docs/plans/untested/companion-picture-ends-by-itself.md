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
