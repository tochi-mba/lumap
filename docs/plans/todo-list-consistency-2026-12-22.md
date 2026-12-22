# To-do list consistency audit (2026-12-22)

Read-only audit of `/home/user/lumap/todo` (503 to-dos when finished; 484 at the start, other
agents were adding and detailing during the audit). Nothing in the repository was changed and
cargo was not run. Quotes are from the to-do bodies as they stood; file names are the ids
(`todo/<id>.md`). Code checks were greps only.

How it was read: every area's files together for ui, app, docs, site, tests, ci, security,
control, remote, companion, ambient, assistant, lab, music, audio, record, game, camera, vision,
render, looks, media, perf, rig. **Scan (80 files) and library (151 files) were not read in full**:
their front matter, `Needs:` lines, the framework to-dos and themed greps (photo counts, flash
limits, trust words, share formats, weather, text bands) were read; individual effect/look/widget
pitches were not compared line by line. Treat sections 1 and 2 as complete for the other areas and
as a sample for those two.

Mechanical checks (all 503): no `depends` names a missing id; no cycle in declared `depends`; every
`files:` path exists; every id matches its file name.

Order inside each section: most harm first, if two agents took the two to-dos at once.

---

## 1. Contradictions

### DONE C1. Light on a face: keep it off people, or follow the face (eye safety)
- `somebody-is-in-the-light` (vision p1): "Light goes low on whoever stands in the beam"; a surface
  can say *People welcome* "and is left alone, except for the head: the top quarter of the shape
  plus 10 cm".
- `shadow-tricks-keep-out-of-faces`: effects draw "never on the person".
- `face-follow-a-face-with-light` (vision p2): "lumap finds a face and keeps light on it as it
  moves"; "The projector never lights the eyes: a soft dark patch sits over each eye, always, with
  no switch". Seven library to-dos build on it (`face-masks-that-move-with-you`,
  `face-plays-the-wall`, `face-halo-wings-and-crown`, `face-a-character-copies-you`,
  `face-on-a-shirt-or-a-held-card`, `face-paint-it-on-the-phone`, `mask-make-your-own`).
- Neither side names the other. The head guard darkens exactly what the face effects light.
- **Do:** ask the owner which wins (see D1), then write one rule in `somebody-is-in-the-light`
  ("a followed face is the one exception, eye patches always") and add it to `depends` of
  `face-follow-a-face-with-light`. Until then nobody should take a `face-*` to-do.

### DONE C2. Camera lost while beam dimming is on: 30 % or black
- `somebody-is-in-the-light`: "8. When the camera is lost: not black for the whole room but 30 %,
  and the card says so. Black at a party reads as broken." and "1. Never black: 8 % light".
- `beam-dimming-on-the-real-rig`: "Check that they go dark ... and that unplugging the camera turns
  the projector black."
- `rig-check-people-and-cameras`: "8 % light on a face" (agrees with the first).
- **Do:** reword `beam-dimming-on-the-real-rig` to test whatever `somebody-is-in-the-light` decides,
  add `depends: [somebody-is-in-the-light]` to it. Owner decision D1 covers the number.

### DONE C3. "Eye-safe" in the name, "not a safety device" in the rule
- `somebody-is-in-the-light`: "This is a comfort, not a safety device".
- `camera-ir-night-vision-detection-and-role`, `vision-ir-dark-room-presence-and-hands`,
  `follow-ups-found-in-the-december-audits`: "Eye-safe Beam Dimming" / "Eye-Safe Beam Dimming" as
  the feature's name on screen.
- **Do:** reword the three to the name `somebody-is-in-the-light` settles on; add the pair to
  `one-word-for-one-thing`.

### C4. Remaking the show after hand edits: ask, or never ask
- `make-the-show-gives-back-what-it-took` (p1): "remaking asks when cues were edited by hand".
- `change-this-part-keep-the-rest`: "A part the owner edited by hand ... is **kept** by itself:
  *Make the show again* asks nothing and leaves it".
- **Do:** keep the second (it is the later, more detailed design); reword the first to "hand-edited
  cues are kept and said in one line", and make it depend on, or fold that bullet into,
  `change-this-part-keep-the-rest`.

### DONE C5. Hands and gestures during a live show
- `things-that-answer-people`: "**In a show:** the same list, locked, still showing what fired;
  only *Turn the camera off* works", and "Weighty actions (GO, blackout, recording) start with a
  0.6 s hold".
- `hands-off-switch-while-live` (p1): "Done: a Hands pill in show mode and on the phone (H key)
  ...; no sign can black out or record unless the owner ticked it".
- `hold-here-touch-here`: the ring "fills in 0.8 s; 1.5 s for weighty things".
- Three answers to "can a hand black out a live show, and after how long": yes after 0.6 s; only if
  ticked; after 1.5 s.
- **Do:** `hands-off-switch-while-live` is the p1 and the safer one: make it the rule, reword the
  other two to cite it, and pick one hold time (see N-table).

### DONE C6. Key M (and R) in a live show: three jobs for one key
- `keys-that-act-in-a-live-show`: M is "ambient sound on or off written into the saved show"; "R
  starts recording at once and a second press within 2 s stops it" (title: "Decide which keys may
  act").
- `music-mute-volume-and-songs-that-moved`: "Nothing mutes the show's music: key M and the phone's
  Mute act on ambient sound only" (wants M to mute the music).
- `show-lyric-and-word-hit-markers`: "pressing **`M`** (or clicking **Mark here**) drops a glowing
  named flag".
- `games-pause-restart-and-blackout`: "the R key restart[s] at once and wipe[s] all scores";
  `keep-the-last-minute` uses Shift+R; `docs-rewrite-perform-pages` lists the live keys as "Space,
  B, A, R, ?, F10, Escape twice" (no M).
- **Do:** owner decision D3 first; then one key table in `keys-that-act-in-a-live-show` and the
  other four cite it. `show-lyric-and-word-hit-markers` needs another key whatever is decided.

### C7. Painted scenes: animate the stills, or delete them and draw in code
- `looks-scenes-that-live` (looks p1): "Scenes are stills ... Crop the bounds, 1.5 percent parallax
  from depth, a moving subject ... Airlock, hallway, forest and storm first" (in
  `scenes_odyssey.rs`).
- `scenes-drawn-the-odyssey-eight` (media p2): "draw each scene in code ... Done when: the eight
  JPEGs are gone"; `scenes-drawn-the-story-six`: "`assets/scenes/` holds no picture".
- `follow-ups-found-in-the-december-audits`: "The owner settles the licence of the scene art in
  assets/scenes/SOURCES.md".
- Same file, opposite directions; the p1 animates pictures the p2s delete, and the licence of
  those pictures is unsettled.
- **Do:** ask the owner (D4). If the art's licence is not clean, close `looks-scenes-that-live`
  and raise the two `scenes-drawn-*` to p1; otherwise set `scenes-drawn-*` to `later`.

### DONE C8. The first page a newcomer is sent to
- `newcomer-reaches-first-light` (p1): "the welcome link opens first-light.md; README and site lead
  with it".
- `docs-first-show-tutorial` (p2): a new `docs/get-started/first-show.md`; "the welcome screen
  (start.rs) links to it"; README becomes five lines and a link to it.
- **Do:** merge: one first page. Keep `first-light.md` (it exists and another agent is editing it
  now), fold the tutorial's parts in or link it second; reword `docs-first-show-tutorial`.

### DONE C9. Starter/Studio: removed, or documented
- `quiet-screen-until-you-ask` (ui): "one switch Show technical details in place of Starter/Studio".
- `docs-rewrite-rig-pages`, `docs-rewrite-ambient-interactive-pages`: "Mark what only shows in
  Studio mode".
- **Do:** add `depends` on `quiet-screen-until-you-ask` in the two docs rewrites, or reword them to "mark
  what only shows with technical details on".

### DONE C10. Where release notes go: `whats-new/0-16.md` or a new version
- About 319 to-dos carry the footer "CHANGELOG.md & docs/reference/whats-new/0-16.md -- add
  entry".
- `docs-dead-labels-and-the-list-that-excuses-them`: 0-16.md describes "unreleased First light
  under released 0.16.0"; `lints-and-splits-mean-something`: "the 0.16 What's new page describes unreleased
  work while version is still 0.16.0 and 319 to-do files tell tasks to write there: the owner
  decides the version".
- Code: `Cargo.toml:7 version = "0.16.0"`; `docs/reference/whats-new/` holds 0-12 to 0-16 only.
- **Do:** owner decides the next version (D5); then one scripted reword of the footer.

### DONE C11. Coverage floors: two to-dos set the same numbers from different bases
- `overhaul-p9-ci`: "set each floor to lower of CLAUDE.md promise and measured minus half a point".
- `coverage-counts-production-code`: floors should "measure production code" (28 % of `src` is
  tests).
- Code: `xtask/src/coverage.rs:26  ("lumap-core", 7_500)` while CLAUDE.md says 95 %.
- **Do:** `coverage-counts-production-code` first (add it to `depends` of `overhaul-p9-ci`), delete
  the floor bullet from `overhaul-p9-ci`.

### DONE C12. Python runtime in the installer: keep and license it, or remove it
- `bundled-tools-provenance` (p1): keeps the bundled tools and writes down their source and
  licence.
- `wire-or-remove-what-nothing-reads`: "installer ships a Python runtime and lumap_assistant that
  nothing runs".
- **Do:** decide remove-or-wire first (one line in `wire-or-remove-what-nothing-reads`), then
  `bundled-tools-provenance` covers only what stays. Add the depends.

### DONE C13. What the wall shows when the projector or the app is lost
- `lost-device-on-the-real-rig` (p1): "Decide what the wall should show while waiting or after the
  cap (today: the frozen picture, then the desktop)".
- `show-stop-save-and-crash`: "recovery holds black, not the desktop".
- `cues-edit-fast-and-keep-hand-work`: "recovery question is asked before going live and Escape answers 'not now'"
  against `show-stop-save-and-crash`: "a crash comes back live" and resumes at the clock.
- **Do:** one owner answer (D6: black, frozen, or a holding look; ask or resume), written in
  `show-stop-save-and-crash`; the other two cite it.

### DONE C14. Surface parts: two vocabularies for the same field
- `every-surface-knows-its-part` (title): "stage, star, chorus, line, spark, reading place or keep
  dark".
- `room-designs-itself` (depends on it): parts "*canvas*, *reading*, *accent*, *ledge*, *keep
  dark*".
- **Do:** reword `room-designs-itself` to the seven of `every-surface-knows-its-part` (it is the
  dependency and owns the enum).

### C15. "Room" means three things
- `rooms-each-room-keeps-its-own` (p1): "a Room {id, name}; room = \"<id>\" in the show file".
- `one-word-for-one-thing`: "**Room** (a saved spot or mapping)".
- Also the phone's "Room link" role and "Room tab" (`remote-home.js`), and "Room Mode".
- **Do:** settle in `one-word-for-one-thing` before `rooms-each-room-keeps-its-own` adds a schema
  field with that name; add the depends.

### DONE C16. Sound delay: three owners of one setting
- `sound-delay-that-measures-itself` (music): "Two numbers in the preferences, not the project: one
  delay per sound output, one for the projector".
- `tool-one-ball` (library p3): "Settings: `Sound delay` (0 to 500 ms, default 0, saved for this
  computer)".
- `game-one-fair-clock` (game): "build it on the `Sound delay` that `tool-one-ball` adds, not
  beside it", "Needs: tool-one-ball", but `depends: [sound-delay-that-measures-itself]`.
- **Do:** the setting belongs to `sound-delay-that-measures-itself`; `tool-one-ball` becomes its
  hand-set fallback screen (add depends); fix `game-one-fair-clock`'s Needs line.

### DONE C17. Slow looks: three step-downs, and two cures for soft looks
- `slow-looks-are-said-and-eased` (perf p1): status pill names the slow thing "with 'Lighter'
  beside it"; "late_sources feeds the status and the step-down".
- `library-says-what-a-tile-needs-and-costs`: the tile "offers 'Lighter' (half size, 30 a second)".
- `made-things-stay-safe` (render p1): "a frame-time guard that halves the made thing's
  resolution, then its rate".
- `looks-sharp-and-unstretched` (looks p1): "Draw at 512 (measure the cost first)" against
  `looks-drawn-by-the-graphics-card` (render p2): "at the largest size any surface needs, up to
  1920 wide"; `looks-for-the-big-days` note: 48/44/114 ms a frame against 8 ms, "the real fix:
  drawing on the graphics card".
- **Do:** one step-down, in `slow-looks-are-said-and-eased`; the other two depend on it and only
  add their words. Decide GPU-first or 512-first: doubling CPU size while three to-dos fight
  slowness is wasted if the GPU path lands (raise `looks-drawn-by-the-graphics-card` to p1 or make
  `looks-sharp-and-unstretched` depend on it).

### C18. `wall-apps-a-third-kind` moves the wrong thing
- `wall-apps-a-third-kind`: "hand paint (light-try-a-paint) and Borrow a Colour move into it".
- `light-try-a-paint`: "Kind: scenery you can use ... Your wall is deep green ... and you have not
  bought any paint" (a paint-colour preview, needs a scan, no hands).
- `app-endless-canvas`: "Hand paint, which it builds on, is
  `crates/lumap-session/src/room/hand_pen.rs`".
- **Do:** reword `wall-apps-a-third-kind` to name the hand pen, not `light-try-a-paint`. Also its
  "each existing thing is in exactly one" of three kinds does not say where tools ("Kind: tool",
  9 to-dos), widgets, lights, media treatments ("a new header, Bring it to life" in
  `media-bring-it-to-life`) and face masks go: say so.

### DONE C19. Design from a prompt: approval card, or no approval
- `copilot-first-use-errors-and-memory`: "every change set is a card with Keep / Undo,
  design-from-prompt included".
- `make-my-room-a-show`: one call scans, maps, designs and saves with no approval, "one undo step".
- **Do:** reword `make-my-room-a-show`: the lab/CLI path may run unattended, the in-app path shows
  the card; add depends.

### DONE C20. Trust of a found surface: the finder's score, or never the score
- `make-my-room-a-show`: "take the found surfaces whose `score` is good ... up to eight"; dropped
  "when check stays over 4 camera pixels"; done "within 2 pixels".
- `the-room-appears-already-mapped` note: "The finder's score is about size and flatness, not
  about whether sides are right: do not show it as trust"; words Sure / Check this / Guess, "within
  1 camera px", "Use these 9"; `ten-surfaces-worth-having` (ten); `proven-score`: "the 97 % rule".
- **Do:** `make-my-room-a-show` reuses the list and the trust of `the-room-appears-already-mapped`
  (whose item 8 is already "a command and a lab step, 'map the room'"); add depends; one number for
  "how many" and "how close".

### DONE C21. Night: movement must not wake the room, and movement must light the path
- `night-a-restart-does-not-wake-the-room` (ambient p1): "'Movement wakes the room at night' (off
  by default, and then only to a dim path light, never the Greeting)"; "a test moves in bed and
  sees black".
- `vision-ir-dark-room-presence-and-hands` / `camera-ir-night-vision-detection-and-role` (p1):
  the "2 AM Bedside Path Light (`night_standup_path_light`)" fires on a person standing up,
  "keeping real human motion crisp".
- With the new default off, the IR work lights nothing. Not opposite, but the default is unsaid on
  one side.
- **Do:** add a sentence to the IR to-dos: "only when 'Movement wakes the room at night' is on";
  add depends on the night to-do.

### DONE C22. Phone remote's first tab and the record command
- `remote-sofa-page`: first tab "**Home**" with Tonight, Atmospheres, Games, Music, Lamp, *Wall
  off*; adds a `record` command to the phone.
- Code: `crates/lumap-control/assets/remote-home.js:1` "what the Room tab shows first. The scene,
  the lamp, the sound, Good night and Send a photo stay on the page".
- `recorder-leftovers-are-its-own`: "SetParam /record/start from MCP or the Assistant starts a
  recording though the rights table says never"; owner rule in `docs-motion-clips`: "shows are not
  recorded unless they ask".
- **Do:** reword `remote-sofa-page` against today's page (it reads as written before
  `remote-home.js`), and drop `record` from the phone until D2 is answered.

### DONE C23. Filming with people in it
- `room-scale-sixty-second-hook`: script includes "Walking across the room while a Follower screen
  glides".
- `promo-videos`: "Nobody in the pictures, nothing that tells where the room is. Nothing is
  published without the owner". `docs-motion-clips`: "Ask before filming".
  `a-show-made-to-be-filmed`: "only when he asks for it: shows are not recorded otherwise".
- **Do:** reword the hook script (a hand or a shadow, or the owner films it themself).

### C24. Position check: two rules for "it moved"
- `projector-moved-seen-without-white`: "Three results in a row beyond a few pixels" and, in the
  same file, "At 1 camera px with 99 % certainty twice running". Its note: the white check "is a
  switch that is off until asked for", against `rig-check-actioncam-multicam` note: "ambient follow check
  (white then black every 3 minutes)".
- **Do:** split `projector-moved-seen-without-white` in two (it holds two plans) and keep one rule.

### DONE C25. Built-in strobe above the limit every new thing must keep
- `made-things-stay-safe`: "no more than three flashes a second ... the owner can lift the white
  cap for a venue but not the flash limit".
- `docs-rewrite-design-pages`: the built-in generator's warning, "the strobe above three flashes a
  second can trigger seizures"; `follow-ups-found-in-the-december-audits`: "Layered looks and films
  together can still pass three flashes a second".
- The 3-a-second number itself is the same in every to-do that states one (good).
- **Do:** say in `made-things-stay-safe` whether the limiter also covers built-in looks and the
  strobe (I would: one limiter at the output, strobe behind an explicit owner switch); owner D7.

### C26. Scan photos and time: every stage adds its own
- `one-second-pass`: "Gives all later stages one door for extra photos" (at most 20).
- `what-the-wall-gives-back`: "take six more photos at the end of a scan"; `proof-light-with-a-code`:
  "every side in eight photos"; `two-brightnesses-for-what-clips`: "The dim set costs up to 36
  photos (about 90 s)" (then: "a wish of the one second pass, not a second set"); `scan-shot-list`:
  "Total 55 to 59 photos, about 2 min 20 s against 1 min 55 s"; `a-second-full-look`: "about 40
  photos"; `dark-parts-you-can-see`: nine greys and black.
- `scan-at-a-steady-beat`: "the scan takes under half of today's time".
- **Do:** one budget line in `scan-shot-list` (photos and seconds, per pass), and
  `what-the-wall-gives-back`, `proof-light-with-a-code`, `dark-parts-you-can-see` ask through
  `one-second-pass`'s door or say why not.

### C27. Smaller ones
- DONE **Look count:** `docs-looks-gallery` "57 looks"; `looks-drawn-by-the-graphics-card` "60 or so";
  `looks-for-the-big-days` "site/index.html says 59 looks; with these it is 62". Code: 61 `Look {`
  in `crates/lumap-core/src/looks.rs`; `site/index.html` says "59 looks" twice. Do: no number in
  to-dos; the site's number from the code.
- DONE **"All fifteen" room effects:** `roomfx-every-effect-gets-the-kit`, `make-remix-any-tile`,
  `make-from-blocks` ("the fifteen built-ins") while `ten-more-room-effects` and
  `five-generative-room-effects` (both p1) add fifteen more. Do: "every room effect".
- **Interactive's first card:** `game-launcher-screen` "Interactive opens with the people, then
  the games" against `things-that-answer-people` "*Interactive*, first card, above the games".
- DONE **Blackout and music:** `the-live-hand` adds "**Black, music on** beside *Panic blackout*, which
  also silences the song today"; `music-mute-volume-and-songs-that-moved` treats that silence as a bug ("Blackout
  silences the music without saying so"). Do: one decision in `music-mute-volume-and-songs-that-moved`.
- **Lost sound:** `the-live-hand` "the cues keep time on the clock ... 'The sound stopped. Lights
  carry on.'" against `music-mute-volume-and-songs-that-moved` "Lost speakers freeze the show up to 8 s with the
  default sync, locked while live" and `show-av-sync-osc-address` "Decide whether it is meant to be
  changed live".
- **Beacon:** `what-this-camera-is-good-for` "blacks out the wall" for Find the controller;
  `game-lamp-games` `locate_one(id)` "with the wall dimmed". Same file `scan/beacon.rs`.
- **Shelves in the Library:** `make-your-own-one-door` "'Mine' in the Library" against
  `library-a-tile-does-what-you-expect` "a first row 'Yours and recent'" and today's "In this
  show".
- **Pause pill:** `lab-pause-really-pauses-and-mcp-keys-stay` "one pill 'Claude is working here'
  with Pause ... and End" against `one-door-for-assistants` "the Lab pill shows who is at work with
  Pause".
- **Smallest window:** `fits-a-small-laptop-at-150-percent` min 640x400, tested at 683x384;
  `quiet-screen-until-you-ask` tests 1280 and 1536 only.
- **Share files:** `app-share-and-install` `.lumapapp`; `make-your-own-pet` "send it as a file";
  `send-a-show-with-its-media` "Pack to send" (folder or zip); `.lumap-map`, `.lumap-story`
  elsewhere; `mask-make-your-own` "a mask is a folder: mask.toml"; `make-your-own-one-door` "one
  saved form (a small TOML recipe with its pictures)". Do: the recipe of `make-your-own-one-door`
  is the one form; pet and mask depend on it; one refusal list (in `app-share-and-install`).
- DONE **Raw code from an AI:** `make-by-saying-it` "never raw code the person cannot read back";
  `companion-makes-things-when-asked` "never raw code, except a shader when the owner ticked 'May
  write shaders'". Do: say the exception in both.

---

## 2. Duplicates and overlaps

| # | To-dos | Keep | Fold in / do |
|---|---|---|---|
| DONE U1 | `camera-password-off-the-command-line` (security p2), `helpers-back-off-and-hide` (sources p3: "a network camera's password is in ffmpeg's argv (netcam_ffmpeg.rs 54)"), `ffmpeg-redirect-drops-the-camera-password` | the security one | delete the password bullet from `helpers-back-off-and-hide`; the redirect one depends on it |
| DONE U2 | MCP key in argv/URL and keys new at each start: `lab-pause-really-pauses-and-mcp-keys-stay` (p1), `secrets-leave-the-show-file-and-the-rules-panel` (p1: "The MCP key sits on a command line and in a URL (mcp_config.rs 179, 189)"), `companion-developer-kit-is-complete` (a), `osc-blackout-first-and-says-no` ("keys kept") | `secrets-leave-the-show-file-and-the-rules-panel` for where keys live; `lab-pause-really-pauses-and-mcp-keys-stay` for pause/revoke | remove the key bullets from the other two and add depends |
| U3 | Shadow monsters / Shadow fill in `shadowplay.rs`: `shadow-tricks-keep-out-of-faces`, `roomfx-pops-and-whites` ("pure white eyes (shadowplay.rs 529)"), `roomfx-first-seven-hear-the-room`, `roomfx-the-rest-to-4-7` | all, in that order | add depends chain; `shadow-tricks` first (safety) |
| DONE U4 | `overhaul-p9-docs-site-installer-sync` item 2 = `docs-screenshots-five-workspaces` item 1 = `art-clock-thumbnails-and-content-presets` ("run that ignored test on a GPU and commit") | `docs-screenshots-five-workspaces` | close `art-clock-thumbnails-and-content-presets`; cut `overhaul-p9-docs-site-installer-sync` to the installer smoke test |
| U5 | Docs snippet/label check: `docs-dead-labels-and-the-list-that-excuses-them`, `overhaul-p9-docs-site-installer-sync` ("do it in one place"), `site-says-how-to-get-past-smartscreen` (dead button check) | `docs-dead-labels-and-the-list-that-excuses-them` | others cite it |
| DONE U6 | `films-tested-on-windows` = `overhaul-p9-ci` bullet 3 | `films-tested-on-windows` | delete the bullet |
| DONE U7 | Kinect: `kinect-decide-wire-or-say-not-yet` and a bullet of `wire-or-remove-what-nothing-reads` | the kinect to-do | delete the bullet |
| U8 | `test-patterns-answer-one-question` ("is the projector resizing the picture, is it smooth, is the sound in time") with `tool-plain-or-plaid`, `tool-one-ball`, `projector-is-reshaping-the-picture` | the three tools | cut `test-patterns-answer-one-question` to removing Checker/Save point |
| U9 | `remote-code-on-the-wall` (p3) with the wall code that exists (`remote-links-that-do-not-bite`: "the wall code already uses http (new_show/party.rs 281)") | `remote-links-that-do-not-bite` for fixes | reword p3 to what is new (placement, Wi-Fi code) |
| U10 | `remote-wall-in-your-hand` with the existing "On the Wall" map (`crates/lumap-control/assets/remote-wall.js:1`) | - | reword to "adds the live picture to On the Wall" |
| DONE U11 | `camera-checked-from-the-show` and `projector-moved-seen-without-white` ("do the two one after the other", "Build that memory once") | both | add depends one way |
| DONE U12 | `settings-written-off-the-frame` and `files-written-off-the-draw-thread` ("Move them to the writer thread planned in ...") | the files one | depends, or merge |
| DONE U13 | `cli-speaks-on-windows` ("blackout and master are saved into the show") and `show-stop-save-and-crash` ("save writes the show as designed"); both and `cues-edit-fast-and-keep-hand-work` cite `recover.rs 189` | `show-stop-save-and-crash` | delete the bullets elsewhere |
| U14 | Christmas: `christmas-in-the-room` (p1), `looks-for-the-big-days`, `look-advent-door`, `look-tree-that-knows-the-date`, and "Christmas is four generic looks" in `library-says-what-a-tile-needs-and-costs` | all | say in each which surfaces it owns (tree twice: room effect and look) |
| U15 | `draw-thread-stops-copying-scans-and-projects` and `camera-expectation-off-frame-loop` (the first says the second "covers the render beside both, not these") | both | depends; same files |
| U16 | Flash limiter: `made-things-stay-safe`, `roomfx-tesla-arcs-stop-flickering` ("the same one Tesla arcs needs"), `games-family-launcher-hands-and-flashing`, `the-reveal-after-a-scan-is-amazing` ("the flash limit") | one limiter in `made-things-stay-safe` | the other three depend on it (today `made-things` says it *needs* tesla but `depends: []`) |
| DONE U17 | `make-your-own-pet` (p1) and `a-pet-with-a-life-of-its-own` ("after make-your-own-pet", `depends: []`) | both | add depends |
| U18 | `companion-avatar-and-persona-packs` rigs and `face-a-character-copies-you` | both | fine, already cross-named |

---

## 3. Dependencies

Declared graph: no missing ids, no cycles.

**Priority inversions (a p1 or p2 waiting on something lower):**
- DONE `make-your-own-one-door` (p1) -> `wall-apps-a-third-kind` (p2); and p1 `make-remix-any-tile`
  hangs on it. Raise `wall-apps-a-third-kind` to p1 or drop the depends (the door does not need
  the third kind to exist).
- DONE `creature-the-long-one` (p1) -> `creatures-one-mind-roads-and-cover` (p2)
- DONE `light-fade-the-room` (p1) -> `what-the-wall-gives-back` (p2)
- DONE `media-draw-it-and-it-walks` (p1) -> `media-bring-it-to-life` (p2), `media-flick-it-at-the-wall` (p2)
- DONE `one-room-many-eyes` (p1) -> `one-clock-for-all-cameras` (p2)
- DONE `film-it-with-the-phone` (p2) -> `long-films` (p3)
- `the-room-appears-already-mapped` (p1) depends on `ten-surfaces-worth-having` and
  `the-proof-pass` (a long scan chain) while its body says "Build it early on today's finder" and
  "Until then it works with today's finder": drop the depends or split the early version off.
- None depends on a `later` or `blocked` to-do through `depends`; but see weather below.

**Needed in the body, missing from `depends`:**
- Widgets: `widgets-are-easy-to-find-and-set` (p1), `widgets-with-an-ending` (p1),
  `words-on-the-wall-tell-the-truth` (p1), `home-widgets-worth-a-wall`,
  `clocks-with-an-hour-moment`, `music-widgets-that-dance`, `every-alphabet-and-emoji` all say
  "Wait for widgets-drawn-for-the-wall", all `depends: []`. (`widgets-drawn-for-the-wall` itself
  ends "Wait for widgets-drawn-for-the-wall".)
- DONE `media-scribble-on-a-photo-of-the-room`, `media-this-mornings-sun` -> `media-bring-it-to-life`
- `made-things-stay-safe` -> `roomfx-tesla-arcs-stop-flickering` (or the reverse, see U16)
- `make-by-saying-it` -> `copilot-first-use-errors-and-memory`,
  `copilot-model-and-photo-consent-are-true`
- `face-follow-a-face-with-light` ("a 'Follow my face' tile under Wall apps") ->
  `wall-apps-a-third-kind`, `somebody-is-in-the-light`
- DONE `phone-page-is-a-camera` ("the secure-page check in todo/remote-phones-stay-awake-and-talk.md
  **first**") -> `remote-phones-stay-awake-and-talk`
- `sound-things-leave-the-wall` (item 5) and `sound-delay-that-measures-itself` ->
  `hear-anything-the-computer-plays` / each other
- DONE `game-one-fair-clock` -> `tool-one-ball` (or fix the text, C16)
- DONE `game-a-hand-up`, `game-camera-player-joins-at-a-spot` -> `game-join-screen-on-the-wall`
- DONE `screens-stay-between-shows`, `screens-card-for-several` -> `screens-behind-the-picture` (the
  trial that decides the parking they both use)
- DONE `rig-check-people-and-cameras`, `beam-dimming-on-the-real-rig` -> `somebody-is-in-the-light`
- `roomfx-every-effect-gets-the-kit` -> `roomfx-first-seven-hear-the-room`; and the new effects
  (`ten-more-room-effects`, `five-generative-room-effects`, `christmas-in-the-room`, `room-*`) ->
  `roomfx-every-effect-gets-the-kit`; `roomfx-faint-light-does-not-band` (changes the buffer in
  `paint/light.rs` to 16-bit) should come before the kit.
- `the-live-hand` -> `a-show-with-a-story`; `every-surface-knows-its-part` -> `a-show-with-a-story`
- DONE `the-wall-tells-you-where-to-stand`, `one-more-look-only-when-it-helps`,
  `seats-where-you-really-sit` -> `tags-while-you-carry-the-camera`
- `docs-dead-labels-and-the-list-that-excuses-them` -> `coverage-counts-production-code`
- Weather: `widget-rain-on-the-shelf`, `room-effects-read-live-information`,
  `window-light-step-two` use Open-Meteo; `weather-source-licence` is `blocked` on the owner and
  none depends on it.
- Scan area (Needs line names a live id not in `depends`), the ones that matter:
  `proof-light-with-a-code` -> `one-line-for-each-side`; `the-proof-pass` -> `proven-score`/`rim-light`
  are "Gives", fine; `hidden-edges-finished-and-said` -> `corners-from-crossings`,
  `every-edge-says-what-it-is`, `one-line-for-each-side`, `sides-carried-by-their-owner`;
  `honest-error-on-every-reading` -> `one-second-pass`; `honest-error-on-faces-and-sizes` ->
  `planes-with-three-numbers`; `one-solve-for-the-whole-room` -> `planes-that-count-themselves`;
  `a-wall-minus-what-hangs-on-it`, `margins-that-know-why` -> `one-solve-for-the-whole-room`;
  `depth-from-one-scan` (p1) -> `the-phones-focal-length`; `sizes-in-centimetres` ->
  `depth-from-one-scan`; `segmenter-as-a-vote`, `names-a-person-would-use` -> `model-trial`;
  `ten-surfaces-worth-having` -> `surfaces-in-true-perspective`; `scan-shot-list` <->
  `two-brightnesses-for-what-clips` (each needs the other in words: a cycle if both were declared;
  decide the order); `know-what-kind-of-room-it-is` <-> `lenses-remembered` (same);
  `first-outline-by-ring` <-> `segmenter-as-a-vote` (same).

**"Needs" an id that is not on the list** (finished, renamed or never written; the reader cannot
tell which):
- Found nowhere in the repository: `stereo-camera-poses-from-scan`, `game-everybody-in`,
  `controls-hands-and-lamps`, `cue-edits-keep-the-rest-in-time`, `camera-delay-measures-itself`,
  `beam-border-is-not-a-room-edge` (named by `ten-more-room-effects`), `lab-never-locks-itself-out`,
  `game-mode-one-road`, `sentence-with-gaps`, `position-check-stops-flashing-the-room`,
  `camera-off-wins-over-an-open-under-way`, `wall-says-what-and-why`, `proof-sheet`,
  `walkaround-stops-the-harm`, `fx-kit` (`the-reveal-after-a-scan-is-amazing`: "todo/fx-kit").
- Only in `docs/plans` (maybe never done): `one-exposure-for-all-photos` (needed by
  `patterns-that-say-their-number`, `scan-shot-list`, `two-brightnesses-for-what-clips`),
  `scan-planes-fitted-properly`, `one-camera-desk`, `look-before-you-move-the-scene`,
  `scan-again-and-keep-everything`, `scan-finder-first-aid`, `one-honest-camera-light`,
  `camera-proves-it-sees-the-wall`, `ledges-that-lean`, `overhaul-p8-*`.
- Finished (a try-out card or ADR exists) but still written as a need: `read-the-greys`,
  `depth-for-every-reading`, `one-model-of-the-room`, `straight-on-by-the-rooms-own-edges`,
  `direct-light-decides`, `what-the-camera-should-see` (`camera-expectation-off-frame-loop`: "Best
  done in the same change as" it), `phone-films-just-work`, `missed-pictures-counted`,
  `remote-taps-land-and-say-so`, `remote-knows-each-phone`, `site-landing-plain-language`,
  `cut-outs-sharp-as-the-projector`. Harmless, but reword to "(done)".
- **Do:** one pass that marks each as done / renamed to X / to be written; the first group blocks
  whoever takes the to-do.

---

## 4. Stale

- `aim-a-camera-by-the-wall` (p1, open): built, by the look of the code:
  `crates/lumap-session/src/sighting_aim.rs`, `crates/lumap-vision/src/sighting/aim.rs`,
  `aim_tests.rs`. `lints-and-splits-mean-something` says the same ("look built: audit and close", also for
  `crate-licences-ship-with-lumap`). Do: audit against its done-list and close.
- `hear-anything-the-computer-plays`: asks for "new live_input/system_sound.rs"; it exists:
  `crates/lumap-sources/src/live_input/system_sound.rs:4` "//! using WASAPI loopback
  (`IAudioClient` + `IAudioCaptureClient`)". Do: reword to what is left.
- `remote-sofa-page`, `remote-wall-in-your-hand`, `remote-code-on-the-wall`: written before
  `remote-home.js`, `remote-wall.js` and the wall code (C22, U9, U10).
- `scan-bench`: its note says "the first third is built (lumap-vision scan_bench, cargo xtask
  scan-bench)"; `xtask/src/main.rs:641 "scan-bench" =>`. `model-trial`, `proven-score` say "Needs
  scan-bench: nothing"; fine, but split the built third off the to-do's body.
- `light-gallery-night`, `room-effects-read-live-information`, `tool-last-line-you-can-read` name
  `suggest_text_bands`: no such function in `crates` (grep finds nothing);
  `crates/lumap-session/src/scan/text_bands.rs` has `find` (line 90) and `on_surface` (148).
- DONE `docs-developers-area`, `docs-looks-gallery`, `docs-first-show-tutorial` list `site/docs.html`
  in `files:`; CLAUDE.md: it is generated, "change the Markdown, never that HTML".
  `docs-developers-area` describes a hand-written nine-section page.
- `docs-first-show-tutorial` writes "store this look as a cue", "one projector per display", "Wall
  Sim": `docs-dead-labels-and-the-list-that-excuses-them` lists the first two as dead labels (now "Keep this look as a new
  cue").
- DONE `camera-expectation-off-frame-loop`, `room-view-drawn-by-shader`: "Split from
  overhaul-p8-linear-gpu-render-graph", an id only `docs/plans` knows.
- `sony-hid-rig-check-and-saved-clip-osc`: nothing about a saved-clip OSC in the body; title stale.
- DONE `wire-or-remove-what-nothing-reads` says `caught_shadow` is unused
  (`crates/lumap-session/src/room/shadows.rs:49`) while `room-caught-shadow-hold-still-ring` and
  `room-keep-your-shadow` build on it: do not remove.
- **Work that exists only on the owner's PC** ("local branch refs/heads/todo/... not pushed, not in
  PR 65", several "never compiled or tested"), all still `open` with nothing in `status` to stop a
  second agent starting from scratch: `christmas-in-the-room`, `game-join-screen-on-the-wall`,
  `hands-no-false-signs-in-a-full-room`, `look-sing-to-the-door`, `looks-for-the-big-days`,
  `make-your-own-pet`, `media-opens-in-its-true-colours`, `planes-that-count-themselves`,
  `room-a-second-ago`, `room-comes-apart`, `room-keep-your-shadow`, `room-steer-the-river`,
  `room-stillness-grows`, `scan-bench`, `ten-more-room-effects`,
  `test-patterns-answer-one-question`, `the-dome-never-whites-out-the-wall`,
  `the-finder-sees-every-face`, `the-lights-are-real-lamps`,
  `the-reveal-after-a-scan-is-amazing`, `widgets-drawn-for-the-wall` (21; 16 are p1).
  **This is the largest practical risk on the list.** Do: push those branches, or set these to
  `blocked` with "work on the owner's PC" as the first line.
- The seven widget to-dos point to "library-audit-widgets-2026-12-21.md in the session notes" for
  their numbers and file:line: that file is not in the repository.

---

## 5. Against the standing rules

- DONE **One accent plus live:** `camera-checked-from-the-show`: "only as a small amber dot" (a third
  colour). The rule is already broken in code: `crates/lumap-app/src/theme.rs:180 WARNING`, `:182
  DANGER`, `:186 INFO`; `danger-looks-like-danger-and-one-live-colour` asks the owner. Also
  `widgets-are-easy-to-find-and-set`: "a colour of its own for each kind" (listed as a fault or a
  want? unclear; reword). Do: D8, then fix CLAUDE.md or the code.
- **No unsafe:** `companion-real-ears`: a helper crate `lumap-ears` with sherpa-onnx "so the main
  program keeps its no-unsafe rule". CLAUDE.md: "`#![forbid(unsafe_code)]` everywhere". Owner D9.
- **Parameter address for live values:** `dark-parts-you-can-see` adds `floor` and gamma to an
  output with no address named (`files:` has no `params.rs`); `hide-the-walls-own-pattern` does it
  right (`/output/<id>/wall_pattern`). `tool-one-ball`'s `Sound delay` and
  `sound-delay-that-measures-itself`'s two numbers are preferences: say that they are not live
  values. `lints-and-splits-mean-something`: "22 features live under string keys in Project::extra, outside
  validate and migrate".
- DONE **Layering:** `camera-ir-night-vision-detection-and-role` puts `is_monochrome_ir_frame` (pixel
  analysis) in `lumap-core/project/camera_slot.rs`; vision belongs in `lumap-vision`.
- **1000-line limit:** to-dos add to files already at the edge: `web/mod.rs` (1000, several
  security/lab to-dos), `ambient_presence.rs` (999), `listen.rs` (999), `mixer.rs` (995),
  `pet.rs`. Each should say "split first".
- **Platform code in three places:** `screens-friends-phone` (Windows settings/Miracast) and
  `night-defaults-dim-and-wind-down-ends` (HKCU Run key) name `os.rs`/`startup.rs`: fine.
  `hear-anything-the-computer-plays` (WASAPI) is in `live_input`: fine. Nothing found that breaks it.
- **Safety, flashing:** C25. `show-lyric-and-word-hit-markers` ("Flash accent", "punch blackout")
  states no limit; `games-family-launcher-hands-and-flashing` finds none in games today. Both
  should depend on `made-things-stay-safe`.
- **Safety, eyes:** C1 to C3. `follow-ups-found-in-the-december-audits`: "Eye-safe beam dimming is off during a party" is a
  safety item hidden in a 31-line bundle: split out at p1.
- **Privacy / recording:** C22, C23; `camera-says-the-truth-about-recording`: "'Nothing is
  recorded.' ... is shown during a scan that writes camera.png". `osc-on-the-network-asks-who`:
  any device "can ... start a camera recording". `copilot-model-and-photo-consent-are-true` (the
  lab "can tick allow_camera_view itself"). All are to-dos that fix a breach; none proposes one
  except `remote-sofa-page`'s `record`.
- DONE **Security item hidden under p3:** `osc-feedback-not-to-itself` (control p3): "/api/hook/<id>
  skips the token and an empty hook secret matches anything (web/mod.rs 337, smart_home.rs
  177-180): refuse an empty secret". Do: move the sentence to
  `secrets-leave-the-show-file-and-the-rules-panel` (p1).
- **Names of others' products:** `looks-walls-doors-and-windows` "Tetris (check the trademarked
  name)"; `app-endless-canvas` quotes "Tony Stark" (in the brief only; keep it off the screen).
- **Generated files:** `site/docs.html` in `files:` (section 4).

---

## 6. Too big for one change, or no "done looks like" (ids only)

**Bundles to split:** `follow-ups-found-in-the-december-audits`, `osc-blackout-first-and-says-no`,
`music-mute-volume-and-songs-that-moved`, `recording-says-where-and-why`,
`recorder-leftovers-are-its-own`, `show-stop-save-and-crash`, `remote-links-that-do-not-bite`,
`danger-looks-like-danger-and-one-live-colour`, `cli-speaks-on-windows`,
`send-a-show-with-its-media`, `installer-double-click-and-running-show`, `after-first-light-tomorrow`,
`first-light-one-display-and-going-back`, `editor-what-a-mapper-expects`, `cues-edit-fast-and-keep-hand-work`,
`newcomer-reaches-first-light`, `docs-dead-labels-and-the-list-that-excuses-them`,
`copilot-first-use-errors-and-memory`, `copilot-model-and-photo-consent-are-true`,
`lab-pause-really-pauses-and-mcp-keys-stay`, `make-the-show-gives-back-what-it-took`,
`wire-or-remove-what-nothing-reads`, `lints-and-splits-mean-something`, `release-needs-a-person`,
`rooms-each-room-keeps-its-own`, `osc-on-the-network-asks-who`,
`secrets-leave-the-show-file-and-the-rules-panel`, `night-defaults-dim-and-wind-down-ends`,
`night-a-restart-does-not-wake-the-room`, `games-family-launcher-hands-and-flashing`,
`games-pause-restart-and-blackout`, `draw-thread-stops-copying-scans-and-projects`,
`slow-looks-are-said-and-eased`, `library-a-tile-does-what-you-expect`,
`library-says-what-a-tile-needs-and-costs`, `projector-moved-seen-without-white`,
`roomfx-the-rest-to-4-7` (says so itself), `one-room-many-eyes` (says so itself),
`ten-more-room-effects`, `five-generative-room-effects`, `make-your-own-pet`,
`make-your-own-one-door`, `mask-make-your-own`, `make-from-blocks`, `app-endless-canvas`,
`app-kit-for-developers` (the last two carry a "Split when taken" list: good, but then they are
five tasks), `companion-set-up-for-anyone`, `companion-developer-kit-is-complete`,
`the-room-appears-already-mapped`, `scan-bench`.

**No done-looks-like, or too thin to start:** `ten-more-room-effects` (names no effect),
`christmas-in-the-room`, `widgets-are-easy-to-find-and-set`, `widgets-with-an-ending`,
`words-on-the-wall-tell-the-truth`, `home-widgets-worth-a-wall`, `clocks-with-an-hour-moment`,
`music-widgets-that-dance`, `hidden-strip-lights-under-anything`, `the-3d-pieces-are-alive`,
`somebodys-in-there-follows-the-door`, `somebodys-in-there-sound-and-hinge`,
`room-caught-shadow-hold-still-ring`, `room-words-as-smoke`, `room-everyone-leaves-a-heartbeat`,
`looks-short-text`, `looks-use-timed-and-relief`, `media-hold-it-up`,
`scan-says-if-it-is-good-enough`, `the-finder-sees-every-face`,
`docs-wifi-cameras-guide-and-terms` ("Once the Wi-Fi camera UI and backend land": no to-do named),
`sony-hid-rig-check-and-saved-clip-osc`. (97 files have no "Done" wording at all; these are the
ones that also have under about 900 bytes of body or are p1.)

**Done criteria only the owner can meet** (a film "rated 4.7 or better", "someone asks what colour
it was before"): all `roomfx-*`, `app-endless-canvas`, `light-try-a-paint`, most `look-*`. Fine as
try-out cards; say so in each as `app-endless-canvas` now does.

---

## 7. Naming

| Concept | Names in use (to-do) | Suggest |
|---|---|---|
| Beam dimming | "Eye-safe Beam Dimming" (`camera-ir-night-vision-detection-and-role`, `vision-ir-dark-room-presence-and-hands`), "Light goes low on whoever stands in the beam" (`somebody-is-in-the-light`), "head guard" (`shadow-tricks-keep-out-of-faces`), "eye patches" (`face-*`, `made-things-stay-safe`) | one feature name without "safe"; "eye patches" only for followed faces |
| Simulated wall | "Wall Sim" (`keys-that-act-in-a-live-show`, `docs-first-show-tutorial`), "Practice wall (Wall Sim)" (`one-word-for-one-thing`), "Practice Wall", "Creator Preview" (`creator-offline-room-preview-simulator`) | Practice wall |
| Blackout | "Blackout / End blackout" (`one-word-for-one-thing`), "Panic blackout" (`the-live-hand`, `docs-rewrite-perform-pages`), "Black" (quiet-screen top bar), "*Wall off*" (`remote-sofa-page`), "Black, music on" | Blackout |
| The AI | "Co-Pilot" (`copilot-*`, `make-by-saying-it`), "Assistant" (`one-word-for-one-thing`), "Claude" (lab pill), "companion"; areas `ai`, `assistant`, `companion`, `lab` | owner picks (D10) |
| Surface parts | stage/star/chorus/line/spark/reading place/keep dark vs canvas/reading/accent/ledge/keep dark (C14) | first set |
| Trust of a surface | Sure / Check this / Guess (`the-room-appears-already-mapped`), proven / the rest (`proven-score`), `score` (`make-my-room-a-show`), "unsure" overlay (`honest-error-on-every-reading`), "It says it was made by" (apps) | Sure / Check this / Guess on screen; "proven" inside |
| Mood | Calm/Lively/Wild (`a-show-with-a-story`), Calm/Useful/Playful (`room-designs-itself`), Calmer/Bigger (`the-live-hand`), `"mood": "calm"` (`make-my-room-a-show`) | one list, or say they are two questions |
| Room | a saved mapping; a `Room {id,name}`; the phone's Room link/tab; Room Mode (C15) | decide before the schema field |
| User's own things | 'Mine', 'Yours and recent', 'In this show', "your pets" | one shelf name |
| Making | "Make your own" (door), "Change this", "Keep as mine", "Make unique" (files, today), "Remix", "Make your pet", "Make your own game/app" | fine; retire "Make unique" |
| Lighter mode | 'Lighter' (perf, library), 'Fewer, cheaper' (`make-from-blocks`), "softened" (`made-things-stay-safe`) | Lighter for speed, softened for safety |
| Hold to confirm | 0.6 s (`things-that-answer-people`), 0.8 s / 1.5 s (`hold-here-touch-here`), fist 1 s, two hands 0.3 s (`app-endless-canvas`), go guard 0.3 s (`blackout-always-works`) | one table of holds |
| Third kind | "Wall apps (owner may rename)" used as settled in 8 to-dos | settle before any ships |
| Areas | `record` (7) / `recording` (1); `audio` (2) / `music`; `looks` / `library` / `media` (looks to-dos in all three); `rig` / `camera`; `midi-map-by-touching` is in `remote` | merge the pairs |

**Ids or titles that do not say what they are:** `the-live-hand`, `one-line-for-each-side`,
`a-step-is-placed-by-its-shares`, `rim-light`, `object-tree`, `light-layers`,
`creatures-one-mind-roads-and-cover`, `tool-one-ball`, `the-3d-pieces-are-alive`,
`after-first-light-tomorrow`, `follow-ups-found-in-the-december-audits`, `lints-and-splits-mean-something`,
`overhaul-p9-ci`, `sony-hid-rig-check-and-saved-clip-osc` (title promises what the body lacks),
`somebodys-in-there-*`, `a-quick-pair-of-eyes`.

**Text damaged by an id substitution** (a number was replaced by an id, or left behind):
`shadow-is-a-second-eye` "a quick camera at least `look-before-you-move-the-scene` m to the side";
`one-room-many-eyes` "(the worker split of `one-camera-desk` and `one-camera-desk`)";
`one-line-for-each-side` "better with `one-clean-photo-in-true-light`, `every-edge-says-what-it-is`
and `one-clean-photo-in-true-light`"; `lenses-remembered` "rungs `depth-for-every-reading` and
`know-what-kind-of-room-it-is`"; `scan-shot-list` "item `two-brightnesses-for-what-clips` of
`todo/scan-sets-up-several-projectors.md`"; `make-your-own-one-door` "Part of one ladder
(make-your-own-one-door)"; bare numbers: `a-colour-for-everyone` "Needs: 1",
`things-that-answer-people` "Needs: 1 and 2", `shadow-tricks-keep-out-of-faces` "Head guard as in 4",
`game-lamp-games` "Needs: C merged", `small-parts-by-rule` "`first-outline-by-ring`, 7",
`one-more-look-only-when-it-helps` "that pass becomes 8", `companion-voice-of-its-own` "Order to build. 1, 9 and 6",
`quiet-screen-until-you-ask` "Order: 1, 2 and 4 first", `sound-of-the-room-in-the-film` "Order: 3, 2, then 1",
`phone-page-is-a-camera` "so 1 is still needed". Do: reword each from its plan in `docs/plans`.

---

## 8. Decisions only the owner can make

| # | Decision | Blocked or bent by it |
|---|---|---|
| DONE D1 | May the projector light a face on purpose (with eye patches), and what does the wall do when the camera that guards people is lost (8 %, 30 %, black)? | `somebody-is-in-the-light`, `beam-dimming-on-the-real-rig`, `shadow-tricks-keep-out-of-faces`, `face-follow-a-face-with-light` and the 7 `face-*`/mask to-dos, `rig-check-people-and-cameras` |
| DONE D2 | Who may start a recording: keys, phone, hands, OSC, the AI? ("shows are not recorded unless they ask") | `keys-that-act-in-a-live-show`, `remote-sofa-page`, `recorder-leftovers-are-its-own`, `hands-off-switch-while-live`, `osc-on-the-network-asks-who`, `keep-the-last-minute`, `room-scale-sixty-second-hook`, `docs-motion-clips`, `promo-videos`, `a-show-made-to-be-filmed` |
| DONE D3 | Live keys: what M and R do; does Blackout silence the music | `keys-that-act-in-a-live-show`, `music-mute-volume-and-songs-that-moved`, `show-lyric-and-word-hit-markers`, `the-live-hand`, `games-pause-restart-and-blackout`, `docs-rewrite-perform-pages` |
| D4 | Licence of the painted scene art (`assets/scenes/SOURCES.md`): keep and animate, or redraw in code | `looks-scenes-that-live`, `scenes-drawn-the-odyssey-eight`, `scenes-drawn-the-story-six`, `bundled-tools-provenance` |
| DONE D5 | The next version number, and whether unreleased work stays on the 0.16 page | the footer of about 319 to-dos, `docs-dead-labels-and-the-list-that-excuses-them`, `lints-and-splits-mean-something`, `release-needs-a-person` |
| DONE D6 | The wall after a crash or a lost projector: black, frozen or a holding look; ask or resume live | `lost-device-on-the-real-rig`, `show-stop-save-and-crash`, `cues-edit-fast-and-keep-hand-work` |
| DONE D7 | Does the 3-flashes limit bind built-in looks and the strobe, and may a venue lift it | `made-things-stay-safe`, `roomfx-tesla-arcs-stop-flickering`, `games-family-launcher-hands-and-flashing`, `show-lyric-and-word-hit-markers`, `docs-rewrite-design-pages`, `make-with-a-shader-file` |
| DONE D8 | Colours: is "Signal plus live, never a third" still the rule (the theme has warning, danger, info) | `danger-looks-like-danger-and-one-live-colour`, `camera-checked-from-the-show`, `widgets-are-easy-to-find-and-set`, CLAUDE.md |
| D9 | May a helper program outside the no-unsafe rule ship (speech, vision networks); which networks | `companion-real-ears`, `model-trial`, `segmenter-as-a-vote`, `names-a-person-would-use`, `somebody-not-something`, `face-follow-a-face-with-light` |
| DONE D10 | Names: "Wall apps"; Co-Pilot / Assistant / companion; "Room" | `wall-apps-a-third-kind` and the 4 `app-*`, `make-your-own-one-door`, `one-word-for-one-thing`, `rooms-each-room-keeps-its-own`, all docs rewrites |
| D11 | Weather source (Open-Meteo is non-commercial) | `weather-source-licence` (blocked), `widget-rain-on-the-shelf`, `room-effects-read-live-information`, `window-light-step-two`, `words-on-the-wall-tell-the-truth` |
| DONE D12 | Is a program holding a Room token a person (may it end "Friends are here", approve an ask, say yes) | `friends-are-here-cannot-be-ended-by-a-program`, `companion-view-waits-for-a-person`, `spoken-yes-answers-only-a-spoken-ask`, `guest-phone-sees-companion-answers`, `a-sent-shows-widget-files-ask-first` |
| D13 | The 21 to-dos whose work sits unpushed on the owner's PC: push, or mark blocked | section 4 list |
| DONE D14 | Linear light by default; Kinect wire or say not yet; Python runtime keep or remove; code signing; updater host; site reading theme | `linear-light-by-default` (later), `hide-the-walls-own-pattern`, `kinect-decide-wire-or-say-not-yet`, `wire-or-remove-what-nothing-reads`, `bundled-tools-provenance`, `site-says-how-to-get-past-smartscreen`, `update-download-size-and-host` (later; `osc-on-the-network-asks-who` says reopen), `docs-site-light-reading-theme`, `crate-licences-ship-with-lumap` |

---

## Counts

- Contradictions: 26 numbered (C1 to C26) plus 12 smaller under C27 = 38
- Duplicates and overlaps: 18
- Dependencies: 7 priority inversions; about 45 needed-but-undeclared (3 would be cycles if
  declared); 15 "Needs" ids found nowhere, about 11 only in plans, 12 finished but still written as
  needs; 0 missing in `depends`; 0 declared cycles
- Stale: 12 findings, plus 21 to-dos whose work is on an unpushed branch
- Against standing rules: 11
- Too big: 50; too thin: 22
- Naming: 14 rows; 16 unclear ids; 17 damaged sentences
- Owner decisions: 14

Not checked: `cargo` anything; whether the "built" to-dos pass their own done-lists; scan and
library effect pitches against each other one by one (see the top).
