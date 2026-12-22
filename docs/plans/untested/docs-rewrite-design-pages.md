# docs-rewrite-design-pages: written 2026-12-22, not built or run

Sixteen pages of `docs/design/` rewritten: tasks in steps, right-click menus as tables, the strobe's
seizure warning as a callout. Markdown only.

## Files changed

- `docs/design/`: `surfaces.md`, `corner-pin.md`, `bezier-mesh.md`, `masks-and-pins.md`,
  `align-lock-order.md`, `canvas.md`, `whole-room.md`, `picking-surfaces.md`, `focus-map.md`,
  `design-on-the-room.md`, `camera-as-content.md`, `looks.md`, `media.md`, `clocks.md`,
  `status-and-now-playing.md`, `style-packs.md`
- `todo/docs-rewrite-design-pages.md`: a note
- This sheet

No page was added or moved, so `docs/nav.json` is as it was. `site/docs.html`, `site/docs/` and
`site/sitemap.xml` are stale until `cargo xtask docs` is run.

## Tests written

None. These are the checks to run, in this order:

1. `cargo xtask docs` (makes the site's pages; commit them)
2. `cargo xtask check-site-docs` (stale pages, dead links, names nothing explains, unused terms)
3. `cargo xtask check-docs` (labels against the code, counts, banned words, TOML)
4. `cargo xtask check-em-dashes`
5. `cargo xtask check-secrets`
6. `cargo xtask site`
7. `python3 scripts/todo.py check`

The writer ran a rough Python copy of the label, name, count of words and link checks. It is not the
gate. It found no label missing from the code and no dead link.

## To check by hand in the app

- Follow each numbered list once: add a surface, fit it, bend it, cut out a shape, pin a point, make a
  straight screen, use the found surfaces, pick a thing in the photo, lay a picture over the room.
- Right-click each place in the tables of `canvas.md` and compare the menu with its row.
- *View* > an extra camera and an audience seat: corners can be dragged there, as the table says.
- *Style* in Perform and in LIVE LOCK is the ambient scene's style pack.

## To check on the real rig

- `focus-map.md`: the colours of *Focus map* on a wall with a box in front of it.
- `camera-as-content.md`: pull the camera's cable. The last picture stays, and it comes back in about
  eight seconds.
- `media.md`: the first file dragged on Windows, and pasting a picture.

## Least sure of

Kept from the old pages, and not found or not followed all the way in the source:

- `media.md`: that the first dragged file takes a few seconds on Windows; that a mapped drive letter
  works; what each kind of missing file falls back to; the times at which a missing file is tried again.
- `status-and-now-playing.md`: that Windows asks for the location before it gives the Wi-Fi strength;
  that a stopped reader is taken down after a few seconds; what each state looks like.
- `clocks.md`: the details of each face (twelve dots, five seconds, the colon every ten seconds).
- `looks.md`: "at most three beats a second", and that every other look dims between beats.
- `design-on-the-room.md`: that a room view uses the masks in the camera's space. The page now only says
  that masks still work.
- `focus-map.md`: that the Library's *Best for clock/text* needs a line readable from across the room.
- `picking-surfaces.md`: that a picked round thing keeps its circle round on a slanted wall.
- `canvas.md`: that a folded curved surface shows its folded part back to front.

New words that are the writer's own reading of the code:

- `focus-map.md` names the two tints yellow-green and orange-red, from the numbers in `theme.rs`.

## Left on the to-do

- Pictures: they wait for `docs-screenshots-five-workspaces`. No page has one yet.
- `docs/interactive/audience-view.md`: named in the to-do, left for the rewrite of `docs/interactive/`.
- `room-effects.md`, `library.md`, `widgets.md` and `room-widgets.md`: not touched, others hold them.
- `creatures-and-illusions.md`, `screens.md` (over 1200 words) and `somebodys-in-there.md`: not touched.
- `looks.md` and `media.md` are still over the 1200 words of `docs/STYLE.md`: each wants a split.
- The TOML of `room_edges` and `room_view` still stands in `design-on-the-room.md`: moving it means a
  change to `docs/reference/project-file.md`.
- The strobe warning says what the app does today: each look is held by itself. The lead's decision D7
  (one limit for the whole wall, faster strobe behind an owner switch) is not in the code. Change the
  words in `looks.md` and `media.md` with `made-things-stay-safe`.
- Counts of looks were left as they were in `looks.md` and `media.md`.
- The steps were not followed in the app by the writer.

## Second reading

By a reader who did not write it, 2026-12-22, by reading only: nothing was built, run or tried in the app.

Checked against the source:

- The labels, menus, keys, numbers and addresses of the sixteen pages, and the canvas tables row by row.
  The corrected labels are right: *Even out bright and pale*, *Pick a thing in the photo*, *Simulate room
  optics*, *Unreached shadows*, *Room edges*, *Match the content's shape*, *Style*.
- Light and people. Each generator is held under 3 flashes a second (`flashing.rs`, `flash_tests.rs`), and
  the table of held speeds is right. Nothing holds the whole wall, and nothing holds films. No warning
  or safety sentence of the old pages was dropped or weakened. "At most three beats a second" is true:
  `BEAT_GAP_LEAST` in `crates/lumap-session/src/pulse.rs`.
- The rest of "Least sure of", settled as true: the first file dragged on Windows (`file_drop.rs`), a
  mapped drive letter (`local_path.rs`), what a missing file falls back to and when it is tried again
  (`mend.rs`: 2, 4, then 8 seconds, once a minute for the same file), the Wi-Fi strength without the
  location permission (`device_status.rs`), the clock faces (`timepiece/`), masks on a room view
  (`scene.rs`), *Best for clock/text* (`rank_surfaces_for_text`), a true rectangle for round things
  (`outline_surface/shape.rs`), folded surfaces (the renderer culls nothing), and the colours of
  *Focus map* (`theme.rs`).
- The gates, by a Python copy of the label, name, anchor, link and term checks, and the banned words. They
  say nothing about these pages. The 14 "unexplained name" lines are false alarms. No entry of
  `docs/ordinary-names.txt` loses its last use. No link into the pages is broken. `todo.py check` and
  `check_site.py` pass.
- No number of looks was added or changed.

Fixed:

- `docs/design/looks.md` and `docs/design/media.md`, the two **Warning** callouts: a shared window and
  another program's picture can flash too fast as well, not only a film.
- `docs/design/clocks.md`, "More on each face": in a bright room *Hands*, *Digits* and *Bauhaus* drop
  their seconds.
- `docs/design/corner-pin.md`, "Catch on edges": the grid catches only while it shows.
- `docs/design/media.md`, "Add media, or paste": with nothing selected, a file fills the first projector's
  picture when that projector has no surfaces.
- `docs/design/status-and-now-playing.md`, "How it works": only the song is taken down when its reader
  stops. The page has no gauge, and a reader that hangs takes 45 seconds to be noticed, not a few.

Could not be decided by reading: how each thing looks on the wall, how long the first drag on Windows
takes on a real computer, and whether a mapped drive that hangs is slow.

Tests: none were written, so there is none that fails without the change.

Verdict: `ready for the lane`, after `cargo xtask docs` has made the site's pages.
