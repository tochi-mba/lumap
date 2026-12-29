---
id: room-fx-occluder-peeking-and-scan-planes
title: Room FX occluder peeking, real-scan anchoring, and upright scan planes
status: untested
priority: 1
area: room-fx
gear: [projector, webcam]
session: camera-and-scan
todos: []
added: 2026-12-29
last_tested: ""
---

Takes about 25 minutes on a real cluttered room with curtains, shelves, boxes, or doorways, with
the projector placed slightly off-axis (slanted) so plane rectification and cutout edges are
actually tested. Keep your back to the projector lens.

## Setup

- A projector aimed at a real wall from an angle (not dead centre), with at least one protruding
  object such as a shelf, curtain, cupboard, or window frame.
- A webcam (or phone camera) that sees the entire projected area, connected in **Rig** -> **Camera**.
- A fresh room scan run with **Keep photos** enabled so you can compare the scan photo against the
  live wall.
- The **Library** open in **Design** with filter *Room FX*.

## Steps to try

1. Run **Scan the room** from an off-axis projector position. Inspect the fitted surfaces on the
   canvas and in **Scan details**.
   *See:* slanted wall faces rectify into clean, upright planes; adjacent surfaces meet cleanly
   without twisted quads, doubled edges, or slanted text.
2. Check any cutout, doorway, or window opening in the wall (or a dark TV/curtain recess).
   *See:* cutouts and unreached shadow interiors stay clean and dark instead of trapping floating
   highlights or stray lines across the opening.
3. Add **Peekaboo** from **Design** -> **Library** (*Room FX*). Watch for a full minute and press
   *Big moment now* (or `E`).
   *See:* creatures rise *out* from behind real curtains, shelves, cupboard sides, and cast
   shadow rims into unobstructed wall space, with paws resting on the rim and bodies clipped cleanly
   behind the occluder. Nothing peeks inward onto a curtain or floats on bare flat wall.
4. Switch through **Corner cobwebs**, **Hanging lanterns**, **Perching fireflies**, **Cascade and
   pool**, and **Snow that settles**.
   *See:*
   - **Corner cobwebs** hang between real corners/unreached rims and stay out of occluder interiors.
   - **Hanging lanterns** dangle below real ledges without painting light inside unreached patches.
   - **Perching fireflies** gather near ledges/corners and stay off keep-dark clutter and unreached cutouts.
   - **Cascade and pool** flows cleanly between real ledges without pooling deep inside unreached voids.
   - **Snow that settles** piles on real ledges and masks light out of solid unreached occluders.
5. Try one of the 160-wide granular Room FX (such as **Slime Roads** or **Coral Edge**).
   *See:* edges look smoothly interpolated (bilinear upsampling) rather than blocky stair-steps,
   and stay cleanly inside the reachable border.
6. Walk past the beam with *Live camera reaction* enabled on **Peekaboo** and **Snow that settles**.
   *See:* creatures duck away cleanly and snow responds to your shoulders without bleeding into the
   cutout border.

## What good looks like

- On a slanted projector setup, fitted scan planes look upright and square, and cutouts/windows
  stay crisp and clean with zero stray glow inside them.
- **Peekaboo** always peeks *outward* from real occluders, curtains, and shelf tops into open wall
  space, never inward onto the curtain or floating mid-wall.
- **Cobwebs**, **Lanterns**, **Fireflies**, **Waterfall**, and **Snow** respect real unreached
  occluders, cast shadows, and keep-dark clutter consistently.
- Smooth bilinear upsampling prevents coarse pixel blocks on 160-wide granular Room FX.
- Every effect fades cleanly to black before the projector's scanned border so no lit rectangle
  shows on a dark wall.

## What a fail looks like, and what to note

- A **Peekaboo** creature peeking *onto* a curtain or flat wall, or floating without an edge/rim.
- Light bleeding into a solid unreached shadow, dark TV, or window cutout during **Cobwebs**,
  **Lanterns**, **Fireflies**, **Waterfall**, or **Snow**.
- Skewed/trapezoidal scan planes on an off-axis projector that should have rectified upright.
- Note: projector angle and distance, which Room FX showed the fault, a photo of the wall next to
  the scan photo, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Scan a nearly bare flat wall (no shelves or curtains): **Peekaboo**, **Hanging lanterns**, and
  **Corner cobwebs** should show nothing or very little rather than inventing fake occluders.
- Toggle **Respect keep-dark clutter** off and back on: verify clutter areas release and re-mask
  cleanly across all tested effects.
- Stand right on the edge of a curtain shadow while **Peekaboo** runs *Big moment now*: verify
  paws stay aligned with the rim and creatures duck rather than clipping backwards.
- Run a second scan after moving a curtain slightly: verify **Peekaboo** and **Cobwebs** re-anchor
  to the new rim.
- Compare the **Whole room** view against the individual projector view for any slanted plane
  twist or seam mismatch.

## Back to normal

- Press `Ctrl+Z` to remove the test Room FX sources, or delete them from **Layers**.
