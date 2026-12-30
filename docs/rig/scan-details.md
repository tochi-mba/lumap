---
updated: 2026-12-22
related: [scan.md, scan-daylight.md, calibration-studio.md]
---
# How a scan works

What the scan sheet shows while it runs, where scans are kept, and how the scan checks its own result.

You do not need this page to scan: see [Scan the room](scan.md).

## Watching a scan

The scan sheet shows the wall twice while it learns it: "On the wall" is the camera's live picture with the projector's pixel
grid drawn over the real wall, and "Through the projector" is the same wall as the projector sees it, sharpening like a photograph.

- Parts that stay dark in the second picture are parts the camera cannot see.
- Point at a spot in either picture, and the other shows where that spot is.
- The line under the pictures says what to do when photos are taken again.
- After the scan, **Fine grid from the scan** under **Set up** in the Library draws thin lines every 20
  projector pixels through the scan's own map of a flat wall, with no numbers or names. Straight lines on
  the wall confirm the map; waves or steps mean: scan again.

<details>
<summary>How it works</summary>

The scan sheet shows what lumap learns as it learns it, in two pictures. **On the wall** is the camera's live picture
with the projector's own pixel grid drawn over the real wall: every stripe pair the camera reads adds the lines
between its stripes, which are exactly where projector columns and rows land, so the grid doubles (1 line, then 3, 7,
15, 31) and bends over corners and around objects. The middle and quarter lines carry their pixel number.

The room outside the projection is dimmed; a hatch in the warning colour marks parts of the projection the camera
could not read. **Through the projector** is the same wall from the projector's point of view, developing like a
photograph out of the camera's colours: bars while the stripes across are read, then tiles that sharpen into the
picture. Parts the camera cannot see stay dark and dotted, so a cut-off edge shows early.

Point at a spot in either picture and the other shows where that spot is, as a box that shrinks pair by pair.

Under the pictures: how exactly every pixel is placed so far (first to within tens or hundreds of pixels, halving as
the scan goes and stopping where the camera's eyes stop); a ladder with one rung per pattern, filled by how clearly
the camera read that size of stripe (hollow: too fine for this camera, lumap fills in from the wider ones; a dot: the
pair was photographed twice); what the camera is doing with the pattern that is up (**Projected**, **Seen**,
**Steady**, **Photographed**) with its measured delay; and what the white and black photos said about the room's light
and how much of the view the projection fills.

</details>

## When a new scan replaces the old one

A new scan never writes over the one your show has. It goes in all at once, and only when you take it. A scan that you stop, that
fails or that you put away leaves the show as it was. Undo after taking one in brings the old scan back whole.

<details>
<summary>How it works</summary>

A new scan never writes over the scan your show has. Each projector's new scan is written whole in a folder of its own
beside the old one (`<projector>.scanning-...` inside `<show>.scan/`), every file is made sure to be on the disk, and
only when the scan is taken into the show does it go in, all at once: in the projector's own folder when there is none
yet, otherwise in a folder of its own beside it (`<projector>.take-...`).

A folder that is there is never written over, so another window on the same show, an autosave you have not decided
about yet, or a show file from another computer still finds its scan. So a scan you stop, one that fails part-way (on
the second projector, say), one you put away with **Keep the old scan** when it asks about surface positions, or a
computer that stops while it saves, leaves the show and its scan folder as they were.

A projector whose new folder cannot be put in place (a full disk) keeps its old scan and the sheet says so. Files of
the old scan that the new one has no more (the views of a camera since removed) go with the old folder rather than
being read as part of the new scan. A half-written folder left by a computer that stopped is cleared the next time
that projector is scanned.

Undo after taking in a new scan brings the old scan back whole, and Redo the new one: each stays in its own folder, so
what the projector's folder holds is always the scan the show says it has. Opening a show never removes a scan.

Saving it removes only the scan folders this window made since it opened the show that never reached a saved file or
an autosave and that nothing can bring back any more: not the show, not Undo or Redo, not its autosave. A scan a saved
file has named is never removed, since a copy of that file or another window may use it.

If the show or its autosave names a scan that is not on this computer, saving removes nothing, and after you bring
back an autosave the scans taken before stay.

So the show's scan folder can be left holding scans nothing uses: every scan a saved file or an autosave once named,
the ones Undo could still bring back when the show was last saved before it was closed, scans taken before an autosave
was brought back, a scan taken in shortly before lumap stopped and never saved, and folders another window made. They
take room on the disk and do nothing else, until you clear them with **Remove unused scans** (below).

Save As copies only the scans the show has into the new show's folder; undo there can still reach the scans in the old
show's folder. Save As never writes over a scan that is already in the new place.

When you save over another show's file, or beside a show whose scans share the folder (`gala.toml`, `gala.lumap` and
`gala.lumap.toml` all keep theirs in `gala.scan`), or a show is saved for the first time into a folder that still
holds a scan, the scan already there keeps every file, and the show you saved gets its own copy in a new folder beside
it (`<projector>.take-...`). That copy is named by the file you saved, so it is never removed.

Walkaround photos already in the new place are kept too: the show's own photos get their own copy in a new folder
beside them (`walkaround.photos-...`), which the show file names, and a show with no photos yet gets a place of its
own there, so it never reads another show's photos as its own. The old show's photos stay where they are.

If the copy cannot be made, nothing half-copied is left, the show goes on using its photos in the old folder, and the
status bar says so. Save As onto the show's own file, however it is written, copies nothing. Plain Save to the show's
own file copies nothing either: it only brings in a scan still waiting from before the show had a file.

A scan is taken only into the show it was made for. If another show was opened, or this one
saved under a new name, while the scan ran, or a show started, the new scan is put away, the
show is not changed, and the sheet says why: scan again. A projector removed or given another
size while it was being scanned keeps the scan it had, and so do its surfaces.

</details>

## When a scan no longer fits

Turning, flipping or cutting the camera's picture in lumap never costs a scan. All of it turns along, pixel for pixel:
the map between the camera and the projector, the photos, the bend of the lens, the guard spots, the found areas and
their names, and where the camera saw each controller. It takes a moment (*Turning the scan too...*). It works for
several projectors and for every camera in the show, while a scan runs, and with Undo.

The files stay as they were scanned, so turning back gives the very same scan. What is added while the picture is
turned or cut (a close-up, a nudge of the camera, a picture put back) goes into the whole scan too, so bringing the
bars back later loses nothing. A close-up that is under way stops and says so: look closer again.

Three things lumap cannot follow. The **Camera** card in Rig says which one it is, with one button
that puts it right, and so do the check before going live and
[It looks wrong](scan.md#it-looks-wrong):

| What the card says | Why | What to press |
| --- | --- | --- |
| The black bars were cut off when the room was scanned | An older lumap did not write down how large the whole picture was. | **Cut the bars again**. Often lumap works it out by itself once the camera is on. |
| The camera sends a picture of another size | The camera or its app was set to another shape or size of picture. | **Scan again**, or set the camera back. |
| The camera itself was turned on its side or upright | The phone was scanned one way round and stands the other way now. | Turn the phone back, or **Scan again**. |

The last two are told from the camera's picture while it is on, not during a show. The scan stays
in use until you scan again, since lumap could be wrong about them.

## Removing scans nothing uses

Old scans take room on the disk. To clear them:

1. In Design, open the **Tools** menu and choose **Remove unused scans...**. It lists the scans that nothing uses any more, each with its
   size.
2. Press **Move these scans away**. **Keep them** changes nothing.

lumap moves them into a folder of its own and deletes nothing. After 30 days the same window lists them again, with
**Delete the old scans for good**. That cannot be undone.

If it lists nothing, it says why: the show was never saved, a scan or a show is running, or a file or drive that may need the scans
cannot be read.

<details>
<summary>How it works</summary>

*Remove unused scans...*, in the **Tools** menu of Design, lists the scan folders in the show's `<show>.scan` folder
that nothing names any more, each with its size and when it last changed, and asks before it does anything.
**Keep them** is the default (Enter and Escape keep them too); only **Move these scans away** moves them. From the
command line, `lumap scans --clean show.lumap.toml` prints the same list and changes nothing; add `--yes` to move
them.

Both read the recent list and the setlist saved last (the window reads the playlist open in it too). They refuse while
that setlist does not read or is on a drive that is not here, and say so when it was deleted. Both refuse while
another lumap is open on the computer, since they cannot see what its Undo and Redo bring back; a lumap started with
another settings folder cannot be seen at all, so close any other lumap first.

A folder is listed only when it holds a whole scan (its `scan.toml`), is a projector's folder or a scan taken in
beside one (`<projector>.take-...`), and nothing names it: not the show as it is in the window, saved or not; not any
state Undo or Redo can bring back, whatever the step; not the changes on the undo-tonight list; not a scan the window
loaded this session; not its autosave; not any show, autosave or room mapping file in the show's own folder
(`gala.toml`, `gala.lumap`, `gala.lumap.toml` and a copy a file manager made beside them all count); not an [earlier
version](../get-started/files.md#earlier-versions) of any show in that folder; and not the shows on the recent list or
in the playlist, wherever they are.

Each counts by every scan and media name it holds and by any path in it that ends in the folder's name. A TOML file in
the show's folder that is plainly not a show counts only by its text. No folder whose name starts with `walkaround`
(the walkaround photos) is ever listed.

It lists nothing and says why while the show has never been saved, while a scan runs, during a
show, while a rule is being tried, while a file that could be a show cannot be read as one (move
it out or open it in lumap and save it), while a show on the recent list or in the playlist is
on a drive or in a folder that is not here, while the show or its autosave names a scan that is
not on this computer, and while a link or junction stands where a scan folder would be: lumap
never moves a scan through a link.

Moving is a rename on the same disk, never a copy: each folder goes whole into a folder of its own in
`<show>.scan/.lumap-removed/`, beside a small file that says lumap moved it and when, and the status bar says where.
After 30 days, as for a deleted room, the same window and command list it again under
*These were removed more than 30 days ago*.

Moving never deletes them: only the separate **Delete the old scans for good** button, shown only when there are some,
deletes them, and from the command line only `--delete-old` does (`--yes` leaves them). That cannot be undone. lumap
never deletes anything in that folder without its file, nor one whose date is before 2020 or ahead of the computer's
clock, so a wrong clock keeps scans longer, never shorter.

</details>

### Put a removed scan back

The same window lists every scan that was moved away, under **Scans moved away**, with its size and
when it was removed. It stays open after **Move these scans away**, so a slip is put right at once.

- **Put back** moves the scan whole into the show's scan folder, by a rename, so it needs no free
  room on the disk. When a projector of the show names it, the show uses it again at once.
- When a scan of that name is there now, lumap does not write over it: the button says the free name
  it goes back under after *Put back*, such as `left.take-back`.
- It works also when nothing can be removed, such as when the show names a scan that is missing: that
  may be the very one to put back. During a show and while a scan runs, nothing is moved.
- If part of a scan is gone, the window says so and leaves what is left where it is. A folder in there
  that lumap does not know is left alone too.
- A scan always goes back into the scan folder of the show it lies beside, also after the show was
  copied to another drive. Nothing else in the small file beside it is believed.

If a file of the scan is open in another program, Windows refuses the move. Nothing has changed then:
close the program and press the button again.

## Photos kept with a scan

**Keep this scan's photos** keeps every photo of a scan, so that a later lumap can read it again. How to use it is in
[Scan the room](scan.md#keep-a-scans-photos).

**Note:** if you copy the show and its `.scan` folder yourself, the photos of your room are copied too. Delete them first when the copy
is for somebody else.

<details>
<summary>How it works</summary>

With **Keep this scan's photos** ticked, a scan writes each photo as it takes it, without losing any detail, into a
folder `tape` inside the projector's scan folder. A file beside them, `tape.toml`, says of each photo what the
projector showed, which round it belongs to (a scan starts over when lumap turns its light down or the camera moves),
how bright the projector was, how far the camera had moved and what the camera was set to.

Photos a scan took again and did not use are kept as well. A drift check, a close-up and a walkaround spot keep none,
and with several cameras only the photos of the main one are kept.

**Read this scan again** gives the same readings, bit for bit, in the same version of lumap. If the
camera was nudged or turned since, and lumap moved the scan along, the new reading is moved the same
way. What other cameras saw is taken over from the scan the show has; close-up readings are not, so
sharpen the unsure spots again afterwards. The new scan has the photos too. They take no more room
where the disk can give one file two names.

It is greyed, with the reason, when:

- a show runs (deleting is greyed then too);
- lumap was closed or the computer went off while the photos were being written, so they stop part-way;
- some photos are missing or damaged, or a newer lumap kept them.

lumap also refuses, and says why, while another scan runs, when the projector has another size now, and
when the camera was turned so that the photos do not show all it sees.

**Where the photos go.** Photos of a show that was never saved move into its scan folder with the first save.
*Save As* leaves them with the old show and says so. An exported or saved room, and a show a room is loaded into,
never have them. If you copy the show and its `.scan` folder yourself, the photos in it are copied too: delete them
first when the copy is for somebody else.

*Remove unused scans...* counts them in a scan's size and moves them with it; **Delete the photos** finds them there as
well. Stopping a scan, or keeping the old one when it asks, deletes the new photos.

**Room on the disk.** lumap starts keeping photos only with 500 MB free. It never waits for the disk
during a scan: when the disk refuses or falls behind, the photos are given up and the result says so.

</details>

## What a scan can know

Before trusting any size or depth from a scan, lumap says how much the scan could actually measure:

- **lumap knows this room's depth and shapes.** Depth, angles between surfaces, and shapes all agree and are checked from more than one direction.
- **lumap knows the depth here, but is not sure how the walls lean.** Depth came with help from the last scan, so wall tilt is not guaranteed.
- **lumap knows the shape of each surface, but not how far things stand out. Scan from a second place to get depth.** Each face's shape is readable, but there is no reliable depth yet.
- **lumap found the surfaces, but nothing in view checks how far they stand out or which way they face. Scan again with one more surface in view that faces another way, like a board stood at an angle.** The view needs a third face turning another way to check the others.
- **One flat wall: no depth here.** A bare flat wall still gives a good surface, with nothing extra to do.
- **The scan saw too little to measure the room. lumap placed things the simple way. Scan again with the room darker.** Too few clean readings came back to measure the room.

If a scan contradicts itself, lumap refuses its sizes with **This scan does not agree with itself, so lumap does not trust its sizes.** and offers **Scan again**.

For two-scan depth (from two cameras together or two walkaround spots), lumap also checks each solved face normal against the straight horizontal edges seen on that face in the photo (the **3 degree rule**): if any checked face disagrees by more than 3 degrees, the room depth is refused and shapes stay flat (or fall back to the single-scan answer), showing: *"Depth not sure: the walls did not line up with the edges in the photo. Shapes are kept flat. Scan again from another spot for depth."* Featureless faces with no long straight edges are marked **not checked**, never wrong.

For single-view scans and fallback results, lumap evaluates the room's flat faces, straight photo edges, and the camera's honest lens uncertainty on a background thread (and keeps that verdict beside the room), while flat walls and sparse scans answer right away without delaying the results sheet. Multi-view scans wait for the camera lens check to finish before grading the room so a measured lens is never replaced by a guess.

## When the end of the light cannot be found

Room effects fade out before the place where the projector's light ends. When the camera read less than
5 % of the projector's picture, lumap cannot tell where that is and uses the whole picture, so effects
may show its edge. The result then says so. Darken the room or face the wall more squarely, then scan
again.

## How the scan checks itself

When a scan ends, lumap looks over what it read and, when doubtful cells exist, runs **one short second pass** of at most 20 photos over the whole picture (about 40 to 50 seconds). The sheet says *Looking again at the parts lumap is not sure of* with the time left; **Stop scanning** keeps the scan as it was before the pass, and blackout or starting a show ends it immediately. If somebody walks through the light and breaks a pair's sum check, the sheet says *Something moved. Taking that photo again.* once and repeats the pair. A second round runs automatically only if it would improve at least 2 % of the lit area (two rounds at most).

The by-hand close-up checks stay available for a single surface or box: **Look closer** in a surface's inspector checks that one surface close up whenever the room is not showing. Reading the close-up photos runs in the background so the window keeps responding (*reading close-up...*).

<details>
<summary>How it works</summary>

When a scan ends, lumap looks over what it read before it says it is done.

It cuts the projector's picture into squares of about 64 pixels and scores each for doubt: places it read nothing or
only guessed, readings that are truly noisy or unsure (a clean coarse-band stripe edge is not flagged when its own error
is small), readings that disagree with their neighbours, glare (places
**clipped** in the photo: so bright that they are plain white, with nothing left to read), places the daylight washed
out, places too dark to read, and the edges of things standing in front of others, with a little more weight where a
surface's outline runs. For older scans saved without error grids, it falls back to flagging places that read only the
coarse stripes.

Doubtful squares of the same kind join into boxes, and the worst are checked again close up, one by one, each with
settings of its own: glare is lit dimmer (a glossy white box at 110 of 255, or lower where it still clips) on a black
surround, dark and washed-out places at full brightness photographed slowly, an edge with finer stripes.

Before any stripe, the box is lit and then dark: where the projector brightens it by less than three grey levels (pale
paint far off in daylight) the place is left, "too bright here to read". At most six places and about four minutes.
The sheet says *Checking 3 unsure places close up: the white box (glare), ...* with the time left;
**Skip the close-up checks** stops them.

A close-up is merged only where it agrees with the map around it: a finer reading replaces a coarse one, a hole is
filled, and where it disagrees (a camera knocked between the two) it is flagged and the scan is left as it was.
`scan.toml` lists each place checked, why, with what settings and what it changed (`[[closeups]]`). Untick
**Check unsure places close up after a scan** in Settings to turn it off.

*Look closer* in a surface's inspector checks that one surface close up whenever the room is not showing.

What the projector cannot reach (the shaded shadows in the scan results and on Design's canvas) is decided by the light
that comes straight from the projector, not by how bright a place looks: a shadow behind a chair that glows with light
bounced off a pale wall is not reached, and dark wood the projector lights is.

The scan keeps that direct light in `direct.png` and where bounced light flipped stripes in `glow.png`, beside its
other files, so a reopened show answers the same way and the close-up checks know where the glow was. A scan made
before these files were kept judges by brightness, as it did then; scan again to get the new answer.

</details>

## What counts as an edge

The projector's own light ends somewhere on the wall, and that line is not an edge of the room. lumap leaves it out. A real corner that
lies right on that line is left out too: aim the projector so that the corner sits a little inside the picture.

<details>
<summary>How it works</summary>

The projector's picture ends somewhere on the wall: past that line the camera read nothing. lumap calls the part of
the picture the camera did read the projector's **reach**: the smallest shape without dents round everything it read,
less what lies past the camera's own frame. Along the border of the reach the photo, the depth and the readings all
stop at once, so an edge finder would see a strong line there all the way round.

That line is the projector's own rectangle, not the room, so lumap leaves it out of the room's edges.

- An edge counts only inside the reach. An edge that runs along the border of the reach, within
  about 1.5 % of the picture's shorter side (16 pixels on a 1080p projector; more, up to 4 %,
  for a camera with few pixels), is dropped: its outer side is unknown. This covers the soft
  fringe the camera sees where the light stops, too.
- An edge that runs straight across the border and on into the picture is kept: the side of a
  door that reaches the top of the picture still counts. One that meets the border at a slant
  loses its last bit there. Any edge further in is kept.
- A real edge of the room that lies along the border, inside that band, cannot be told from the
  border and is dropped as well. The usual case is a corner of the wall that meets the frame.
  To light it, aim the projector so the corner sits a little inside the picture.
- A dark or hidden thing is not the border: a hole inside the picture, a dark television or
  doorway that runs off its side, the strip of wall a box hides from the camera. Their edges
  stay, except close to the border: the last 5 to 6 % of the picture's shorter side (about 60
  pixels on a 1080p projector), up to 8 % for a camera with few pixels.
- A thing that covers a whole side of the picture, such as a dark curtain from top to bottom,
  does count as the end of the light.
- A small patch read far from the rest, such as a reflection in a mirror, does not count as
  part of the reach.
- When the camera read almost nothing (under 5 % of the picture), lumap cannot tell where the
  light ends, and only the edge of the picture itself counts as the border.

**What it can get wrong.** Where the camera's own frame cuts the picture off, lumap knows it, even when a wide lens or
the corner of the room bends that line. Where the reading stops for another reason (glare, or light too weak to read)
along a line that bends inwards by more than about 4 % of the picture's shorter side, lumap takes the dent for a dark
thing in the room, and a line can show along it.

A scan in a darker room, or with the camera facing the wall more squarely, usually reads further and removes it.

A surface whose whole outline is the border is not suggested, and nothing on the border is there to snap to. The same
rule makes the edges **Trace the room** runs along, the edges drawn over the scan's results and played on the wall after
it, the ledges and corners **Show the room's edges** outlines, the picture of a **Room edges** source, and the depth steps
and rims of the projector's shadows that room effects read.

The edges are worked out again from the scan's photo every time a show opens, so a scan made before this rule follows
it too, with no need to scan again.

</details>

## How surfaces are found and put in order

lumap looks at the camera's photo in three ways at once, because each one misses things the
others see:

- **Straight edges that cross.** Two edges that run alike and two that cross both make a shape when
  an edge shows along most of its outline. This finds doors, walls, frames and shelves on a real,
  grained and shaded wall, where one colour never fills a clean patch.
- **The ground between closed edges.** A panel in a door touches its frame, and the frame the wall.
  What lies between the edges is each thing by itself. A shape both ways agree on counts for more.
- **Patches of one colour, and circles**, for round things and shapes with more than four corners.

Each shape is carried to the projector by the flat surface most of the readings inside it lie on.
A reading that missed the finest stripes weighs less. Where a dark thing gave too few readings,
those just around it are used.

**What is thrown out.** A shape has to be one lit surface. It is left out when most of its inside
gets no light from the projector (told by comparing the photos with the projector white and
black), when its readings need more than one flat surface, when a corner lies well outside the
projector's picture, and when nearly half of its outline or more runs along the border of the
light. Two shapes with three sides in common are one place, and the better one is kept.

**What comes first.** Shapes whose sides show from end to end, the larger ones before the smaller.
Narrow strips come last. The first six are the ones to look at; the rest are less sure. The same
scan always gives the same list.

**Names.** A tall shape with two panels or more, one above the other, is a *Door*, and what is set
into it is a *Door panel*. Everything else is named by its shape and place, because a wrong name
is worse than a plain one.

**What it can get wrong.** A strip of plain wall between two things can look like a surface of its
own. A thing with the colour of the wall behind it, or half hidden, may be missed: outline it with
[*Pick Surface*](../design/picking-surfaces.md). When the list is empty, lumap says why: no
readable stripes, no clear edges, nothing in the projector's light, or nothing flat.

## Relief and the lens bend

From one scan lumap works out how far things stand off the wall, and how much the camera's lens bends straight lines. In the results,
**How deep** and **Grey by depth** show it.

<details>
<summary>How it works</summary>

A scan pairs every camera pixel with a projector pixel. The camera and the projector stand
apart, so all those pairs obey one two-view rule for the whole room (a fundamental matrix
`F`): each camera pixel allows its projector pixel only on one line. lumap fits that rule once,
in `lens::fit_from_scan_with_photo`, together with the camera lens's bend, and every later step
reads it from the scan.

- Which readings: each reading is weighed by its own across/down error from `cam2proj-error.png`
  (keeping the surest share, up to 5000 of them spread over a 24 by 16 grid of cells). Older
  scans without error grids fall back to the finest bands only (4 px wide or finer, else the
  finest 40 %), weighted by band error.
- The rule: 400 random draws of 14 readings from different cells, each solved for the 9
  numbers of `F` in Hartley-scaled pixels and scored on 1200 readings with a loss capped at 2.5
  times each reading's error; the best is refined on all of them in 8 rounds, the cap shrinking
  from 4 to 2. Random draws matter: started from a plain least-squares fit, a weak daylight scan
  stopped at 4 px instead of 1.4.
- The bend: k1 is searched in steps from 0.06 down to 0.0015 round the best, refitting the
  rule each time. A second term (k2), and a bend centre off the middle of the picture, are kept
  only when they lower the misfit by more than chance (an F-test at 1 %). When the photo has long
  straight edges, the k1 that makes them straightest is weighed with the light's: if the two
  differ by more than 3 errors, the edges win only when three or more of them lie in different
  parts of the picture. An extra camera's bend is checked the same way, on its own photo of the white.
- The gate: the rule is kept only when the middle reading lies within its own error of its
  line, and more than 10 % of the cells stand off the main plane by 3 errors. A flat wall, or a
  camera almost at the projector, has no rule: the scan then fits the wall's 8-number plane and
  the bend from it, as before. That bend is refused, and the lens called unknown, when the fit
  still misses by more than 3 times the readings' own error (never less than 1.5 camera pixels, or
  0.15 % of the picture's width): a room with depth is not a bent lens. It is refused as well when
  it leaves more than four fifths of the misfit, however coarse the readings are, and when the
  room is not flat and most of it lies off the wall the bend was fitted to.
- Relief: under the rule every reading becomes one number `k`, how far it stands off a
  reference plane, with an error taken from the reading's own across/down error projected onto
  the line's normal (allowing for the residual slide between photos; older scans without error
  grids fall back to the band's error). `k` is linear on every flat face, so a box face,
  a door or a frame parallel to the wall each come out as one even tone. Near the point where the projector's lines
  meet in the picture, relief is weak, and its error says so.
- Misreads: a reading more than 3 errors off its line cannot be right (a bounce, a stripe
  read wrong). It is flagged in `ReliefMap::misread`, left out of the relief picture, and is
  there for the stripe stage to read again.

The rule and the bend are kept in `scan.toml` beside the lens; the relief is worked out again when a scan opens. In
the results, **Grey by depth** lays the relief over the photo: the main wall is one even grey (the plane of all relief
is taken out), what stands off it, a box face, a door or a frame, shows in a tone of its own, and pixels with no
reading, or a misread, stay clear.

On a synthetic room with two planes, 8 px bands and 5 % misreads, the rule lies within 0.3 projector px of the truth
and 95 % of the misreads are flagged; on a room with a side wall and a box and a bend of k1 = 0.03 the fit finds 0.030
within 0.003. Three scans of one real room gave the same bend each time, with no flat wall needed.

</details>

## Checking each stripe pair as it runs

lumap checks each pair of stripes as it is photographed, and takes it again when a late picture, a moved camera, a change of the light or
something in the beam spoiled it. The line at the foot of the scan sheet says why, and what to do.

<details>
<summary>How it works</summary>

After each stripe pair is photographed, lumap checks on a small thumbnail that the pattern plus
its inverse still equals the white plus black baseline after adjusting for exposure
(`e(x) = (P/g + Q/h) / S - 1`). When at least 2 % of the lit view is off by 15 % or more, lumap
names the cause and acts right away instead of waiting for the decode:

- **A late camera frame** (collapsed contrast or residual shaped like the previous pattern):
  repeats the pair and waits longer for later patterns.
- **The camera moved** (errors of both signs along strong edges): measures the shift in camera
  pixels. Under 1 px carries on; from 1 to 4 px corrects the later photos and repeats the pair;
  over 4 px starts the stripes over from white and black.
- **The room's light changed** (smooth residual growing over several pairs or a large instant
  shift): photographs black and white again in place and keeps the baseline snapshot nearest in
  time.
- **Something moved in the light** (a compact blob): repeats the pair.

Each pair is repeated at most twice, and a projector scan repeats at most eight pairs in all.
Any pair still off after its repeats is recorded as suspect for the next stage. If over a third
of checked pairs fail (after at least six pairs), lumap turns the check off for that scan, logs
it, and finishes as usual. At the end of the projector's stripes, closing black and white photos
are compared with the opening pair in the same way.

While photos are being taken again, the line at the foot of the scan sheet says why and what to do, for example
*Taking photos again: something moved in the light. Stay out of the light until the scan is done.* The rung of a pair
taken twice names what spoiled its first try.

**Scan details** on the finished scan card shows the shared thresholds used by both the editor and the assistant:
decoded share (camera pixels and projector coverage; 70 % or more of the projector is **Good**, under 15 % is **Scan again**),
mean contrast (12 levels or more is usable), lens residual (`rms_after` in px; under 1 px is sharp), precision in projector px,
suspect stripe pairs, and any closing check mismatch.

While decoding, lumap checks every stripe pair for smooth per-pair camera slide tied to the white photo frame (`steady` in `scan.toml`).
Round 1 compares the stripe-free sum `P_k/g + Q_k/h` against `white + black` per 64 px node (Evidence B) and splits a pair into
separate pattern and inverse fields only when bar-interior Evidence B shifts differ by more than 0.2 camera px. Round 2 combines
Evidence B with stripe zero-crossings at least 8 camera px from depth jumps (Evidence A, using a leave-one-pair-out local plane
from neighbouring bar interiors), solved jointly with Tukey robust weights and bending regularization, and re-decodes only when a
pair's field changed by more than 0.02 camera px. Accepted fields also align colour stripe frames before building the clean photo,
and `scan.toml` records `pair_shifts_px`, `pairs_split`, `rounds`, and `evidence_a_edges`. A field is applied only when held-out
observations improve by at least 10 %; otherwise the photos are left untouched and the scan card notes *The camera's picture was
steady: nothing to correct* or *The picture slid, but lumap could not measure it safely* (a quiet detail, not a warning).

</details>

## Wall directions for squaring

**Square to the object** and **Make level** go by the room's own upright and level edges, not by the camera's view. **Square as I see it**
goes by the camera's view.

<details>
<summary>How it works</summary>

When you choose *Fit to scan > Square to the object* or **Make level** on a four-corner surface (or **Fit all to scan**
with several chosen), lumap reads the room's upright edges from the full-size photo (straightened for lens bend) to
find one vertical *up* direction for the room, then finds each face's horizontal *level* direction from at least three
non-upright edges on that face (or edges totaling at least a quarter of its width) within three degrees of square to
*up*.

Squaring then happens on the wall's own plane rather than in the camera's perspective; **Square as I see it** stays
available in the same menu when you want a surface rectangular from the camera's viewpoint instead. With a guessed
lens 5 % off, shapes on a wall turned up to 50 degrees stay within 3 % (aspect and diagonals), and on a wall
turned more than 50 degrees (up to 60 degrees) they stay within 4.2 %. If a face has too
few straight edges, lumap falls back cleanly to camera-view squaring.

</details>

## How lumap learns your phone's lens

lumap starts from a guess for your phone's lens (0.70 of the picture's width on 16:9, scaled by
the diagonal for other shapes, with 15 % error), then refines it from pairs of level directions
60 to 120 degrees apart (ignoring any single pair more than 2 errors from the guess) and from a
second scan taken after turning the phone slightly while the projector stood still. To give lumap
a second angle, nudge the phone and scan again.

Until the lens is measured, sizes and shapes say **about**. Once a second scan measures it, the finish sheet says:
*"lumap now knows this camera's lens. Sizes are right to about 3 %."* If the projector moved between the two scans,
lumap refuses the lens update quietly without changing the scan, and notes it under **Room measurement details**:
*"The projector moved between the two scans, so the lens was not measured."* Experts see the reading in the same
section, for example *"Lens: 911 px, +/- 1.3 %, from a turned phone"*. Estimates are keyed by camera and picture
size, so a zoom or crop change is treated as a separate camera.

## The flat faces of the room

From one scan lumap can work out every flat face the light reached: walls, a door leaf, the side
of a box, a cabinet front. It uses the readings, not the colours of the photo, so a white box on
a white wall still has its own faces, and a poster does not become one. When flat planes cover at
least 60 % of the readings, the finished scan card shows their count and uses them to place
surfaces (falling back to the colour finder below 60 % with a plain note to scan again with less
daylight).

- **How it works.** On a flat face the relief (see "Relief and the lens bend") changes evenly. The
  photo is cut into squares of 5 to 16 pixels, and squares join, the flattest first, for as long
  as one plane fits their readings within what those readings can tell. Coarse readings count for
  as much as they are fine. Where two planes put the light in the same place they become one.
  After that each border is settled pixel by pixel.
- **What each plane says.** The share of the readings inside its own outline that lie on it (not
  of the whole room), how far off they are in projector pixels, how far off its corners may be,
  and how sure it is from 0 to 1. Two doors in one wall are two faces of one plane.
- **Where two faces meet** the line comes from the two planes, which is finer than any reading
  beside the edge, and both outlines share it.
- **Round things** such as a column are kept apart as bent. Two parts that one smooth sheet
  follows better than two planes with a crease are not faces.
- **A place that was not read**, such as a dark door panel, borrows a plane: it takes the plane
  read round it on the most sides. If it has a few readings of its own that disagree with that
  plane, they shift and tilt it. If nothing near was read, it takes the main plane of the room. The
  answer says which of these it was, and is less sure each time.

What it cannot see: a face less than about one projector pixel off its neighbour is one with it,
and a face narrower than about two squares is lost. The same scan always gives the same planes.

For people who work on lumap, `cargo run --release -p lumap-session --example planes` lists the
planes of a saved scan, can draw them on its photo, and with `--bench 12` scores them on drawn
rooms whose planes are known.

## Room up and per-face level rays

How lumap finds which way is up, and which way is level on each wall.

<details>
<summary>How it works</summary>

Straight edges longer than 40 pixels in the full-size white scan photo are straightened using the fitted
`LensDistortion`, assigned endpoint uncertainty `0.3 / sqrt(points)`, and solved as 3D unit rays rather than 2D pixel
vanishing points so walls facing nearly straight on never blow up at infinity.

Near-upright lines across the room share one *up* ray; non-upright lines on each face (at least 3 lines or 25 % of the
face's width, within 3 degrees of square to *up*) give that face's *level* ray and plane normal `n = K^-1 v_level x
K^-1 v_up`, used by **Square to the object** and **Make level** (`square_on_wall` / `level_on_wall`).

The same rays shape a surface made from an outline that has no four corners. The readings inside the outline say which
plane it is on: the main wall when 80 % of them fit it, else a plane that 60 % of them fit. Something too dark to read
is taken to lie on the main wall when all round it is.

Edges of the photo that lie on that plane give its *level*, and *up* is the room's, or the thing's own when its
upright edges lean more than 4 degrees from it, as a door leant on a wall does. The surface is the level rectangle
round the outline on that plane. An outline within 4 % of a circle gets a square. Without a plane it is the upright
box in the projector's picture; with a plane but no edges it faces the camera.

Both are marked as a guess in the show.

</details>

## Things that touch

A shelf and the wall under it, or a door and its frame, are kept as two things although their outlines overlap a little.

<details>
<summary>How it works</summary>

A shelf and the wall under it, or a door and its frame, are found with outlines that lie a few pixels over each other.
Both are kept in the room model (`room.toml`): the smaller one has a side moved in until they no longer overlap. Only
when more than a quarter of the smaller one lies on the other are they taken for one thing found twice, and the larger
is kept.

Something is called a lamp only when the photo shows a round edge along at least 60 % of its rim. The share of
readings that fit the main wall is counted over the wall's own area, not over the whole room.

</details>

## Evening out the camera's exposure

A camera that changes its own exposure during a scan does not spoil it: lumap works out how much, and evens it out.

<details>
<summary>How it works</summary>

A camera that sets its own exposure turns it down when the projector goes white and up when it
goes black, by a factor of two and more within one scan. Before anything is compared, every photo
is divided by its own gain (black is 1). `exposure::solve` finds the gains from one rule: a pattern
and its inverse together give every place the same light as white and black together do.

- It compares tiles, 90 along the picture's shorter side, and not pixels. A tile with a burnt
  pixel in a photo is left out of that photo only.
- Every place counts, lit or not. No unlit corner has to be found first, so a projection that
  fills the picture works too, and light that bounces does no harm.
- Stripes finer than a tile make a pattern and its inverse look alike. For those the two photos
  are taken as equally bright, once 64 parts of the picture agree on it.
- In a dark room the black photo holds almost nothing to compare. The other photos' gains among
  themselves still hold, and `Exposure::spread` says how far off black may be against them. A
  spread over 0.10 means: do not lean on white minus black.

Before the stripes are taken there are only the white and the black photo.
`exposure::anchor_white_gain` then reads the gain from the picture's border, where the projector
does not reach, and gives no answer when the border is lit as well or too dark. Bounced light
makes it a few percent high, up to a third with a strong projector in a dim room.

What this cannot mend is a phone that treats parts of one picture differently, as some do to lift
shadows: one number for a photo is then only right on average.

</details>

## Reading sub-pixel positions from grey values

How lumap places a reading more finely than the stripes are wide.

<details>
<summary>How it works</summary>

After the direct-light rough decode places each camera pixel inside a stripe band, lumap refines that position from
the exposure-normalized pair differences `P_b/g_b - Q_b/h_b`. For each 32 px camera tile and axis,
`focus::TileContrast` estimates the local Gaussian blur (from levels under 0.2 px apart up to 4.5 px of blur, wider beyond) from how fast contrast drops between
coarse and fine stripes, while local slope sets the width of a one-camera-pixel box.

Quarter-pixel template correlation (`graycode_softread.rs`) scores switching, unclipped pairs weighted by `1 /
noise^2` within `max(0.75 * band, 12)` projector px of the rough reading, then fits a parabola through the best three
steps. A refined reading is kept only when its positive correlation exceeds `0.9`, no competing peak more than 4 px
away comes close, and it agrees with the rough bits; otherwise the rough reading stays marked coarse.

Close-up scans reuse the same reader, and `Correspondence::sample` / `ProjectorMap::sample` interpolate bilinearly
between pixel centres while falling back to the containing pixel across depth jumps, holes, and borders.

</details>

## How far off each reading may be

Every reading is kept with how far off it may be.

<details>
<summary>How it works</summary>

Every reading the decoder makes carries two errors, across and down in projector pixels, and a chance of being plain
wrong (off by over four of its errors and over 2 px).

They are saved as `cam2proj-error.png` beside `cam2proj.png`, four bytes a camera pixel: red and green are the two
errors as `12 * log2(sigma / 0.002)` (0.002 px to about 4700 px), blue is the chance wrong as `-32 * log10(p)` (bright
blue is sure), and alpha says why (1 read from the greys, 2 the middle of an unread band, 3 on a stripe edge, 4 known
only from its band; 16 a weak stripe bit, 32 the fit leaves room elsewhere, 64 no neighbour agrees, 128 the two axes
are of different kinds and the kind is the one with the larger error). Turn on **Show where the scan is unsure**
to tint those readings directly over the photo.

`lumap_vision::reading_error` reads it.

- Read from the greys: the error of the fit, from the pixel's swing, the slope of each stripe's
  expected value and each pair's noise (the scan's noise, more where `P/g + Q/h` misses
  `white + black` by more than that sum's noise allows), widened only when the fit's remainder
  is over twice that of the other fits in its 32 px tile (what the whole tile misfits is the
  model's, and the floor measures what it does), plus a floor per tile measured from how far
  readings stray from a plane through their neighbours, set so that 68 % of them lie within one
  error of it (the plane's own error taken out). About 68 % of such readings lie within
  one error and 95 % within two.
- The middle of a band `W` wide, by a camera pixel `S` projector pixels across:
  `sqrt((W^2 + S^2) / 12)`. On a stripe edge, with every finer stripe down to `2^u` read off
  around it: `h / sqrt(3)` with `h = max(2^u, S / 2)`. Each axis on its own. These are spread
  evenly, not like a bell: nearly all lie within 1.73 errors.
- The chance wrong: flipping Gray bit `b` mirrors a reading about that bit's edge, and only that
  bit tells the two places apart, so each bit whose flip would move the reading too far adds
  `1 / (1 + exp(2 |o| mu / var))` (`o` what the pair read, `mu` what it should read there);
  a reading the greys placed adds the fit's own chance that the true place lies over 2 px from
  its peak (which also stands for the bits whose mirror falls inside its search window); a
  reading no neighbour agrees with gets one half.

A reading the median filter replaced, an earlier scan laid over, or a close-up put in keeps no
measured error: like every reading of a scan saved before the file existed, its error comes
from its band, exactly as before. Nothing is weighed by these errors yet.

</details>

## Whole-scan warnings on the result card

After a scan finishes, the result card also checks for whole-scan problems that affect every
surface rather than one spot:

- **Exposure swing** (`[!] The camera changed brightness mid-scan...`): relative gains jumped
  more than `2.2x` overall or `1.8x` between adjacent stripe pairs (common with phone or virtual
  cameras using auto-exposure). Lock exposure on the camera or use a USB webcam, then scan again.
- **Bright room floor** (`[!] The room was bright with the projector black...`): the black frame
  averaged above `20/255`. Dim room lights, close curtains, or shield bounced light before
  scanning again.
- **Collapsed decode** (`[!] Only ... % of camera pixels decoded...`): fewer than `8 %` of camera
  pixels decoded (or fewer than `25 %` without a lens fit). The scan verdict switches to
  **Scan again** so patchy results are not trusted.
- **Frozen camera stream** (`[X] The camera's picture froze during the scan. Scan again, and keep
  the phone awake and on Wi-Fi.`): recorded as a `frozen` trouble in `scan.toml` (not counted as a
  blurry spot) and shown with **Scan again**.
- **Glare and clipping on the sensor** (`A shiny place was too bright to read`): glare and clipped
  checks multiply the exposure-normalised white and black photos back by the scan's saved gains so
  a clipped spot is caught even after evening out exposure, and a merely bright spot (such as 200
  of 255) is not falsely called glare.
- **Fallback camera response**: when too few clear edges exist to fit the camera's tone curve,
  lumap falls back to gamma `2.2` and shows the fallback notice on the finished scan sheet.

## Coded inset-light alignment check

The alignment check in `lumap-vision::align::{code, inset, measure}` replaces single-line edge
detection with paired inset-light frames so neighbouring surfaces never bleed together and
depth-edge or paint-colour jumps cancel out:

1. **Graph colouring**: flattened surfaces (ordered by `z`) closer than `16` projector pixels
   form a proximity graph coloured smallest-last. Planar rooms need at most six colours, each
   mapped to a distinct 2-of-4 pair code (four pairs, eight photos). Extra colours beyond six
   receive pair `0` plus one dedicated pair so dual-inset separation holds bidirectionally.
   Rooms with one to three colours use one pair per colour and fall back to the scan's local
   scale for zero-inset extrapolation.
2. **Paired inverse frames**: each pair projects frame `A` (lit inset polygons at an
   exposure-safe level capped below white, dim base elsewhere) and frame `B` (exact inverse).
   If a lit face clips at or above `BLOWN`, that pair repeats once at half contrast above base.
3. **Linear-light zero crossing**: for every sample along a side, both frames are linearized
   (using the camera response curve or gamma `2.2` fallback), the scan's black frame is
   subtracted, and the zero crossing of `(A - B) / (A + B)` gives each inset edge on the
   object's own face.
4. **Extrapolation and guards**: dual insets (`6` and `14` px, or `3` and `6` px for surfaces
   `16` to `40` px wide) extrapolate via `(far * l_near - near * l_far) / (far - near)`.
   Readings are rejected when the observed gap disagrees with the scan scale outside
   `0.5..=1.5` or when the surface's interior on/off pattern disagrees with its assigned code
   (*the light fell on something else*). Surfaces narrower than `16` px report *too narrow to
   check*.
