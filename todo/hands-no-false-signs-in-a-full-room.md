---
id: hands-no-false-signs-in-a-full-room
title: Hands: no false signs from people sitting, talking or reaching
status: open
priority: 1
area: vision
files: [crates/lumap-vision/src/fake_hand.rs]
depends: []
added: 2026-12-22
---
From the tracking audit of 2026-12-22. Hands are read 8 of 8 up to 1.5 m, 2 of 8 at 2 m and never from 2.5 m; walkers made false fists 28 %, open hands 24 %, pinches 12 %. Work is on the local branch refs/heads/todo/hands-across-the-room (1cfce37c or newer) in the repository at C:\Users\tochi\Documents\Code\lumap, written, never compiled. Its simulation of 200 people still gave: sitting, open hand 14.5 %; hand at the head 22 %; talking 7 % and swipes 6 %; reaching starts the pen 38 %. Goal: each under 2 % with meant signs read 95 % or better. Bench: lumap-vision example hands_bench, features hands. Wants a reviewer who did not write it.

## Docs & ADRs to update

- docs/interactive/hands.md
