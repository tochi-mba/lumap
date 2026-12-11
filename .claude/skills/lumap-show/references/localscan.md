# localscan.py: a close-up scan of one object

The room scan reads stripe-band centres good to about 2.4 projector px over the whole room, and
it has holes: bright objects saturate the camera, dark ones return nothing, small ones get a
handful of readings. When an object matters and the room scan is thin on it (a small bowl, a
vase, a glossy lamp, a picture frame, anything curved), scan just that object again: dim stripes
over a box of projector pixels around it, each pattern and its inverse, decoded per camera pixel.
Twelve pairs take about 4 minutes on the phone camera (8 s settle a photo) and give a reading
for most camera pixels on the object, at the level you choose.

Copy it into the run folder:

```bash
cp .claude/skills/lumap-show/scripts/localscan.py $RUN/localscan.py
```

## Use

1. Pick the box in projector px: the object's rough projector position (from the room scan,
   `ScanMap.reading` near its centre, or `photo.png`) with a margin of a third of its size each
   side. Pick the camera box: the object's crop in camera px, with the same margin.
2. Pick the levels from a photo, not by guessing. The phone exposes for the whole picture: with
   the room dark around a lit box it turned its gain up until a white bowl clipped at 252 of 255
   under stripes of level 150, and 85 % of the bowl read the same under a pattern and its inverse,
   so nothing decoded. So keep the rest of the picture at a steady grey (`--surround`, 40 by
   default, the same grey as the closed-loop check), photograph that plain grey, and read the
   object's median brightness `g` there. The object then reads about `g * level / surround`
   (the projector's gamma and the camera's cancel roughly): choose `--level` so that is about
   210, and `--low` (the dark stripes) a quarter of it. A white bowl at 173 under grey 40 gave
   level 50, low 12; a dark object may want 255. The finest bit: 2 (4 px stripes) is the most a
   1280x720 phone camera resolves at about 3 projector px per camera px; 1 gives noise.
3. Make the patterns, then show and photograph each one, on the Show step (4):

   ```bash
   cd $RUN && python localscan.py make --box 480 840 256 256 --level 150 --out art/ls
   for n in $(python localscan.py names art/ls); do
     python $LAB act '[{"do":"show_pattern","projector":"wall","pattern":{"kind":"png","path":"'$RUN/art/ls/$n.png'"}}]' >/dev/null
     for try in 1 2 3; do       # a spinner or a black frame still slips through now and then
       python $LAB snap $RUN/photos/ls/$n.png --settle-ms 8000 --frames 3 >/dev/null
       python localscan.py ok photos/ls/$n.png && break
     done
   done
   python $LAB act '[{"do":"show_pattern","projector":"wall","pattern":{"kind":"clear"}}]'
   python localscan.py decode art/ls photos/ls --cam-box 560 420 760 540 --out ls_pairs.json
   ```

   (`LAB=C:/.../scripts/lab/lab.py`, `mkdir -p $RUN/photos/ls` first.) Run the loop in the
   background; check the first photo is the room before waiting for the rest. `ok` fails a photo
   whose mean brightness is under 3 or more than a quarter away from the median of the photos
   already in its folder: on the rig, 2 of 24 photos taken with an 8 s settle were still the
   phone's spinner (means 1.4 and 8.5 against 17).
4. `decode` prints how many camera px decoded and how many stayed undecided. Undecided pixels
   are where pattern and inverse differ by less than `--min-diff` (6 grey levels): off the box,
   black, or too dim. A decode under about a third of the object's pixels means the level is
   wrong or the box missed it: look at one photo pair.
5. Use the pairs like the room scan's readings: `fit_poly_map` over the pairs on the object for a
   curved thing, `fit_h` for a flat face, or the pairs themselves near a point. Restrict them to
   the object's camera outline first (`inside(poly, x, y)`), or the wall behind pulls the fit.

**Bright objects lose the fine stripes.** On a white box, a white lamp and a pale carton the
4 px and 8 px stripes were unreadable (the camera blooms on white): a decode that insisted on
the finest bit kept 2,356 readings of a possible 15,000. `decode` prints the readings by the
finest stripe each pixel could read; when most stop at 16 px, decode again with `--coarse 4`
(keep readings that got down to bit 4, 16 px bands): 15,422 readings. Their band centres scatter
about 7 projector px rms, which is quantisation, not error, and a plane or homography fit
over thousands of them is good to a pixel. Don't use coarse readings one at a time (near a
point, or to find an edge).

`make` gives each axis its own top bit from the box's width and height (`--bits 10 2` by
default: up to 1024 px, down to 4 px), so a wide, low box takes no photos of stripes taller
than itself. One box can cover several objects standing together (a box, a lamp and a carton
on a table: one 20-photo run), as long as the level suits the brightest of them.

Readings from this are band centres too (`2 ** bit` px wide at the finest bit), so expect about
1 to 2 projector px of scatter; the fit averages it out over hundreds of pairs.

The code is `.claude/skills/lumap-show/scripts/localscan.py` (138 lines): read it there when a
name in the table needs more than its one line.
