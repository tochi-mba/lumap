---
id: room-scale-sixty-second-hook-and-demo-script
title: Explain lumap as room-scale computing without a headset, with a 15-second real-room follow-me clip
status: open
priority: 2
area: site
files: [README.md, site/index.html]
depends: []
added: 2026-12-17
---
First-time visitors quickly understand "projection mapping", but miss why lumap feels completely different from touring VJ tools like MadMapper or Resolume: it turns a regular bedroom or living room into a calm ambient spatial computer using an ordinary projector and webcam - no VR headset, no cloud account, no VJ tax.

The plan: Lead with the 60-second room-scale story and back it up with a crisp 15-second filming blueprint.

**What:**
1. Update `README.md` and `site/index.html` hero framing (alongside `site-landing-plain-language`) to contrast zero-friction room-scale computing (walls as coordinated surfaces, body/zones as the cursor, SafeMap legibility around real furniture) with traditional stage VJ tools.
2. Add `docs/plans/demo-reel.md` laying out a concrete 15-second phone filming script covering three instant "Aha!" beats:
   - 0-5s: A hand or a shadow crossing the room (nobody who can be recognised, or the owner films it themself) while a Follower screen / companion glides smoothly onto the wall ahead of it.
   - 5-10s: Pointing or tapping a projected wall control from the couch/bed while SafeMap keeps text off clutter.
   - 10-15s: Room Breaker or a DualShock 4 wall-bounce flashing off real mapped room edges.
3. Add a clean optional muted looping clip container (`<video>` with static poster image fallback so zero large binaries are required in git) in `site/index.html`.

**Files:** `README.md`, `site/index.html`, new `docs/plans/demo-reel.md`.

**Needs:** `site-landing-plain-language` (done).

**Done when:** `docs/plans/demo-reel.md` exists, `README.md` and `site/index.html` reflect the clear room-scale hook without broken media/links, and `cargo run -p xtask -- check-docs` + `cargo run -p xtask -- check-site-docs` pass.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): the site's hero is in `site/index.html` (50-56: the
heading "Turn a wall, a door or a whole room into a screen." and its two paragraphs);
`README.md`; `docs/plans/` (no `demo-reel.md` yet). The site's gate is `cargo xtask site`
(`scripts/check_site.py`, `tests/site/`, `site/app.js` under `node --test`), and the docs gates
are `cargo xtask check-docs` and `check-site-docs` (both exist in `xtask/src/main.rs`).
`site-landing-plain-language`, named as needed, is no longer on the list (2026-12-22): the
hero it left is the plain one quoted above, and this task must not undo it.

UI/UX (the "UI" here is the landing page and the README; the reader is someone who has never
heard of projection mapping):
- Plain words first. The hero today is already plain; "room-scale computing", "spatial
  computer", "SafeMap", "Follower" and "VJ tax" are jargon and must not be in the heading or
  the first paragraph. Say what happens: "Your wall follows you round the room", "Tap the wall
  from the sofa", "Play a game that bounces off your real shelves". Put the comparison with
  stage tools lower down, for the reader who knows them, and do not run other products down by
  name.
- Only what exists and was seen on a real wall may be claimed (the promo-video rules in
  `promo-videos-with-more-features` apply: no people who can be recognised, nothing that tells
  where the room is, nothing published without the owner).
- The clip: muted, looping, `playsinline`, with a poster image, no autoplay sound, and it
  honours "reduce motion" (the poster only). It needs a text alternative that says what
  happens in it. The page must look finished with no clip at all, since no clip exists yet.
- The clip itself must follow the safety rules: no more than 3 flashes a second (the "wall
  bounce flashing" beat is the risk: film it without strobing).
- "DualShock 4" is a trade name: say "a game controller".
- No large binaries in git: the clip is hosted with the release assets or left out.

Done looks like: `docs/plans/demo-reel.md` exists with the three beats, what must be on the
wall for each, and how to film it on a phone; README and hero read plainly (run them past
`docs/ordinary-names.txt` and the docs style in `docs/STYLE.md`); `cargo xtask site`, `cargo
xtask check-docs` and `cargo xtask check-site-docs` pass; the page was looked at on a phone
width and with reduce-motion on. The owner reads the new hero before it is merged: it is
lumap's front door.

Split when taken: 1. the filming script (`docs/plans/demo-reel.md`); 2. the hero and README
words, with the empty clip container; 3. the clip, once filmed on the rig.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C23 and D2: the script's first beat no longer films a person walking; a hand or a shadow, or the owner films it themself, and only when the owner asks (promo-videos-with-more-features holds the rules).
