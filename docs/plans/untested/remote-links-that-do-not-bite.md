# remote-links-that-do-not-bite: a phone link never demotes, acts on load, hides a full room or jumps a slider

This is security work (phone links, roles, cookies), so it was meant to be built and tested before
it landed. It was not: the build was stopped from outside while it was still compiling
`lumap-core`. **No Rust line here has been compiled.** It must not be merged until the commands
below pass and a second agent, who did not write it, has reviewed it.

What did run (2026-12-22): the page tests, `# tests 226`, `# pass 226`, `# fail 0`; and the slider
guard in real Chromium, mouse and touch (a tap and a vertical scroll change nothing, a drag and an
arrow key do).

## Files changed

- `crates/lumap-control/src/web/`: `batch7_routes.rs` (which cookie a link gives; the same-site
  check on the shortcut POST), `mod.rs`, `roles.rs` (`kept_over`), `soundboard.rs` (the `/go/` page),
  `stream.rs` (places, the `full` event), `assets.rs`.
- `crates/lumap-control/assets/`: `remote-go.js` (new), `remote.js`, `remote-link.js`,
  `remote-show.js`, `remote.html`, `remote.css`.
- Tests: `web/links_tests.rs` (new), `web/phones_owner_tests.rs`, `web/soundboard_tests.rs`,
  `web/stream.rs`, `web/tests.rs`, `tests/remote/links-that-do-not-bite.test.mjs` (new).
- `docs/interactive/phone-remote.md`, `CHANGELOG.md`, the to-do.

## Tests written (name, and the exact command that runs them)

- `cargo nextest run -p lumap-control --all-features` (all of them: this touches every request)
  - `a_lesser_link_never_replaces_the_cookie_a_phone_already_has`
  - `a_remembered_phone_keeps_its_long_cookie_when_it_scans_a_code`
  - `opening_a_one_tap_link_runs_nothing_and_its_button_posts`
  - `another_site_cannot_press_the_button_with_the_owners_cookie`
  - `a_phone_past_the_limit_is_told_the_room_is_full_and_the_room_link_is_no_guest`
  - `a_room_full_of_guests_leaves_streams_for_the_show_and_for_the_room`
  - changed: `shortcut_token_is_scoped_rejects_bad_or_revoked_and_cannot_escalate_to_api_cu...`
    (it pinned the fault: a GET that ran the shortcut), `page_never_builds_markup_from_names`
    (`remote-go.js` added; the tally is 23: the base already had 23 and the test
    said 22; `remote-go.js` is on the `/go/` page only and adds none)
- `cargo clippy -p lumap-control --all-features --all-targets -- -D warnings`
- `node --test tests/remote/*.test.mjs` (ran, see above)
- `cargo xtask docs`, then commit what it writes: `site/docs` is stale until then and
  `cargo xtask check-site-docs` fails. Then `cargo xtask file-lengths`.

## To check by hand in the app

- Pair a phone with the owner's link, scan the Guest code: it says "You are already connected as
  the owner." and still has every control.
- Open a shortcut's link: nothing happens until the button is tapped; reload: nothing happens.

## To check on the real rig

- An iPhone: a tap on the Master and Position tracks does nothing and a drag works. Only Chromium
  was tried.
- An old printed code or NFC tag opens the button page.
- An iOS Shortcut that POSTs the webhook link still runs with no tap.

## Least sure of

- `web/links_tests.rs` as a whole: names and signatures were checked by reading, not compiled.
- `serve_public_shortcut`: the 403 for another site shuts the upload before it answers, as the cast
  upload does. If a test sees no answer instead of a 403, look there.
- An automation that sends a foreign `Origin` header is now refused. None is known.

## Left on the to-do

The Guest code over plain http, "End this link" per role, a guest covering every screen, the
one-tap page saying what the room did, streams per address, and a check of the `Host` name.

## Second reading 2026-12-22

By an agent that did not write it. **Read, not compiled.** Every name in the diff and in
`links_tests.rs` was looked up. The page tests ran again: see the counts in the commit message.

Fixed:

- **The demotion from another website was real, and it stuck.** Reproduced in Chromium against a
  small stand-in server with lumap's rule: with `SameSite=Strict` the followed link arrives with
  no cookie and the guest's replaces the owner's for good; with `Lax` the owner's arrives and
  stays, while a frame and a form POST from the other site still carry no cookie. So
  `lumap_session` is now `Lax` (`auth.rs`, `phones.rs`); the seat cookie stays `Strict`.
  New test `no_get_runs_anything_whatever_the_role` holds the rule `Lax` relies on. Four tests
  that named `Strict` changed.
- The `<script` tally: the page has 23, the test said 22 and would have failed.
- `referrer` = `same-origin` on the remote, the shortcut pages and the bedside page.
- `page_never_builds_markup_from_names` also refuses `eval(`, `new Function` and `srcdoc`.

Read and found sound: the Origin check is an exact host and port match (`null` refused; the scheme
is not compared, but one port serves one scheme); tokens are 128 bits from the OS and compared in
constant time; cookies are `HttpOnly`; no log line carries a token; a refused guest is never given a
Room or owner place; the 403 that shuts the upload first can at worst arrive as a dropped connection.

Not decidable by reading, or left: `Secure` cannot be set on plain http, so anyone who can read
the Wi-Fi's traffic can read the cookie; items 5 and 6 of the to-do.

For the lane, in this order:

1. The main checkout has the same 22 to 23 change to `web/tests.rs` uncommitted. Commit it or drop
   it before merging (git refuses to merge over it); both sides say 23, so keep 23.
2. `cargo check -p lumap-control --all-features --all-targets`
3. `cargo nextest run -p lumap-control --all-features`, then the clippy line above, then
   `cargo xtask docs`.

Most likely to fail to compile: `links_tests.rs` `assert_eq!(triggers(&server), [])` (the empty
array's type is inferred); `batch7_routes.rs` `Response::empty(303)` and its header loop;
`stream.rs` `claim` (the `taken` closure beside the early returns).

By hand: on the owner's phone, tap a guest link in web mail; it must stay the owner.

## Third reading 2026-12-22

Only commit 2ccb2bc0, for one question: is `SameSite=Lax` safe here. Read, not built and not run.

- Every GET route was looked at. One sends a command, `GET /api/window/picture`: the owner's link only,
  for a screen that is on the wall. It asks for a small picture (at most one per 0.3 s for each screen)
  that is forgotten after 4 s. Nothing on the wall changes.
- **The rule is now in the code, not only in a test.** `only_a_post_acts` in `routes.rs` drops every
  command of a request that is not a POST, that picture excepted. Test:
  `only_a_post_acts_whatever_a_route_asks_for`.
- **The test list no longer has to be kept by hand.** `no_get_runs_anything_whatever_the_role` had 41
  paths, so a new route escaped it. It now reads every path written in `src/web/**/*.rs`, asks for each by
  GET as every role, and once more over the socket as the owner: no command, no photo, no party ended.
  A path put together at run time from pieces is still not found; the rule above covers those that come
  to the parser.
- A POST from another site has no `Lax` cookie, and its `Origin` is refused. A POST without an `Origin`
  is let in (automations), but then has no cookie from a browser either.
- The owner who follows a guest link is sent to `/?already=1`: no cookie is set and nothing is sent.
  `GET /go/<id>` only shows the button.

Left: two GETs leave a mark that a followed link can set too. `/api/companion/events` makes lumap
believe for a short while that an outside AI listens, so a question may go unanswered by Claude;
`/api/companion/view.png` has the companion's picture drawn for 15 s. The wall stays as it is.

For the lane, run first: `cargo nextest run -p lumap-control -E 'test(/no_get_runs|only_a_post/)'`. Most
likely to fail to compile: `assert_eq!(got.commands, [], ..)` (the empty array's type is inferred).
