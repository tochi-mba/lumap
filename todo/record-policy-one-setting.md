---
id: record-policy-one-setting
title: Recording policy as one setting: off, every live show, playlist opt-in
status: open
priority: 3
area: record
files: []
depends: []
added: 2026-12-14
---
Left over from overhaul-p7-multicam-record-card-pull. When a show is recorded on its own is decided in three places today: Settings.record_shows (lumap-session settings.rs, 'Record every show' on the recording card in panels/steps/record.rs and in the Settings dialog, and the go-live check's line), and each playlist entry's 'Record this show' (editor/playlist.rs, panels/steps/playlist.rs), which records whatever record_shows says while every other show under a playlist is never recorded. Replace record_shows with one RecordPolicy { Off, EveryLiveShow, PlaylistOptIn } setting (serde: read an old record_shows = true as EveryLiveShow), shown as one combo box on the card and in Settings; tick_record in editor/record/app.rs and the playlist's LoadAndPlay follow it. Done: the policy decides in all three places, the old settings file still loads, and record_tests.rs plus the playlist test cover each policy.
