---
id: remote-guest-page-worth-scanning
title: A guest page worth scanning: see the wall and leave a light on it
status: open
priority: 2
area: remote
files: [crates/lumap-control/assets/remote.html, crates/lumap-control/src/web/wire.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/web/roles.rs, docs/interactive/phone-remote.md]
depends: [remote-wall-in-your-hand]
added: 2026-12-15
---

The plan: A guest page worth scanning.

What: a guest lands on a page that says where they are and gives them one thing to do at once: a
small live picture of the wall, the song that plays, and *Leave a light on the wall*: pick a
colour, tap, and their spark flies across the room for three seconds. Why the user would notice:
people scan, see the wall answer them, and laugh. That is the moment guests remember. How:
`welcome` in the wire state for Guest: the room's name (typed by the owner, empty until then),
what is on, and what is allowed now. The spark is a short light drawn by lumap over the running
look, from the edge nearest the scanned code to the surface they tapped on the picture; one per
phone each 5 s, at most six at once, off in blackout, in a scan and when the owner unticks *Guests
may send lights*. Empty cards (no lamp, no game) are not shown. Later, behind the same switch:
vote for the next look from three pictures; write a name on the message board after the owner
allows it. Files: `assets/remote.html`, a new `assets/remote-guest.js`,
`web/{wire,routes,roles}.rs`, `state/`, the room effects in `crates/lumap-sources`,
`docs/interactive/phone-remote.md`. Needs: `remote-wall-in-your-hand` for the picture; without it the plain shapes
of the surfaces. Risk and fallback: rude or too many: no free text from guests by default; a limit
per phone; the owner's one switch. Done when: a page test shows no card without a thing behind it;
a test sends seven sparks and six are drawn; on the wall a tap shows within half a second. Size:
medium. Value 5. Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): the page is
`crates/lumap-control/assets/remote.html` (tabs Show, Room, Companion, Game, Ask) with one
script per part (`remote-home.js`, `remote-wall.js`, `remote-crowd.js` and others);
`assets/remote-guest.js` is new. Roles are `RemoteRole` in
`crates/lumap-control/src/web/roles.rs` (Full, Show, Room, Guest, Game). The wire state
(`web/wire.rs`) has no `welcome` today. Page tests are in `tests/remote/` (`crowd.test.mjs`,
`home.test.mjs` are the models).

UI/UX:
- What a guest sees first, top to bottom: the room's name ("Welcome to Sam's room", or
  "Welcome" while the owner has typed none), the small picture of the wall with "What lumap is
  showing" under it, the song that plays, and one big button: "Leave a light on the wall".
- The light: pick one of six colours (each with its name, not colour alone), tap the picture
  where it should land. The phone says "Sent" at once and the wall shows it within half a
  second. Then the button reads "Again in 5 s" and counts down.
- When it cannot be done, the button is greyed and says why: "The wall is dark right now",
  "The room is being set up", "The host has turned lights off".
- The owner's one switch: Interactive, "Phone remote", "Guests may send lights", on by
  default, with a parameter address so it can be turned off from a cue or the phone.
- On a real wall: a spark is a small soft dot with a short tail that crosses in three seconds
  and fades; at most six at once; never over a face-height band if the scan knows one; no
  flash, no full white; drawn over the running look and gone with Blackout.
- No free text from guests by default. No names. Nothing about a guest is kept.
- Cards with nothing behind them (no lamp, no game) are not drawn at all.
- Every control has an `aria-label`; the status is `role=status`; reachable by keyboard.
- Frame time: the sparks are a few dozen blended dots; measure the show's frame time with six
  flying against none (the lab state reports `fps` and costs,
  `crates/lumap-app/src/editor/lab/images/mod.rs`) and keep the rise under 1 ms.
- Guide: `docs/interactive/phone-remote.md`; CHANGELOG line.

Done looks like, by the real way in: the task's tests (no empty card; seven sparks sent, six
drawn), a role test that a Guest's POST is refused in blackout, in a scan and with the switch
off, a rate test (two taps within 5 s from one phone, one drawn), and the try on the wall.

Split when taken: 1. `welcome` and the page with no empty cards; 2. the spark, its limits and
the owner's switch; 3. later, behind the same switch: vote for the next look; a name on the
message board.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-remote-guest-page-worth-scanning.md -- document permission/privacy tier boundaries, external helper / secret handling, and local-only/SSRF invariants.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
