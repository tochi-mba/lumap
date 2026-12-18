# Cinema Show-Director Prompt Template & Example

Use this brief when asking Claude, the AI Companion, or a subagent director to design a
full-length, projection-mapped lumap show that looks like a professional architectural VJ /
pyrotechnic production instead of flat geometric doodles or repetitive static loops.

Every line below uses plain ASCII (`-` or `--`, zero em-dashes).

---

## 1. Reusable Show-Director Prompt Template

Copy and fill in the bracketed placeholders (`<...>`):

```text
You are the Show Director for "<SHOW_NAME>". Build a complete, gallery-grade architectural
projection-mapping show in `<OUTPUT_DIR>` using the saved room scan at `<SCAN_DIR>`.

### Art & Quality Bar
1. Zero stick figures, zero crude geometric doodles, zero giant static or repetitive loops.
2. Generate 16-20+ studio-lit, museum-grade hero artwork plates on PURE #000000 BLACK
   backgrounds (using image generation or high-craft PBR 3D renders in Blender) tailored to
   each song's real-world visual identity, album aesthetic, and lyrics.
   - Check recent photos/album eras for named artists before designing portraits or sculptures.
3. Visually inspect EVERY generated asset before using it. Reject and regenerate anything
   muddy, off-model, low-contrast, cluttered, or amateur.
4. Animate hero plates using 2.5D depth parallax, shader displacement, camera pushes,
   volumetric lighting, and beat-locked particles so every surface breathes and evolves.

### Firework & Architectural Choreography
Study real pyrotechnic choreography and flagship projection-mapping shows before timing cues:
- Follow the arc: Launch -> Ascent -> Apex -> Burst -> Cascade -> Afterglow.
- Use negative space and brief blackout anticipation (0.4-1.0 s) right before major drops so
  every impact hits twice as hard.
- Treat each physical wall as a SUB-GRID matrix (not just one big rectangle): e.g., left wall
  4x4 cells, right wall 3x6 cells, upper/lower door panels, header arch, ledge & backsplash,
  and physical room anchors (light switch, door handle, lamp, shelf edge).
- Choreograph continuous cross-room motion where beams, sparks, ribbons, and waves physically
  travel across adjacent surfaces and jump between anchors.

### Musical Structure & Full-Length Pacing
- Let every song breathe for its real natural length right up to the actual DJ/mix transition
  point (avoid rushed 15-second clips).
- Sprinkle well-matched connector tracks between headline transition pairs so iconic seams
  feel earned, dynamic, and surprising.
- Match energy curves across verses, pre-choruses, builds, fakeout drops, drops, and
  breakdowns -- never park one loop on a wall for an entire song.

### Cue Density & Dedicated Multi-Stage Transitions
- Author 80-150+ precision musical cues evolving every 8-16 bars across acts and bridges.
- Build a UNIQUE multi-stage visual transition for EVERY track seam matched to the audio
  effect:
  * Vinyl brake -> gravitational vortex pull into a room anchor -> brief blackout ->
    razor-thin golden door-crack spill.
  * Bass swap blend -> cell-by-cell sub-grid takeover sweeping across the room.
  * Tempo ramp / riser -> accelerating tracer arcs launching from the ledge up the arch ->
    synchronized full-room detonation on the downbeat.
  * Echo / delay throw -> alternating left/right call-and-response surface flashes.

### Validation, Privacy & Deliverables
- Reuse only the requested room scan, copied into `<OUTPUT_DIR>\<SHOW_SLUG>.scan\wall\` with
  camera names redacted (never leak personal device names or mutate original saved scans).
- Never reuse built-in lumap library assets when asked for an all-original showcase pack.
- Never commit commercial audio files (`.mp3`, `.flac`, `.wav`) into git.
- Validate `<OUTPUT_DIR>\<SHOW_SLUG>.lumap.toml` with `lumap validate` (0 errors, 0 warnings).
- Export high-resolution simulated-room stills (every act, key drops, transition seams, and
  sub-grid waves), a hero asset contact sheet, and an audio-synced highlight reel.
- Take your time -- craft, cohesion, visual polish, and seamless transitions matter most.
```

---

## 2. Concrete Example Brief ("Selecta Odyssey v2")

This is the exact direction brief used to direct the **Selecta Odyssey v2** bedroom VJ show:

```text
You are the Selecta Odyssey v2 Director -- build a BRAND NEW, genuinely jaw-dropping,
gallery-grade architectural projection-mapping bedroom show in
C:\Users\tochi\Documents\lumap-shows\selecta-odyssey\ that fixes every critique of v1 and
looks like a real Anyma / Tomorrowland / Burj Khalifa / Disney firework-projection show.

### Critical Requirements
1. ZERO stick men, ZERO amateur PIL geometric doodles, ZERO giant repetitive boring loops.
   - Use image-generator (Nano Banana) to generate 16-20+ studio-lit, museum-grade,
     hyper-detailed hero artwork plates on PURE #000000 BLACK backgrounds.
   - Visually inspect EVERY generated image with read_file -- regenerate anything muddy,
     amateur, or off-model until it looks genuinely breathtaking.
   - Key bespoke hero plates (pure #000000 black, dramatic rim lighting, projection-ready):
     * Asake (M$NEY / "Forgiveness"): Museum-lit Italian Carrara Statuario marble sculpture
       bust of clean-shaven Asake (ZERO locs, ZERO face tattoos) with 24K molten kintsugi
       gold fissures and emerald/gold rim lighting.
     * Talking / Bongo Drums: Hyper-detailed carved West African talking drums and bongos
       with warm wood grain, tension cords, and glowing gold/emerald acoustic shockwave skins
       (pulsing on exact drum transients).
     * Viper ("The Viper"): Photorealistic bioluminescent emerald viper coiling through
       fractured dark obsidian glass with glowing emerald eyes and fangs.
     * Cathedral ("Pray For Me"): Gothic stained-glass rose window and towering obsidian-and-
       crimson cathedral arches with golden eclipse light shafts.
     * Frost Heart ("Shivers"): Photorealistic frost-shattered crystalline anatomical heart
       with electric crimson veins and falling ice shards.
     * Studio 54 ("Honey Bee" / "This Time Baby"): Hyper-detailed golden honeycomb with
       luminous amber nectar and iridescent bees + Studio-54 chrome crystal mirrorball with
       warm tungsten beams.
     * Volcanic Heart ("Love Me Again"), architectural chrome subwoofer monoliths
       ("Party Rock Anthem"), and high-fashion volumetric-lit stylized editorial dancers /
       silhouettes (photoreal/editorial rim-lit art, NEVER stick figures).
     * Plus bespoke hero plates for every extra curated connector song added to the mix.

2. Research firework and pro projection-mapping choreography first:
   - Choreograph Launch -> Ascent -> Apex -> Burst -> Cascade -> Afterglow, negative space /
     blackout anticipation before drops, sub-grid architectural cell matrices, and continuous
     cross-room motion where energy physically travels seamlessly across:
     light_switch -> left_wall (4x4 sub-grid) -> arch_header -> door_upper / door_lower /
     hall_portal -> right_wall (3x6 light-organ matrix) -> counter_ledge & ledge_backsplash
     -> desk_lamp_accent.

3. Full-length Selecta audio mix WITH extra curated songs sprinkled in between:
   - Inspect C:\Users\tochi\Documents\Code\selecta and the user's audio library.
   - Generate a full-length seamless mix where each song plays for its real natural length
     right up to Selecta's actual transition point (NOT 15-second snippets), sprinkling extra
     well-matched tracks between the 5 signature Selecta transitions:
     * Let Me Be Your Fantasy -> XTC
     * Pray For Me -> Forgiveness
     * Shivers -> The Viper
     * Honey Bee -> This Time Baby
     * Love Me Again -> Party Rock Anthem

4. 100+ precision musical cues, sub-grid choreography & dedicated multi-stage transitions:
   - Copy and redact the saved bedroom scan (camera = "Bedroom Camera") inside
     selecta-odyssey.scan\wall\.
   - Author 100+ timed cues across verses, pre-choruses, builds, fakeout drops, drops,
     breakdowns, and dedicated multi-stage visual transitions matching EVERY audio seam
     (vinyl_brake vortex -> blackout -> door-crack gold spill; bass_swap_blend cell-by-cell
     sub-grid takeover; tempo_ramp accelerating firework arcs -> detonation).
   - Animate Nano Banana hero plates via Blender / 2.5D depth parallax / shader displacement /
     volumetric particle fireworks / beat-transient locks so NOTHING sits as a giant static loop.

5. Outputs, validation & showcases:
   - Zero built-in lumap library assets and zero commercial audio committed into git.
   - Validate selecta-odyssey.lumap.toml with `lumap validate` (0 errors, 0 warnings).
   - Save high-res simulated-room stills (every act, transition, firework burst, sub-grid
     wave), hero plate contact sheet, and an audio-synced highlight preview reel into the
     visuals showcase folder, plus mix & seam previews into the audio showcase folder.
   - Take your time -- quality, artistry, seamless transitions, and visual craft come first.
```
