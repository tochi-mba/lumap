---
id: tryout-steps-nothing-builds
title: Seven things the try-out sheets expect that nothing builds and no to-do names
status: open
priority: 2
area: app
files: []
depends: []
added: 2026-12-22
---
Found by the review of tryout/ on 2026-12-22 (each sheet marks the step 'Not built yet'). Wire each or take its words away: (1) a visible one-second handover when a second camera takes over (use-phone-camera-and-borrow-colour); (2) a fine grid drawn through the scan's map (a-fine-grid-on-a-flat-wall-stays-straight); (3) any on-screen view of the scan's error map and the proof sheet, which are written to files the app never shows or links to (every-reading-says-how-far-off); (4) F1 opening the guide page for the workspace: it opens the key list, and the ? button in the top bar does something else (contextual-help-and-offline-docs); (5) recentring the aim while painting with a controller (controller-gyro-radial-menu-and-grab); (6) choosing which surfaces the Path Light lights (bedside-dock-winddown-focus-and-pins); (7) a card dealt to one player's phone only (phones-as-players-and-crowd-voting). UI/UX: each is something a person looks for because the guide or a sheet promised it; where it is built, it gets a plain label and an accessible name; where it is not, the guide and the sheet stop promising it. Split when taken: one change per item. Done: each item has a UI test through the real way in, or its words are gone from docs/ and tryout/.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
