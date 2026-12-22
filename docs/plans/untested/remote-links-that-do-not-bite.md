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
    (`remote-go.js` added; the tally stays 22, as the script is on the `/go/` page only)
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
one-tap page saying what the room did, and a guest link followed from another website.
