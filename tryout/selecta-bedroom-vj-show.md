---
id: selecta-bedroom-vj-show
title: The Selecta Room 5-Act bedroom projection-mapped VJ showcase
status: untested
priority: 2
area: show
gear: [projector, stereo-or-surround]
session: dark-room-projector
todos: []
added: 2026-12-18
last_tested: ""
---

Takes about 50 minutes: the whole mix, start to finish. The show has a strobe in Act 5: do not
run it for anybody who must not see flashing light. Do not look into the projector's lens.

This show is the owner's own: its files are on the bedroom computer, not in lumap's repository.
If the folder is missing, skip this sheet (`python scripts/tryout.py skip selecta-bedroom-vj-show`).

## Setup

- Connect the bedroom projector at 1920x1080 and stereo/surround audio in a darkened room matching the saved `bedroom-desk` mapping.
- Open `%USERPROFILE%\Documents\lumap-shows\selecta-showcase\selecta-showcase.lumap.toml` in lumap (or run `lumap show %USERPROFILE%\Documents\lumap-shows\selecta-showcase\selecta-showcase.lumap.toml`).
- Check the output pill at the top right says `Wall: on`, and the projector's number when you
  hover it, before you press **GO**. If it says `Wall: off`, press it and choose *Show on wall*.
- Nothing in the room moved since the `bedroom-desk` mapping was made. If the pictures sit
  beside their walls, press **It looks wrong** first.

## Steps to try

1. In **Perform** press **GO** on the opening `ready` cue. *See and hear:* the Selecta continuous master mix (`selecta_master_mix.flac`) and all 12 bedroom architectural surfaces start together.
2. Watch Act 1 (`Let Me Be Your Fantasy` -> `XTC`) across `counter_ledge` (glowing synth keys launching beams up `ledge_backsplash`), `left_wall`, `door_upper`, `hall_portal`, `right_wall` (electric arc leaping out of the light switch to the door handle), and `desk_lamp_accent` (BPM vinyl platter).
3. Follow the `vinyl_brake` bridge (vinyl platter decelerating/reversing to a glowing ember, followed by golden door-crack light spill around `door_outer`) into Act 2 (`Pray For Me` -> `Forgiveness`), watching the dynamic Nigerian flag architectural trio dissolve into the backlit Asake crest, molten kintsugi gold, and live transient-driven talking-drums sitting on `counter_ledge`.
4. Watch Bridge 2 (`LUNCH` halftone borders + ledge-sitting character) into Act 3 (`Shivers` -> `The Viper`), checking arch icicles shattering onto the ledge, left-to-right `delay_throw` echo ping-pong, and the emerald 3D Viper emerging inside `hall_portal` without spilling onto the doorframe.
5. Watch Bridge 3 (`Sweetest Pie`) into Act 4 (`Honey Bee` -> `This Time Baby`), verifying bees crossing from wall to door to wall, the 3D chrome mirrorball descending from `arch_header` into `door_upper`, and twin disco divas singing call-and-response across `left_wall` and `right_wall`.
6. Follow the `tempo_ramp` bridge into Act 5 (`Love Me Again` -> `Party Rock Anthem`), checking the cracking neon heart, Blender 3D subwoofer speaker cones pumping inside `door_upper` and `door_lower`, the LED-visor Shuffle-Bot shuffling across `counter_ledge`, the 5-Act strobe callback, and final blackout fade.

## What good looks like

- Every projected quad stays crisp inside its perspective-fitted architectural surface (`left_wall`, `ledge_backsplash`, `counter_ledge`, `door_outer`, `door_upper`, `door_lower`, `arch_header`, `hall_portal`, `hall_left`, `hall_right`, `right_wall`, `desk_lamp_accent`) with true `#000000` black between panels and accurate anchor alignment around the light switch and door handle.
- Scene transitions, kinetic wordplay, percussion-triggered talking drums, and miming character mouth shapes stay locked to the Selecta master mix beats, vocal syllables, and seam handoffs through all five Acts.
- Playback holds smooth frame pacing with zero audio drift or decoder hitches across cue changes.

## What a fail looks like, and what to note

- A picture that spills off its wall, a grey haze between panels, a cut that lands off the beat,
  or sound that runs away from the picture.
- Note: the act and the time in the mix (the *Music* card shows it), a short film with sound, the
  status line, and the newest log in `%LOCALAPPDATA%\lumap\logs` (`lumap logs why` says what
  was slow).

## Edge cases to poke

- Pause and resume the show mid-Act or jump directly to a later Act cue (`cue_10_solo_496`, `cue_16_solo_1614`, `cue_22_solo_2398`) and verify clean cue opacity interpolation.
- Toggle **Mix in linear light** on the `wall` output and inspect `screen`/`add` layer blends on the door panels and hallway portal.
- Drop `/show/master` to `0.5` during the Act 5 finale to verify pale surfaces (`door_upper`, `left_wall`) dim cleanly without clipping.
- Press **Blackout** (`B`) in the middle of the Act 5 strobe: the wall is black at once.

## Back to normal

- Let the final fade finish, or press **Blackout**. Set `/show/master` (the **Master** fader)
  back to full and untick **Mix in linear light** if you ticked it. Close the show without
  saving.

## Where this stands

- This sheet names no to-do. It is a show to watch, not a feature: everything it uses is in
  the app.
