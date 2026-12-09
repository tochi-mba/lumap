# Looking right from anywhere in the room

Most projection-mapping showpieces are made for one seat: a box that pops out of the wall, a
hole through it, a line that runs from the near door to the far ones. People in a home walk
about, so those pieces look right for a moment and wrong the rest of the time. This reference
is about content that still works when the viewer moves: what breaks and by how much, which
illusions don't depend on where you stand, and how to measure that with lumap's scans.

The room this was written for has a flat wall, a near door, an open doorway into a hallway with
two far doors, a wardrobe, and a table with objects on it. The rules apply to any room.

**The one-line rule.** If the light only changes how a real surface looks (its colour,
shading, shadows, edges, a 2D pattern on it, or how that pattern changes over time), it looks
right from everywhere. If it pretends the geometry is different (something sticking out, a
hole, a line continuing across surfaces at different depths, a mirror-like highlight), it works
from one place. IllumiRoom (Jones et al. 2013) says this outright: surface-colour illusions are
"independent of viewing position, and thus can be viewed by multiple users",
while illusions that change the apparent geometry need a fixed viewpoint, and the more cluttered
the furniture, the more sensitive they are to where the viewer stands.

---

## 1. The maths of viewpoint

### 1.1 Anamorphosis is a one-eye construction

Put the surface in the plane z = 0, with the eye E₀ at distance D from it. To show a virtual
point P, the projector lights the spot Q where the ray from E₀ through P meets the surface:

    Q = E₀ + (P − E₀) · D / (D − z_P)        (z_P = height of P in front of the surface)

Q depends on E₀ unless z_P = 0. That is the whole story. **Content that lies on the surface it
is drawn on (z = 0) looks the same to every viewer. Anything with z ≠ 0 is correct for one eye
only.** Anamorphic street art, forced perspective, "3D" pop-outs and holes in walls all have
z ≠ 0.

A lumap corollary: `room_view` content is laid out in the scan camera's picture. On one flat
surface that is harmless (a plane-to-plane map is a homography, so the content stays attached to
the surface). Across a depth step (the near door against the hallway behind it, the wardrobe
against the wall), camera-space content is anamorphic for the camera's position. **The scan
camera is the sweet spot**, so a photo from that camera will always flatter a single-view
design. Judge any-angle work from more than one place (section 5).

### 1.2 Why flat pictures still look right off-axis

A picture seen from the wrong place has the wrong retinal image, yet people rarely notice.
There are three accounts, and the evidence favours the third:

- **Pirenne** (*Optics, Painting and Photography*, 1970) argued that viewers who can see the
  picture surface compensate for their oblique position. **Kubovy** (1986) called the effect
  the *robustness of perspective*.
- **Cutting** (1987, on films watched "from the front row, side aisle") argued that the
  distortions are usually below what people notice, as long as the viewer is not too close
  and not too far off-axis.
- **Vishwanath, Girshick and Banks** (2005, *Nature Neuroscience*) measured it. When viewers
  could see the picture surface's slant with both eyes, the shapes they perceived barely
  changed over a wide range of viewing angles. The correction comes from estimating the
  orientation of the local surface, not from the picture's content. With one eye through an
  aperture the correction mostly disappears and people see the retinal shape. In their work
  and in follow-ups, the correction is reliable up to obliquities of roughly 45° and for
  pictures that cover a modest visual angle. For large pictures seen close, it fails.

For lumap: text, clocks, banners and pictures **on** a surface stay readable and undistorted
from nearly anywhere the surface faces you within about 45°. Beyond about 60° they only get
foreshortened (by cos θ), so they degrade but don't break. A phone camera has one eye and
doesn't compensate, so it exaggerates off-axis distortion compared with a person.

### 1.3 The La Gournerie shear and the Mona Lisa effect

Take a picture made for eye E₀ (distance D₀) and view it from E₁ instead. A depicted point at
depth w behind the surface (negative w means in front) is seen, with the same proportions
reconstructed, at

    P₁ = P₀ + (E₀ − E₁) · w / D₀

This is La Gournerie's (1859) construction, as Cutting summarised it. Moving sideways **shears**
the depicted space. Points behind the surface slide away from the viewer and points in front
slide with them, so the depicted scene seems to turn to face you. Moving closer **compresses**
depth (by D₁/D₀) and moving back stretches it. Consequences:

- Anything depicted pointing straight out of the picture (eyes, a pointing finger, a road
  receding) seems to point at every viewer: the "eyes that follow you" effect, which Goldstein
  called differential rotation. This comes free with flat pictures, and section 6 uses it.
- A depicted room "through" the wall (a trompe-l'œil window) slides against the real frame as
  you walk. A small sway is accepted; a large one reads as a picture.

### 1.4 How far a viewer can move before a depth illusion breaks

These are tolerances I derived from the geometry above. θ_tol is the misregistration a viewer
puts up with. The working values below are design choices, not measured thresholds: **0.25° for
lines that must meet**, 1° for solid shapes resting on something, 2 to 3° for soft glows.

**Pop-out on one surface** (a virtual object standing z in front of a surface at distance D).
Its contact points stay put while its top shifts. The viewer can move sideways by

    Δ_max ≈ θ_tol · D (D − z) / z        or, as an angle about the surface point,
    φ_max ≈ θ_tol · (D − z) / z

| D | z | Δ_max at 1° | φ_max |
| --- | --- | --- | --- |
| 3 m | 0.2 m | 0.73 m | 14° |
| 3 m | 0.5 m | 0.26 m | 5° |
| 3 m | 1.0 m | 0.10 m | 2° |
| 2 m | 0.2 m | 0.31 m | 9° |

A "standing" anamorphic object also leans by about the viewer's angular offset, atan(Δ/(D − z)).
From 20° off-axis it leans about 20° and reads as a smeared flat drawing. Anamorphic art
therefore has a sweet cone of roughly ±5 to 10°, and is gone past 15 to 20°.

**A line or shape spanning two depths** (near door at D₁, far hallway doors at D₂). The two
halves drift apart by Δ (1/D₁ − 1/D₂) radians:

    Δ_max = θ_tol / (1/D₁ − 1/D₂)

With D₁ = 2.5 m and D₂ = 5.5 m, the tolerance is **2 cm** at 0.25° and 8 cm at 1°. A head bob
breaks it. Never let ambient content join across the doorway's depth step.

**Stereo always reports a flat surface.** The binocular depth threshold is about η·D²/I, with
I ≈ 63 mm. For a casual η ≈ 1 arcmin that is 1.8 cm at 2 m, 4 cm at 3 m and 11 cm at 5 m. Any
depicted depth beyond that conflicts with the two eyes. Pictorial cues often win anyway
(trompe-l'œil works), but more weakly than in a one-eye photo, which is another reason a phone
recording makes depth tricks look better than they do in the room.

**Head tracking** (RoomAlive style) moves E₀ with one viewer. Latency τ at head speed v adds
Δ = v·τ: at 0.5 m/s and 150 ms that is 7.5 cm. For a 0.5 m pop-out at 3 m this is fine (about
0.3°), but at the doorway's depth step it is about 1°. A lagging Wi-Fi camera makes tracked
illusions swim.

---

## 2. Illusions that work from anywhere: they live in the 2D pattern or in time

These are view-independent because the visual system computes them from local luminance and
colour structure on the retina, which a change of viewpoint only foreshortens. Two things
change as the viewer moves, and both are measurable:

- **Spatial frequency.** One cycle of period p metres seen from distance D at obliquity θ
  covers about 57.3·p·cos θ / D degrees, so f = D / (57.3 · p · cos θ) cycles per degree
  (along the foreshortened direction). At D = 3 m, 1 c/deg is p ≈ 5 cm. **For the room's 1.5
  to 5 m viewing distances, p ≈ 5 cm keeps f within about 0.5 to 1.7 c/deg.**
- **Contrast.** The projector adds light to whatever the room already has. Every luminance
  illusion below gets weaker as ambient light rises; run them at night or in the dark parts of
  the day (see SKILL.md "In daylight").

**Safety first.** High-contrast stripes over large fields (around 2 to 4 c/deg, 50 % duty) are
the most uncomfortable patterns and can trigger pattern-sensitive seizures. Flicker must stay
at or below 3 flashes a second over large areas, the WCAG limit (W3C). Keep op-art fields
partial: frame them, lower their contrast, or let them breathe in and out. Never strobe them.

### 2.1 Peripheral drift and the Rotating Snakes

**How it works.** Fraser and Wilcox (1979) found that a static sawtooth luminance pattern
seems to drift in peripheral vision. Kitaoka and Ashida (2003) made it much stronger:

- Use **steps of luminance, not smooth gradients.** The strong order is **black → dark grey →
  white → light grey → (black…)**, repeated. Motion appears in the direction black→dark grey and
  white→light grey.
- **Fragmented or curved edges** are better than long straight ones.

Backus and Oruç (2005) explain it by the visual system's contrast response changing over time:
high-contrast edges are signalled sooner, so after each eye movement the pattern seems to step.
Atala-Gérard and Bach (2017) mapped illusion strength across the two grey levels. They confirmed
the standard choice and found a small region of grey pairs that reverses the rotation, so
choose the greys deliberately. Hisakata and Murakami (2008) found the effect grows with
eccentricity (strongest around 12° in their test) and with brightness.

**Why it survives moving around.** The effect is produced by the pattern on the retina plus
the viewer's own eye movements, and walking only adds more of them. Foreshortening shrinks the
elements in one direction but keeps the luminance order. Since the illusion is peripheral,
people see it while looking at something else in the room, which suits ambient use.

**Parameters.**

- Four steps per cycle; one cycle (one "fish") about 0.5 to 2° at the typical viewing distance,
  so roughly 3 to 10 cm on the wall at 3 m (0.5 to 2 c/deg).
- Grey levels, in linear light: dark grey about 25 to 35 % of white and light grey about 65 to
  75 %, as a starting point. With projector gamma near 2.2 that is sRGB codes around 140 and
  215. Photograph it and check that the four levels are still in order and distinct in the
  camera.
- Black must be the darkest the surface gets. At least 0.6 Michelson contrast between black
  and white in the room.
- Rings or rows **alternate direction**, so neighbouring rings counter-rotate.
- Static. Nothing needs to move, and slowly fading the contrast in and out (over 20 to 60 s)
  renews it.

**In lumap.** A still image per surface. Draw it with Pillow at the surface's projector size
(see content.md, "Detail on everything the projector touches"): concentric rings of
four-step elements, or rows of elongated four-step blobs with alternate rows reversed. Use it
as an `image` source on the wall surface, and add a slow `/surface/<id>/opacity` cue for the
breathing. Bach's page "Rotating Snakes with luminance control" lets you try grey levels before
you draw.

### 2.2 Op art and moiré

**Bridget Riley** (*Fall*, 1963, and other works) used high-contrast curved line fields. Zanker
and colleagues tied their shimmer and illusory motion to small involuntary eye movements. The
effect is in the pattern, so it is view-independent, but it is also the most uncomfortable kind
of image (see Safety).

**Moiré.** Two gratings with wave vectors k₁ and k₂ beat at k₁ − k₂. For two equal gratings of
frequency f crossed at angle α, the moiré period is 1 / (2 f sin(α/2)). Slide one grating at
speed v and the moiré moves at about v · f₁ / |f₁ − f₂|, a large magnification, so a tiny
slide makes big slow waves.

- Two projected layers on **one** surface, or a projected grating over a real regular texture
  on that surface (wardrobe panelling, a slatted front): **view-independent**.
- Gratings on surfaces at **different depths** (a grating on the near door and one on the far
  hallway doors): the moiré shifts with the viewer (parallax moiré, as in Soto's kinetic works).
  Every viewer sees it move, differently. That is acceptable as an ambient piece, because
  nothing has to match.

**In lumap.** ffmpeg's `geq` filter makes gratings without numpy, for example
`ffmpeg -f lavfi -i nullsrc=s=1024x1024:r=30 -t 20 -vf "geq=lum='128+127*sin(2*PI*(X*cos(0.1)+Y*sin(0.1))/24+T)':cb=128:cr=128" grating.mp4`.
Put two such layers on one surface with `multiply`.

### 2.3 Café Wall, Zöllner, Fraser spiral

- **Café Wall** (Gregory and Heard, 1979): rows of black and white tiles offset row to row and
  separated by thin "mortar" lines make the rows look wedge-shaped. The mortar must be **thin**
  and its luminance **between** black and white; with very bright or very dark mortar the
  effect is lost. It is strongest with an offset of about a quarter to a half tile. Animating
  the offset makes the rows seem to tilt back and forth (Bach's animated Café Wall), giving a
  "breathing wall" from a perfectly rectangular pattern. Tiles about 2 to 4° high at viewing
  distance (10 to 20 cm at 3 m), mortar about a tenth of the tile height, mortar grey around
  50 %.
- **Zöllner**: long parallel lines crossed by short oblique hatches look tilted against each
  other. Hatches at a shallow angle (roughly 10 to 30° to the long lines) give the most tilt.
- **Fraser spiral** (1908): concentric circles drawn as a "twisted cord" of alternating
  black and white strands, on a checkered ground, look like a spiral.

All three come from local orientation signals, so they hold up under foreshortening up to
large obliquities. The Zöllner and Café Wall tilts are strongest when the lines are near
horizontal or vertical on the retina, so give them a surface people face, such as the main
wall or the near door.

**In lumap.** Pillow images, or ffmpeg `geq` for the animated Café Wall (the row offset is a
function of `T`). Put them on one flat surface and keep them off the doorway's depth step.

### 2.4 Motion aftereffect (the waterfall illusion)

Watch steady motion for 30 to 60 s, then stop it: stationary things seem to move the opposite
way for several seconds (Anstis, Verstraten and Mather 1998). Slow expansion on the wall makes
the whole room, wardrobe and doors included, seem to shrink away afterwards.

**Why it survives.** The effect is in the viewer's motion detectors, not the image. Anyone who
watched the motion gets the aftereffect wherever they stand. It works best when they fixate.

**Parameters.** Adapt for 30 to 60 s. Speed about 1 to 5°/s, a drifting grating or radial or
spiral flow at 0.5 to 2 c/deg, medium contrast. Then cut cleanly to a **static, textured**
scene (the aftereffect needs texture to act on, so a real room is ideal). It lasts roughly a
quarter to a third of the adaptation time.

**In lumap.** A video (ffmpeg `geq` radial or spiral flow), then a cue cut to the static
lighting. A story moment, not ambient: it needs people to look.

### 2.5 Reverse phi

If a pattern steps along **and** reverses its contrast at each step, the apparent motion runs
**backwards** (Anstis 1970). A chase of light around the doorway frame whose dashes flip between
lighter and darker than the frame at each step seems to run the other way. Step size should be
small (a fraction of a dash period; in Anstis's displays the reversal is strongest for small
displacements), at 5 to 15 steps a second.

It is view-independent: the effect is in the space-time luminance pattern on a surface's edge.
**In lumap**: a sequence or video on an outline surface, alongside the `edge_chase` generator.

### 2.6 The footsteps illusion

A light and a dark bar moving at constant speed over black and white stripes seem to alternate
between stepping and stopping, out of phase with each other (Anstis 2001). Contrast against the
stripe beneath controls the apparent speed, and at equiluminance the bar seems to stop. Stripes
about 1 to 2 bar-widths wide, bars about 0.5 to 1° tall, speed about 1 to 3°/s.

It works from anywhere because it is in the luminance pattern. It suits a ticker or a
notification banner sliding across a striped band, or the second hand of a clock sweeping over a
striped dial.

### 2.7 Hermann grid and scintillating grid

- **Hermann grid**: a lattice of light bars on black. Grey ghost dots appear at the
  intersections you are not looking at.
- **Scintillating grid** (Schrauf, Lingelbach and Wist 1997): grey bars with **white discs** at
  the intersections. Dark dots flash inside the discs as the eyes move.

Both need straight bars. Curving the bars largely kills both (noted on Wikipedia's "Grid
illusion" page and in Bach's curved-grid demo). They work over a range of bar widths and are
stronger in peripheral vision. Bars about 0.2 to 0.5° wide and squares 3 to 5 times the bar
width are a good start.

They are view-independent and need eye movement, which a walking viewer supplies. Use them on
the wardrobe front or a door panel, framed by the surface's own edges. Keep the field partial
(Safety).

### 2.8 Colour spreading: neon and watercolour

- **Neon colour spreading** (van Tuijl 1975): replace a section of a black line lattice with
  colour and the colour spreads into a glowing translucent disc bounded by an illusory contour.
- **Watercolour illusion** (Pinna, Brelstaff and Spillmann 2001): a dark contour (for example
  purple) with a lighter flanking contour on its inside (for example orange) tints the whole
  enclosed area faintly orange and makes it read as a figure (Pinna, Werner and Spillmann
  2003). Thin lines, a few arcminutes each, which is about 3 to 8 mm at 3 m (and never under
  content.md's 3 projector px minimum).

Both are view-independent: the spreading is computed from the 2D contour. They tint a whole
door or panel with only a thin double outline of light, keeping the face itself dark, which
suits the room's "black is no light" rule and hours-long ambient. **In lumap**: an image or
film of the double outline fitted to the surface's quad; it pairs with the `outline` generator.

### 2.9 Lightness: Adelson's checker shadow and Cornsweet edges

- **Checker shadow** (Adelson 1995): people judge a surface's lightness against the
  illumination they infer, so a square in a shadow looks lighter than an identical one in
  light. For projection, this means a **shadow you project is read as a lighting change, not as
  paint**, if it is soft-edged, darker, and consistent with a light source. Viewers then
  "discount" it and see the surface beneath as unchanged in material.
- **Cornsweet (Craik–O'Brien–Cornsweet) edge**: two equal fields separated by an edge with a
  narrow opposite-signed luminance ramp look different in lightness all over. You can make a
  whole door look lighter, or a clock face glow, by lighting only a band along the outline.
  Ramp width about 0.5 to 1° (3 to 5 cm at 3 m).

Both are view-independent and cheap in light. **In lumap**: a gradient image per surface for
the Cornsweet band, and soft dark polygons (multiply, or simply not lit) for projected shadows.

---

## 3. Multi-view and robust 3D illusions

### 3.1 Sugihara's two-view objects

Kokichi Sugihara's **ambiguous cylinders** are real objects whose top edge is a space curve. A
person reads it as a flat cut across the cylinder, so it looks like a circle from one side and
a square (or a moon and a star) from the opposite side, usually seen at once in a mirror. The
two views are about 180° apart and the elevation is fixed: the design is exactly two-view, so
from anywhere else it's just an odd object. His **impossible motion** pieces (magnet-like
slopes, Best Illusion of the Year 2010) reverse which way a slope is perceived to run, so balls
seem to roll uphill, but only from the designed direction.

For lumap, design for **N named views by giving each view its own surface**, rather than one
image for all. And remember the trick is in the viewer's assumption (a planar cut, a right
angle), which a projector can exploit on the table objects for one seat, but not for everyone.

### 3.2 Multi-view pictures

- **Visual Anagrams** (Geng, Park and Owens, CVPR 2024) make one image that reads as different
  pictures under a rotation, flip or jigsaw permutation. At each diffusion step the method
  averages the model's noise estimate over the views. The authors show it works exactly for
  views that are orthogonal transforms of the pixels (permutations among them). **That works on
  the picture, not the viewpoint.** A viewer walking around a flat picture sees foreshortening,
  which is not a permutation, so a visual anagram on the wall is view-independent for the same
  reason as any flat picture. Its "second view" needs the picture to be rotated: a door swinging
  open, or a rotating projected layer.
- **Escherization** (Kaplan and Salesin, SIGGRAPH 2000) optimises a shape to tile the plane.
  Tilings repeat, so they suit large surfaces and hold up under foreshortening.
- **Two-view anamorphosis** on planes and curved surfaces has been explored (a two-view
  planar-anamorphosis senior project at Bard, 2015; De Comite and Grisoni's numerical
  anamorphosis, 2015). The general result: with both views at different depths through one
  image, you get a compromise with ghosts, unless each view owns its own region of the surface.

### 3.3 Spatial augmented reality: what the pioneers separated

- **Shader Lamps** (Raskar, Welch, Low and Bandyopadhyay 2001) paint white objects with
  projected light. They split rendering into the projector's **rendering view** and the
  viewer's **shading view**, and split the BRDF into **view-independent diffuse, ambient and
  shadows** (computed once for a static projector) and **view-dependent specular** effects, which
  need a tracked viewer. Their clay vase only looked like metal or plastic to a head-tracked
  person.
- **iLamps** (Raskar et al. 2003): projectors that sense surface geometry with a camera and
  tilt sensor, and cluster into self-configuring displays: attaching content to the surface.
- **Spatial Augmented Reality** (Bimber and Raskar 2005) is the textbook. It keeps the same
  split: content registered on the surface serves many viewers, while anything not on the
  surface needs a tracked eye.
- **Radiometric compensation** (Grossberg, Peri, Nayar and Belhumeur 2004; Bimber et al.'s
  STAR on projector-camera systems; Grundhöfer and Iwai 2018) makes a coloured, textured surface
  show a target image: per pixel and channel, roughly

      I_proj = clamp( (T − E_ambient) / (albedo · gain), 0, 1 )

  where E_ambient and albedo come from black and white captures (lumap's scan has both). It is
  view-independent for matte surfaces. On glossy surfaces the reflectance depends on the
  viewpoint, so compensation measured from one camera is wrong elsewhere (section 5.3 detects
  that).
- **RoomAlive** (Jones et al., UIST 2014) tracks a user's head with several depth cameras and
  renders view-dependent graphics for that tracked user. Everything else in the room (textures
  and lighting on the furniture) is drawn on the surfaces and serves everyone. **IllumiRoom**
  (Jones et al., CHI 2013) states the same split for many users: only surface-appearance
  illusions are safe for several viewers.
- **Disney Research**: dynamic projection mapping on moving or deforming targets.
  "Augmenting Physical Avatars" (Bermano et al. 2013) adds high-frequency facial detail by light
  onto an animatronic head, and "Makeup Lamps" (Bermano et al. 2017) tracks a performer's face
  and projects make-up onto it. Grundhöfer and Iwai's survey covers latency, dynamic range and
  view dependency. In all of these, the content is attached to the surface, so everyone in the
  audience sees it right.

---

## 4. Light on real geometry: view-independent by construction

### 4.1 Relighting: a fake sun, a lamp, a passing car

For a matte face with normal **n**, a virtual light from direction **L** gives a radiance that
is the same toward every viewer (Lambertian):

    I(face) = k · albedo · max(0, n · L) + ambient          (then compensate, 3.3)

Each fitted quad of the wardrobe, each face of a box on the table, and the wall and doors has
one n. Move L slowly (a sun crossing in 60 to 300 s) and every face brightens and darkens in
the right order. **Add cast shadows**: from L, project each object's silhouette onto the table
and the wall behind it, as a soft dark polygon on those surfaces. The shadow lies on the real
surface, so it is in the right place from every angle.

**Why shading and shadows beat perspective.** Shading and cast shadows are properties of the
light leaving the surface, and a matte surface sends it equally in all directions. Every
viewer sees the same, self-consistent evidence about where the light is, so the depth cue
(shape from shading, contact from shadows) agrees with the real geometry from every seat.
Perspective cues (converging lines, pop-outs) belong to one centre of projection and conflict
with stereo and motion parallax everywhere else. IllumiRoom's study found people noticed even
small mismatches between virtual lighting and the room, so get the faces right before relighting
(SKILL.md step 6).

**In lumap.** Each face is a surface. Write `/surface/<id>/opacity`
cues from a script that computes n·L over time, or render one film per surface. Draw the
shadows as images in each surface's texture space.

### 4.2 Apparent motion of real objects

- **Cartoon Dioramas in Motion** (Raskar, Ziegler and Willwacher 2002): a static toy car seems
  to drive when the background texture slides past it and the light on it changes.
- **Deformation Lamps** (Kawabe, Fukiage, Sawayama and Nishida 2016): project only a
  **luminance motion signal** (the difference between the object's look and a slightly displaced
  version of it). The object's own colour and texture stay put, but it seems to sway, bend or
  breathe. People underestimate how far it moves, so keep displacements small (well under a
  degree) and the motion slow (about 0.5 to 2 Hz).
- **IllumiRoom's Radial Wobble**: the room's own texture is displaced in an expanding
  sinusoidal ripple. Users found it magical in short bursts and off-putting if constant, so
  save it for peaks.

These are view-independent while the displacement lies along the surface. They need the
surface's real texture, which the scan's white photo provides in camera space; pull it into
projector space through the scan map.

### 4.3 Texture and material swaps

Make the wardrobe marble, oak or brick, the near door paper, the table stone. These are
diffuse appearances, so they are view-independent (Shader Lamps; radiometric compensation).
Avoid **sharp specular** looks (polished metal, glass, wet): their highlight belongs to one
viewer. For "metal" use a brushed, matte sheen with a broad, slowly drifting highlight that
nobody can check against their own position.

### 4.4 Edge chases and outlines

Light running along real edges (door frames, the doorway, the far doors, the wardrobe's
corners, the table's rim) is attached to the geometry, so it is view-independent. A chase that
jumps from the near door to the far doors is fine: it is a **sequence in time**, not a line
that must look continuous. Use `edge_chase`, `outline` and `room_edges`. Reverse phi (2.5)
and footsteps (2.6) add illusory speed changes.

---

## 5. Measurable rules for lumap

### 5.1 Is this effect view-dependent? Four questions

1. Does it depict anything **off the real surfaces** (sticking out, a hole, floating, a scene
   "through" the wall that must line up with the real frame)? If so, it is view-dependent
   (1.1, 1.4).
2. Must any single line, word or shape look **continuous across two surfaces at different
   depths**, or across non-coplanar faces? If so, it is view-dependent. Tolerance:
   Δ_max = θ_tol / (1/D₁ − 1/D₂).
3. Does it show a **mirror reflection or a sharp highlight**, or is the surface glossy (5.3)?
   If so, it is view-dependent.
4. Does it need an exact 2D shape (text, a round clock) on a surface seen at more than about
   60° by some viewers? That degrades (by cos θ) but does not break. Move it to a surface that
   faces the room.

If all four answers are no, the effect is view-independent: surface colour, shading, shadows,
edges, 2D patterns and timing.

### 5.2 Scoring robustness over several camera scans

Take N scans of the **same projector** from different camera positions where people actually
stand or sit: the door, the sofa, beside the table. Keep each scan's camera↔projector map M_s
and its black and white photos. Never mix scans from a moved projector. For a candidate
projector frame I:

1. **Predict each view.** P_s = gain_s ⊙ M_s(I) + black_s, where gain_s = white_s − black_s
   per camera pixel. This is the photo camera s would take. Check it against one real photo per
   view.
2. **Geometry score.** For design features (points along lines meant to be straight or
   continuous, circle outlines, word baselines) take their positions in view s. Fit the best
   homography per real surface, then measure the residual **in degrees** (camera px times the
   camera's degrees per px). Content attached to a surface has residual ≈ 0 by construction.
   Cross-depth content shows its misregistration here. Pass if the residual is under 0.25° for
   lines that must meet and under 1° for soft shapes.
3. **Foreshortening.** Take the Jacobian of M_s on each surface. Its singular-value ratio
   r_s = σ_min/σ_max ≈ cos θ_s. Text and clocks need r_s ≥ 0.5 (θ ≤ 60°) and a foreshortened
   character height of at least about 0.3° in every view that should read them.
4. **Spatial frequency.** f_s = (cycles per camera px) × (camera px per degree), rescaled to
   viewer distance (D_viewer / D_camera). Drift illusions and gratings want 0.5 to 2 c/deg in
   every view.
5. **Luminance steps.** In each P_s, read the four step levels of a drift pattern: they must
   stay in the order black < dark grey < light grey < white, with black-vs-white Michelson
   contrast ≥ 0.6. Café Wall mortar must sit between the tile levels.
6. **Aggregate.** For ambient use **S = min over s** (maximin): the piece is only as good as
   its worst seat. For a show with a known audience, use a weighted mean with weights from
   where people sit.

### 5.3 Finding glossy surfaces from the scans

A matte surface returns the same fraction of the projector's light to every camera, up to a
smooth cosine factor. Compute, per surface, each camera's mean (white_s − black_s) divided by
the mean over all cameras. A coefficient of variation above about 0.3, or a bright compact
blob that moves between cameras, means gloss: the projector's hotspot is reflected toward one
side. Lower that surface's gain, keep content dark there, and don't trust radiometric
compensation on it (content.md already says to leave a varnished table unlit).

### 5.4 One projector image for several viewpoints

Only view-dependent content needs this. Attached content is already right for everyone. Give
each view s a target T_s (what that seat should see, in its camera's pixels) and weight w_s.

**Weighted least squares.**

    minimise  Σ_s w_s ‖A_s I − T_s‖² + λ ‖∇I‖²,     A_s I = gain_s ⊙ M_s(I)

The normal equations are (Σ w_s A_sᵀA_s + λL) I = Σ w_s A_sᵀ T_s. Because each A_s is a warp
(each projector pixel lands on one camera pixel), A_sᵀA_s is nearly diagonal, and with small λ
the answer is **per projector pixel**:

    I(p) ≈ Σ_s w_s g_s(p) T_s(M_s(p)) / Σ_s w_s g_s(p)²

That is a weighted average of every view's target pulled back into projector space. Where the
views agree (on attached content) it is exact. Where they disagree you get **ghosts**: double
outlines, one per seat. That is the honest result, and the reason multi-view anamorphosis is
usually a compromise.

**Minimax** (every seat acceptable):

    minimise  max_s E_s(I),    E_s = ‖A_s I − T_s‖²

Solve by reweighting: start with w_s = 1, solve the WLS above, then set
w_s ← w_s · exp(η (E_s − mean E)) and repeat 10 to 30 times. The worst seat's weight grows
until errors are balanced.

**Robust (per-pixel median of the pulled-back targets)** keeps one view crisp where most views
agree and drops the outlier, instead of ghosting.

**One compromise eye.** For a single anamorphic plane and several seats, design for the eye at
the centre of the smallest cone (seen from the surface) containing all seats. The worst error is
then set by that cone's half-angle in the φ_max formula of 1.4. If the half-angle is bigger
than φ_max, no single image works. Give each seat its own surface, or its own moment in time.

With Pillow and no numpy, do the per-pixel average in projector space a row at a time. It is
one pass.

### 5.5 Tolerance numbers to keep in mind

| Content | Holds for | Source or basis |
| --- | --- | --- |
| Flat picture, text, clock on a surface | Obliquity up to about 45° looks undistorted (binocular compensation); readable to about 60°, then cos θ foreshortening | Vishwanath et al. 2005; geometry |
| Depicted depth in a flat picture | Shears with lateral moves (La Gournerie); outward-pointing things follow every viewer | La Gournerie, via Cutting; Goldstein |
| Pop-out of height z at distance D | φ_max ≈ θ_tol (D − z)/z: 14° for z = 0.2 m at 3 m, 5° for 0.5 m, 2° for 1 m (θ_tol = 1°) | Derived (1.4) |
| Anamorphic "standing" object | Sweet cone about ±5 to 10°; gone past 15 to 20° | Derived lean ≈ viewer's offset angle |
| Line across near door (2.5 m) and far doors (5.5 m) | 2 cm of head movement at 0.25°, 8 cm at 1° | Derived (1.4) |
| Stereo flatness detected | Depicted depth beyond about 2 cm at 2 m, 4 cm at 3 m, 11 cm at 5 m | η ≈ 1 arcmin, I = 63 mm |
| Peripheral drift, gratings | 0.5 to 2 c/deg: about 5 cm period for 1.5 to 5 m viewers | Kitaoka; geometry |
| Flicker over large areas | At most 3 flashes a second | WCAG 2.3.1 |

### 5.6 Two or more viewers

- **Ambient (unknown, moving people): only view-independent content.** Surface colour,
  relighting, shadows, edges, 2D illusions and slow timing. Nothing joins across the doorway's
  depth step, nothing pops out, and nothing glossy.
- **Story shows with a seated audience: reserve anamorphic moments for one chosen seat**, which
  should be the scan camera's position, because that is the view lumap's `room_view` is correct
  for. Keep each moment short (10 to 20 s), bracket it with attached content, and **design the
  off-axis view to still look good**. Fragments on the wall, near door and far doors that
  assemble into a shape from the seat should still read as a pleasing scatter of light from
  elsewhere, so nobody sees a mistake, only a reveal they missed.
- **Two seats**: give each seat its own surface (the Sugihara idea: each view owns a region), or
  its own moment (alternate reveals), or accept a minimax compromise (5.4) for soft shapes only.
- **Head tracking** (one viewer, RoomAlive style) is the only way to make depth illusions follow
  someone. It serves one person; everyone else sees a swimming picture. It needs low latency (see
  1.4). Leave it for a tracked "player" moment, never ambient.

---

## 6. Twelve ideas for this room, ranked

Ranked by how well they hold from every angle, then by payoff, then by cost to build.

1. **A day crossing the room** (relighting, 4.1). A virtual sun sweeps over 2 to 5 minutes. The
   wardrobe's faces light in turn, the table objects throw soft shadows across the table that
   swing and lengthen, the wall warms then cools, and the doorway stays darker, so the hallway
   reads as deeper. *Uses: wardrobe faces, table and its objects, wall, doorway.*
2. **Edge light travelling near to far** (4.4, 2.5). A chase runs around the near door's frame,
   jumps (as a timed sequence, never a continuous line) to the doorway, then to the two far
   doors and back along the wardrobe's edges. Add a reverse-phi section where it seems to run
   backwards. *Uses: near door, doorway, far doors, wardrobe edges, table rim.*
3. **Material swaps** (4.3, 3.3). The wardrobe turns oak, then marble, then brushed matte
   metal, and the near door turns paper, crossfading every few minutes, with compensation from
   the scan's black and white photos. *Uses: wardrobe, near door, table top if matte.*
4. **Rotating Snakes wall** (2.1). A still peripheral-drift field (about 5 cm period, four-step
   black, dark grey, white, light grey, counter-rotating rings) framed in part of the main wall.
   It moves when you are not looking at it, and its contrast breathes over a minute. *Uses:
   wall.*
5. **Watercolour doors** (2.8). The near door and both far doors are tinted by only a thin
   purple-and-orange double outline, so they glow faintly with almost no light. It is the
   ambient frame for the clock and notification banners. *Uses: near door, far doors.*
6. **Life in the hallway** (4.1, 2.9). Warm light pools on the far doors as if a lamp is on
   down the hall, and now and then a soft shadow passes across them, someone walking by. These
   are shadows on surfaces, read as lighting (Adelson), so they are right from anywhere.
   *Uses: doorway, far doors.*
7. **The watcher** (1.3). A flat painted face on the near door, or a portrait on the wardrobe,
   whose eyes look straight out. The La Gournerie shear makes it look at **every** viewer at
   once, with no tracking. Blink it occasionally. *Uses: near door or wardrobe.*
8. **Breathing objects** (4.2). Deformation-Lamps luminance motion makes the table objects and
   the wardrobe sway or breathe slightly on a beat or when a notification arrives. Keep it small
   and brief (Radial Wobble lesson). *Uses: table objects, wardrobe.*
9. **The room shrinks** (2.4). Thirty to sixty seconds of slow spiral flow on the wall in a
   story show, then a cut to plain warm light: for a few seconds the wardrobe and doors seem to
   draw away. *Uses: wall, then the whole room.*
10. **Tilting café wall** (2.3). A tile pattern on the wall or near door whose row offset drifts
    slowly, so perfectly straight rows seem to tilt back and forth like a ship's deck. *Uses:
    wall or near door.*
11. **Clock and banner glow** (2.9, 2.6). A Cornsweet ramp around the clock face and banner
    frames makes them look lit from within at low power. The banner ticker slides over a striped
    band so its text seems to step (footsteps), drawing the eye without flashing. *Uses: wall,
    near door, wherever the clock sits.*
12. **Op-art panel** (2.2, 2.7). The wardrobe front carries a framed scintillating grid, or two
    projected gratings beating into a slow magnified moiré, at moderate contrast and never
    strobed. The wardrobe's own panelling can be one of the gratings. *Uses: wardrobe.*

Saved for the chosen seat (not ambient): a "hole" through the wall beside the doorway, or a
shape assembled from fragments on the wall, near door and far doors. Design it for the scan
camera's position and keep it under 20 s.

---

## Sources

- Jones, Benko, Ofek, Wilson. *IllumiRoom: Peripheral Projected Illusions for Interactive
  Experiences*, CHI 2013. https://www.microsoft.com/en-us/research/publication/illumiroom-peripheral-projected-illusions-for-interactive-experiences/
  (PDF: https://www.microsoft.com/en-us/research/wp-content/uploads/2013/04/illumiroom-illumiroom_chi2013_bjones.pdf)
- Jones et al. *RoomAlive: Magical Experiences Enabled by Scalable, Adaptive Projector-Camera
  Units*, UIST 2014. https://www.microsoft.com/en-us/research/?p=168386 ; toolkit:
  https://github.com/thiagoribeirodamotta/RoomAliveToolkit
- Vishwanath, Girshick, Banks. *Why pictures look right when viewed from the wrong place*,
  Nature Neuroscience 8, 2005. https://www.nature.com/articles/nn1553 ;
  https://research-portal.st-andrews.ac.uk/en/publications/why-pictures-look-right-when-viewed-from-the-wrong-place/ ;
  project page http://bankslab.berkeley.edu/projects/projectlinks/picturesright.html
- Pirenne 1970, Kubovy 1986, Cutting 1987 and 1988, La Gournerie 1859, as discussed by Busey,
  Brady and Cutting 1990 and Yang and Kubovy 1999:
  https://ntrs.nasa.gov/api/citations/19900013618/downloads/19900013618.pdf ;
  https://link.springer.com/content/pdf/10.3758%2FBF03205006.pdf
- Fraser and Wilcox 1979; Kitaoka and Ashida 2003, *Phenomenal characteristics of the
  peripheral drift illusion*. https://www.psy.ritsumei.ac.jp/akitaoka/VSJ03sab.html ;
  https://www.psy.ritsumei.ac.jp/akitaoka/PDrift.pdf ; https://en.wikipedia.org/wiki/Peripheral_drift_illusion
- Backus and Oruç 2005, *Illusory motion from change over time in the response to contrast and
  luminance*, J. Vision 5(11). https://www.psy.ritsumei.ac.jp/akitaoka/Backus-2005-jov-5-11-10.pdf
- Atala-Gérard and Bach 2017, *Rotating Snakes illusion: quantitative analysis*, i-Perception.
  https://pmc.ncbi.nlm.nih.gov/articles/PMC5308384 ; demo https://michaelbach.de/ot/mot-snakesLum/
- Hisakata and Murakami 2008 (eccentricity and luminance of peripheral drift), Vision Research,
  as summarised in https://www.psy.ritsumei.ac.jp/akitaoka/sendai2013.html
- Zanker and colleagues on Riley's *Fall*:
  https://research.tilburguniversity.edu/en/publications/looking-at-op-art-gaze-stability-and-motion-illusions/
- Moiré: https://michaelbach.de/ot/lum-moire1/index.html , https://michaelbach.de/ot/lum-moire2/index.html
- Café Wall (Gregory and Heard 1979): https://michaelbach.de/ot/ang-cafewall/index.html ;
  https://www.psy.ritsumei.ac.jp/~akitaoka/cafewalle.html ; Zöllner variant
  https://michaelbach.de/ot/ang-tiltedTable/index.html ; Fraser spiral https://michaelbach.de/ot/ang-fraser/index.html
- Motion aftereffect: https://michaelbach.de/ot/mot-adapt/index.html (Anstis, Verstraten and
  Mather 1998, Trends in Cognitive Sciences 2(3))
- Reverse phi (Anstis 1970): https://michaelbach.de/ot/mot-reversePhi/index.html
- Footsteps (Anstis 2001, Perception 30): https://journals.sagepub.com/doi/10.1068/p5689 ;
  https://michaelbach.de/ot/mot-feetLin/index.html ; https://www.psy.ritsumei.ac.jp/akitaoka/footstepillusion-movies-figures.html
- Hermann and scintillating grids (Schrauf, Lingelbach and Wist 1997):
  https://michaelbach.de/ot/lum-herGrid/index.html , https://michaelbach.de/ot/lum-scGrid/ ,
  https://michaelbach.de/ot/lum-herGridCurved , https://en.wikipedia.org/wiki/Grid_illusion
- Neon spreading (van Tuijl 1975): https://michaelbach.de/ot/col-neon/index.html ; watercolour
  (Pinna, Brelstaff and Spillmann 2001; Pinna, Werner and Spillmann 2003):
  https://michaelbach.de/ot/col-watercolor/index.html , https://en.wikipedia.org/wiki/Watercolor_illusion
- Adelson's checker shadow: https://michaelbach.de/ot/lum-adelsonCheckShadow/index.html ;
  Cornsweet: https://michaelbach.de/ot/lum-cobc/index.html
- Sugihara, ambiguous cylinders: https://www.isc.meiji.ac.jp/~kokichis/ambiguousc/ambiguouscylindere.html ;
  impossible motion: https://illusionoftheyear.com/2010/05/impossible-motion-magnet-like-slopes/ ,
  https://www.isc.meiji.ac.jp/%7Ekokichis/impossiblemotions/impossiblemotionse.html
- Geng, Park, Owens. *Visual Anagrams*, CVPR 2024. https://arxiv.org/abs/2311.17919
- Kaplan and Salesin. *Escherization*, SIGGRAPH 2000. https://history.siggraph.org/?p=118304
- Two-view anamorphosis (Bard senior project, 2015): https://digitalcommons.bard.edu/senproj_s2015/306 ;
  De Comite and Grisoni, *Numerical Anamorphosis*, 2015: https://cristal.univ-lille.fr/~decomite/papers/siggraph2015.pdf
- Raskar, Welch, Low, Bandyopadhyay. *Shader Lamps*, EGWR 2001.
  https://web.media.mit.edu/~raskar/Shaderlamps/shaderlamps.html ;
  PDF https://web.media.mit.edu/~raskar/RaskarPapers/shaderlampsRaskar01.pdf
- Raskar et al. *iLamps*, SIGGRAPH 2003. https://www.merl.com/publications/TR2003-23
- Bimber and Raskar. *Spatial Augmented Reality*, A K Peters 2005.
  https://www.routledge.com/Spatial-Augmented-Reality-Merging-Real-and-Virtual-Worlds/Bimber-Raskar/p/book/9781568812304
- Grossberg, Peri, Nayar, Belhumeur. *Making One Object Look Like Another*, CVPR 2004.
  https://www.cs.columbia.edu/%7Ebelhumeur/conference/projector-cvpr04.pdf
- Bimber et al. *The Visual Computing of Projector-Camera Systems* (STAR):
  https://www.academia.edu/17347889/The_Visual_Computing_of_Projector_Camera_Systems
- Grundhöfer and Iwai. *Recent Advances in Projection Mapping Algorithms, Hardware and
  Applications*, CGF 2018. https://studios.disneyresearch.com/wp-content/uploads/2019/03/Recent-advances-in-prjection.pdf
- Bermano et al. *Augmenting Physical Avatars Using Projector Based Illumination*, 2013.
  https://studios.disneyresearch.com/2013/11/01/augmenting-physical-avatars-using-projector-based-illumination/ ;
  *Makeup Lamps*, 2017. https://studios.disneyresearch.com/2017/04/24/makeup-lamps-live-augmentation-of-human-faces-via-projection/
- Raskar, Ziegler, Willwacher. *Cartoon Dioramas in Motion*, NPAR 2002.
  https://web.media.mit.edu/~raskar/Shaderlamps/CartoonDiorama/index.html
- Kawabe, Fukiage, Sawayama, Nishida. *Deformation Lamps*, 2015/2016. https://arxiv.org/abs/1509.08037
- Siegl et al. *Real-Time Pixel Luminance Optimization for Dynamic Multi-Projection Mapping*,
  SIGGRAPH Asia 2015. https://vcai.mpi-inf.mpg.de/projects/MZ/Papers/SGASIA2015_PM/paper.pdf
- W3C, *Three Flashes or Below Threshold* (WCAG 2.3.1).
  https://www.w3.org/WAI/WCAG21/Understanding/three-flashes-or-below-threshold.html
