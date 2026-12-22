---
id: game-kit-carries-depth-and-photo
title: The game kit can carry a depth picture and the room's photo
status: open
priority: 3
area: game
files: [crates/lumap-session/src/stage_kit/mod.rs]
depends: []
added: 2026-12-22
---
For TouchDesigner, Unity and Godot: a depth picture from the scan, and the room photo only after a yes, because it shows somebody's home. Off by default.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**What is wanted, in full:** the Complete Game Kit (the folder lumap writes for somebody making their own game or visuals) can also hold two pictures made from the scan: a depth picture, so an engine can let things pass behind the real shelf, and the room's photo, so the maker sees the room while building. Both are off until asked for. The photo shows somebody's home, so it is asked about each time.

**Where it lives:** `write_game_kit` and `write_stage_files` in crates/lumap-session/src/stage_kit/mod.rs, the packs in stage_kit/packs.rs, and the dialog in crates/lumap-app/src/editor/panels/steps/game_kit.rs (`KIT_TITLE` "Complete Game Kit", tick boxes `KIT_BAKED`, `KIT_GODOT`, `KIT_TOUCHDESIGNER` and so on, `KIT_EXPORT` "Choose a folder and export the kit"). The scan's photo and relief come from `ScanData` (crates/lumap-session/src/scan/data.rs). The format a kit promises is in docs/developers/game-kit.md.

**UI/UX:**
- Where: Interactive workspace, Game card, "For game developers", `Export Complete Game Kit...`. Two new tick boxes under the engines, both unticked every time the dialog opens:
  - "A depth picture of the room" with the hint "Grey shows how far each thing stands out from the wall. From the last scan."
  - "The photo of the room" with the hint "This is a picture of your room. Anyone you give the kit to can see it."
- Ticking the photo and pressing export asks once more: "Put the photo of your room in the kit?" with **Put it in** and **Leave it out**. No is the default key.
- No scan: both boxes are greyed and say "Scan the room first". A scan with no depth: the depth box says "This scan has no depth. Scan from a second place to get it." (use the reason `Room3d::says` gives).
- After export the line that names the folder also says what went in: "with the depth picture", "with the room's photo".
- Both boxes have spoken names and are reached with Tab. Nothing here touches the wall or a live show.
- The phone remote and guests never get these files.

**Done looks like:** a test through `write_game_kit` with a made scan finds `depth.png` (16-bit grey, the size in stage.json) and `room.jpg` only when asked for, and neither by default; a UI test ticks the photo, sees the question, answers no and finds no photo in the folder; docs/developers/game-kit.md says what the grey means (which end is near), its size and that the photo is opt-in; CHANGELOG.md has a line. A reviewer who did not write it reads the change, because it writes a person's room to a folder.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, lane-next): Written and read on a branch of the fourth crew (w4/game-kit-carries-depth-and-photo, in the backup branch), then built by the lane and SENT BACK: ui_tests::game_tests::the_photo_of_the_room_is_asked_about_and_no_leaves_it_out_of_the_kit fails at its first check, the photo is not in the kit after a yes. One test needed egui_kittest's NodeT trait in scope. A builder starts from that test.
