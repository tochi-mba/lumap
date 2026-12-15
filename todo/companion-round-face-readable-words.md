---
id: companion-round-face-readable-words
title: The companion's face is round, its words are read from the sofa and long answers turn pages
status: open
priority: 1
area: companion
files: [crates/lumap-app/src/editor/panels/steps/companion_ui.rs, crates/lumap-sources/src/companion.rs, crates/lumap-core/src/companion/safe_map.rs, crates/lumap-session/src/assistant_companion.rs, crates/lumap-core/src/project/mod.rs, crates/lumap-session/src/state/companion_runtime.rs]
depends: []
added: 2026-12-15
---
What is wrong: **The face is squashed and the words are too small to read.** Seen in code, sizes
worked out. `screen_size` is a share of the width and a share of the height, both 0.24
(`mod.rs:317`, slider `companion_ui.rs:298`), and nothing corrects it: on a 1920 x 1080 projector
the square picture becomes 461 x 259 pixels, so a round face is 1.78 times wider than tall. Bubble
text is 25 units of 640 (`sources/companion.rs`), which lands as small letters 4.6 pixels tall. On
a picture 2 m wide seen from 2.5 m that is 0.11 degrees; reading at full speed needs about 0.2
([Legge and Bigelow
2011](https://legge.dl8.umn.edu/sites/legge.psych.umn.edu/files/2020-08/Legge%20Bigelow%202011%20Does%20size%20matter%20for%20reading%3F%20A%20review%20of%20findings%20from%20vision%20science%20and%20typography.pdf)).
Meanwhile a place with 12 pixels of blur still counts as legible (`mod.rs:321`), and a place never
scanned counts as perfectly sharp (`safe_map.rs:283`, `map_or(1.0, ...)`), so the card says
"legibility 100%" with no scan at all. *Fix:* this task.

What is wrong: **Long answers lose their end.** Seen in code, measured with the shipped font. The
answer is cut at 240 characters (`assistant_companion.rs:15`), and the bubble draws four lines,
about 200 characters, fewer when the letters grow on a soft wall. The rest is dropped without a
mark. Text sent from outside has no limit at all. *Fix:* pages (this task).

The plan: The right shape, and words you can read.

**What.** A face that is round, letters sized for the sofa, long answers in pages.
**Why the user would notice.** They can read it from where they sit.
**How.** (a) Make the picture's shape true: `with_companion` gets the projector's pixels and the
surface's real proportions where a scan gives them, and makes the height from the width. Old shows
keep their width. (b) Choose the letter size from need, not a fixed number: at least 12 pixels of
small-letter height on a 1080-line projector, at least twice the local blur, larger if the owner
picks *Far away*. Draw the bubble as its own wider surface, so the words grow without the face
growing. (c) No more than 12 words a page and 3 lines; pages follow the voice, or 0.35 s a word
plus 1 s, with small dots for more. (d) With no scan, say "Not scanned: I cannot tell what is
sharp" instead of 100 %. (e) The blur that counts as legible follows from the letter size, not a
fixed 12 pixels.
**Files.** `core/project/mod.rs:with_companion`, `core/companion/safe_map.rs`,
`sources/companion.rs` (near the 1000-line limit once it grows: split the bubble out),
`session/state/companion_runtime.rs`.
**Needs.** Golden pictures will change.
**Risk and fallback.** A small surface cannot hold a page: use the nearest larger legible one for
the words, or speak only.
**Done when.** Tests: a circle in the picture is a circle on a 16:9 and a 16:10 projector within 2
%; no text is dropped for answers of 1 to 600 characters; letters are never under the minimum.
Visible: the bubble reads from 3 m. **Size** medium. **Value** 5. **Sure** 5.

Paths: `core`, `session`, `app`, `sources`, `control`, `vision` stand for crates/lumap-core/src
and so on; `mod.rs` alone is crates/lumap-core/src/companion/mod.rs. Read from the code on
2026-12-15, not run: line numbers may have moved.
