---
id: remote-knows-each-phone
title: Each phone is remembered by name and role, and can be sent away on its own
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/auth.rs, crates/lumap-control/src/web/roles.rs, crates/lumap-control/src/web/mod.rs, crates/lumap-control/src/web/stream.rs, crates/lumap-session/src/settings.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/show_mode.rs]
depends: [remote-guest-link-stays-a-guest]
added: 2026-12-15
---
What is wrong: **Every restart forgets every phone.** Seen in code. New tokens and PIN at each
start (`auth.rs:new`, 52), a cookie that ends with the browser (117-122). A page put on the home
screen starts at `/` with no token, so it asks for the PIN, and the PIN gives everything: a guest
who got lost once comes back as the owner or not at all. The icon is an SVG only, which phones may
ignore for a home-screen icon (suspected). *Fix*: this task.

What is wrong: **Nobody can see who is connected, or remove one person.** Seen in code.
`RemoteServer::connected()` is called only by a test. The only way to remove someone is to stop
the remote for everyone. *Fix*: this task.

The plan: Phones lumap knows.

What: lumap remembers each phone by a name, like a TV remembers its remotes. The computer shows
the list; each has a role and **Remove**. After a restart the phone just works. Why the user would
notice: scan once, ever. And they can see "3 phones here" and send one away. How: the code holds
an invitation (role, 10 minutes or "until I close it"). Opening it makes a key for that phone
only, kept in a cookie with a 180-day life and, as a hash, in a `phones.json` beside the settings
(name, role, first and last seen; no address). Full and Show phones need one press of **Allow** on
the computer, with the same two-digit number on both screens; Room and Guest are let in at once.
The phone proposes a plain name ("Phone 2"); the person may change it. Guest keys end after 12
hours or at **Party's over**. The PIN stays as a way in for a phone that cannot scan: the owner
picks the role first, then the PIN appears for that role, works once and lives 10 minutes. PNG
icons and a start page that finds its own key make the home-screen icon work. Files:
`web/{auth,roles,mod,stream}.rs`, a new `web/phones.rs`, `crates/lumap-session/src/settings.rs`,
`panels/steps/controllers.rs`, `panels/show_mode.rs`, `assets/remote.*`. Needs: the fix of
`remote-guest-link-stays-a-guest`. Risk and fallback: the key file copied off the laptop: only
hashes are in it. A browser that clears cookies: scan again. Done when: tests show that a key
survives a restart of the server, that Remove ends the stream of that phone within a second and no
other, and that a Show invitation gives nothing before Allow. Size: medium. Value 5. Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.
