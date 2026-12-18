---
id: site-landing-plain-language
title: Landing page in plain words: say what lumap does first, split users from developers, cut the jargon
status: open
priority: 2
area: site
files: [site/index.html, site/styles.css, site/app.js, tests/site/app.test.mjs, README.md, scripts/check_site.py]
depends: [docs-screenshots-five-workspaces]
added: 2026-12-14
---

From the docs review of 2026-12-14.

What is good and stays: the look (dark REX ink with the one signal accent), real screenshots
and real renders, the download button that follows the latest release and says its version
and size, the honest "Windows only for now" for other systems.

What is wrong: the page reads like a changelog. It lists everything lumap can do, at one
volume, in the words of the code.
- The hero's paragraph names eight features in one sentence and ends "Geometry is verified
  against a CPU reference renderer on every push". It never says, in plain words, what the
  product is for.
- The step cards say "Drag corner-pin homography handles or bicubic Bezier points".
- Twelve feature cards of equal weight, among them "DS4Windows & Room Lamp: 0-30 Hz modulated
  dual-motor controller rumble, direct Sony HID lightbar LEDs, optical controller location
  scan", "Room-aware AI Companion: HTTP, OSC, Python & Node SDK (lumap.companion.v1) with
  SafeMap legibility solving" and "CLI & Lab HTTP API".
- The strip under the hero says "Game & Companion SDK: Unity Stage Kit, Vision OSC & SafeMap
  AI".
- The FAQ opens, expanded, on "Do I have to re-map my game inside Unity for slanted walls?".
- "Install it, plug in, go" has four steps, and two are for developers (`lumap export-stage`
  into `Assets/StreamingAssets`, `cargo build --release`), followed by a note about not
  committing camera device names.
- Nothing moves. A product about light and motion is shown as still pictures.
- The navigation is Workflow, Features, Looks, Build, Control, Docs, GitHub: seven items, and
  Download is not one of them.
What the others do: MadMapper's home is large pictures of real projects, then cards to
Documentation, tutorials, trainers and the forum; the product's vocabulary waits for the
docs.

Changes:
1. Hero: one sentence that a stranger understands (along the lines of "Turn a wall, a room
   or an object into a screen with a projector"), a second line with three outcomes, Download
   and "Follow your first show" (the tutorial) as the two buttons, and a short loop from
   `docs-motion-clips` when it exists, else the editor screenshot.
2. "How it works" as the five workspaces, named as the app names them, one plain sentence and
   one fresh picture each (`docs-screenshots-five-workspaces`).
3. Three bands by what the reader wants, each with at most three outcomes and a link into the
   docs: "Run a show" (map, looks, cues and music, go live, the phone remote), "Leave a room
   on" (Ambient, automations, back after a restart), "Build on lumap" (one band that links to
   the Developers area; games, companion SDK, OSC, the lab).
4. Twelve cards become at most six, each an outcome, not a list of mechanisms.
5. Words. Above the "Build on lumap" band none of these appear: homography, bicubic, Bezier
   mesh, linear-light, SafeMap, source_quad, room_view, HID, wgpu, oracle, REST, SDK. Say what
   the user gets ("straight lines stay straight on a slanted wall"). The CPU reference
   renderer is a real difference from other tools: keep it, once, in a sentence a
   non-programmer follows ("every release is checked pixel by pixel against a slow, exact
   renderer").
6. Looks: the eight best and "See all 57" (`docs-looks-gallery`).
7. FAQ: newcomer questions first (what do I need, do I need a camera, which projectors, is it
   free, does it phone home); none expanded on a developer question.
8. Install: two steps for a user. Building from source and the Stage Kit move to Developers.
9. Navigation: Features, Looks, Docs, Developers, Download.
10. Keep the README's opening in step with the new hero.

Constraints: `scripts/check_site.py` (one `h1`, alt text, https, no inline handlers, anchors
resolve; other pages and the README link to `#how`, `#features`, `#looks`, `#build`,
`#control`, `#install`, `#faq`, `#docs`: keep the ids or update every link); any new behaviour
in `site/app.js` is tested to 100 % in `tests/site/app.test.mjs`; the `data-latest-installer`
and `#download`, `#download-meta`, `#unsupported` hooks that `app.js` uses stay.

Done looks like:
- A person who has never heard of lumap can say what it does after the first screen. Try it
  on one person and write what they said in the PR.
- None of the listed words appears above the developer band.
- `cargo xtask site` passes; screenshots at 1366 px and 375 px in the PR; the page is not
  heavier than today apart from the clip, which respects `prefers-reduced-motion`.

Note (2026-12-15, doc-links): 2026-12-15, landing page read in full: it names Light Bridge twice without saying what it is (link it to docs/ambient/room-lamp.html#light-bridge once docs-links-1-explain-every-name is done), says 'Booth Deck' and 'DayCycle', which the app does not have (it says Solar Sun), and 'DS4Windows & Room Lamp' although 0.14 needs no DS4Windows. The landing page should use term links too: docs-links-3 writes only under site/docs, so link by hand here.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
