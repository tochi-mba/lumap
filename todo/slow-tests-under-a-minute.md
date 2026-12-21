---
id: slow-tests-under-a-minute
title: No test takes over a minute, so CI finishes in 25 minutes
status: open
priority: 2
area: ci
files: [.config/nextest.toml]
depends: []
added: 2026-12-21
---
On 2026-12-21 Windows and coverage ran past their 45 minutes (4829 tests; the limit is 75 now). About 14 minutes is building and the rest is running. The slowest on Windows, in seconds: live_every_lab_action_is_refused_or_let_through (197), a_camera_turned_away_is_never_told (175), cool_wall_shows_the_heat_under_player_one (171), the_scan_folder_is_written_only_with_the_show_file (135), a_spare_pad_that_is_only_on (113), live_space_b_a_m_r (96), the_play_banner_pauses (94), the_glow_on_the_wall_goes (93), twenty_clean_studio_runs (71). Find what each spends its time on (drawing full pictures, waiting on a clock, planting the same scan again) and give it a smaller picture, a fake clock or a shared fixture, without testing less. Then consider splitting the run in two with nextest's partitions.

## Docs & ADRs to update

None.
