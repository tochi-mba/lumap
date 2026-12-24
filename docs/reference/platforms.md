---
updated: 2026-12-15
related: [requirements.md]
---
# Platforms

What lumap does on each platform, generated from `docs/platforms.json` by `cargo xtask platforms`; CI fails when this file is stale. A *supported* cell names the test or file that proves it; *planned* is on the way; *n/a* does not apply there.

Totals: windows: 43 supported, macos: 27 supported, linux: 27 supported.

| Capability | Windows | macOS | Linux | Proof |
|---|---|---|---|---|
| Outputs: one borderless window per projector, placed on a monitor | supported | supported | supported | `output_inspector_places_and_opens_windows` |
| Corner-pin homographies and bicubic Bezier meshes | supported | supported | supported | `gpu_matches_software_oracle` |
| Edge blending in linear light, blend suggestion | supported | supported | supported | `gpu_matches_software_oracle` |
| Calibration overlays (grid, crosshair, bars, grey steps, blend check) | supported | supported | supported | `gpu_matches_software_oracle` |
| PNG and JPEG sources | supported | supported | supported | `image_round_trip_and_errors` |
| Video through ffmpeg (bundled on Windows; PATH elsewhere) | supported | supported | supported | `ffmpeg_is_found_in_the_setting_then_beside_the_exe_then_on_the_path` |
| Image sequences and GIFs | supported | supported | supported | `folder_and_gif_sources` |
| Animated generators, curated architectural scenes, and view-independent optical illusions | supported | supported | supported | `every_generator_is_deterministic_and_consistent` |
| Built-in looks and live widgets from Design's Library | supported | supported | supported | `applying_a_look_points_the_surface_at_it_and_is_idempotent` |
| Live input from Spout senders | supported | n/a | n/a | `lifecycle` |
| Live input from Syphon servers | n/a | planned | n/a | `` |
| Webcam capture and Camera live input | supported | supported | supported | `crates/lumap-sources/src/live_input/camera` |
| A webcam's focus and exposure held during a scan and put back after it | supported | planned | planned | `a_scan_sets_the_camera_and_hands_it_back_when_it_is_done` |
| Show a window or a display live on a surface (gfxcapture) | supported | planned | planned | `crates/lumap-sources/src/live_input/screens` |
| Action camera Wi-Fi adapter advisor and netsh join without dropping the main camera | supported | planned | planned | `advisor_picks_spare_adapter_and_refuses_main_camera_adapter` |
| Structured-light room scan and measured projector overlap | supported | supported | supported | `crates/lumap-session/src/scan` |
| Wall photo, automatic surfaces and object picker | supported | supported | supported | `crates/lumap-vision/src/find` |
| Camera drift check and one-click projector re-alignment | supported | supported | supported | `the_camera_line_appears_with_a_scan_and_follows_the_drift_check` |
| Recording the show through the camera (ffmpeg, with the show's music) | supported | supported | supported | `the_show_step_records_through_the_camera_and_says_how_it_went` |
| OSC control and feedback | supported | supported | supported | `osc_patches_apply_live` |
| MIDI learn and control | supported | supported | supported | `control_section_learns_midi_and_runs_feedback_and_remote` |
| Phone remote over HTTP with a QR code | supported | supported | supported | `control_section_learns_midi_and_runs_feedback_and_remote` |
| Cues with crossfades | supported | supported | supported | `cue_cards_store_go_update_rename_reorder_and_delete` |
| Locked show mode, autosave, crash recovery | supported | supported | supported | `show_mode_locks_edits_and_double_escape_exits` |
| Render-loop watchdog that relaunches the show | supported | supported | supported | `crates/lumap-session/src/watchdog.rs` |
| A projector found again as itself after a restart or on another connection, whatever number its display has | supported | planned | planned | `a_projector_keeps_its_own_display_when_the_names_move` |
| Start with the computer, live: the ambient scene up, projectors on their displays, never waiting for the camera (the Run key on Windows) | supported | planned | planned | `starting_with_the_computer_goes_live_with_the_ambient_scene_and_never_waits_for_the_camera` |
| Projector settings changed live (soft edges, colour) saved to the show by themselves | supported | supported | supported | `a_soft_edge_set_live_is_in_the_show_file_once_it_settles` |
| Displays held on while a projector window is open | supported | supported | planned | `holding_runs_the_helper_until_it_is_let_go` |
| Headless render, validate, migrate, new | supported | supported | supported | `render_uses_the_gpu_when_one_is_available` |
| GPU backend (DirectX 12 / Metal / Vulkan) | supported | supported | supported | `windows_prefers_dx12_unless_the_environment_says_otherwise` |
| Installer (Inno Setup / .dmg / package) | supported | planned | planned | `installer/smoke-test.ps1` |
| Open .lumap.toml projects from the file manager | supported | planned | planned | `installer/smoke-test.ps1` |
| The lumap command on the PATH | supported | planned | planned | `installer/smoke-test.ps1` |
| In-app updates from GitHub Releases | supported | planned | planned | `notify_mode_checks_offers_downloads_on_request_and_installs_on_request` |
| Ambient scene between shows; its clock shows local time (the offset is asked of PowerShell on Windows, of date elsewhere) | supported | supported | supported | `this_system_says_its_offset` |
| Device status panel: the computer's battery and Wi-Fi and the linked phone's battery, read live | supported | planned | planned | `only_windows_reads_device_status_and_elsewhere_it_is_unknown` |
| Now Playing panel: active media track, album art, spectrum visualizer, and speaker volume read live | supported | planned | planned | `windows_media_reader_matches_os_capabilities` |
| React to any music this computer plays: live system audio in bands with its beat (WASAPI loopback on Windows) | supported | planned | planned | `tracks_beats_within_35ms_across_90_128_174_bpm_and_stop_start` |
| Sing to the door: the note sung in the room, heard through the microphone (WASAPI on Windows) | supported | planned | planned | `every_voice_is_heard_as_its_own_note_soon_and_without_flicker` |
| Notifications banner: the computer's own notifications scroll across the wall as they arrive | supported | planned | planned | `only_windows_has_a_reader_and_it_ends_with_lumap` |
| Paste a picture or files copied in another program onto a surface | supported | planned | planned | `what_the_reader_prints_is_files_a_picture_or_nothing` |
| System HUD widget: processor, memory and disk load read live (graphics too on Windows and macOS; on macOS the disk is its throughput) | supported | supported | supported | `crates/lumap-sources/src/live_input/telemetry.rs` |
| System HUD temperature: the warmest thermal zone, read without administrator rights | supported | n/a | supported | `the_windows_line_reads_into_percentages_and_unknowns` |
| Built and tested on every push | supported | supported | supported | `.github/workflows/ci.yml` |
