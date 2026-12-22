---
id: the-phone-switches-hands-on-and-off
title: The phone remote has the hands switch, for the owner and the room phone
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/roles.rs, crates/lumap-control/src/web/wire.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets/remote.js]
depends: []
added: 2026-12-22
---
Part 5 of hands-off-switch-while-live. The address /camera/hands (1 on, 0 off) is there: what is missing is the page and who may use it.

**Now (read in roles.rs):** a full link may set any address, so it can set this one. The room link may not, the show link and a guest may not either.

**Wanted:** a switch "Hands on" / "Hands off" on the show tab, in words, for the owner's link and the room phone; no switch and a refusal for a guest. The page follows when the switch is changed on the computer, so the state is sent in the slim state (wire.rs).

**Done:** a phone test that flips it through the real route and sees the state come back; a test that a guest is refused; tests/remote/ for the page. It says what a phone may do, so somebody who did not write it reads it.

## Docs & ADRs to update

- docs/interactive/phone-remote.md (or the page that lists what each link may do), docs/ordinary-names.txt; rebuild the site pages. No ADR expected.
