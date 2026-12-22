---
id: docs-labels-the-app-does-not-have
title: Docs: the sound, room and window pages use the labels that are on the screen
status: open
priority: 3
area: docs
files: [docs/get-started/window.md, docs/ambient/sound.md, docs/ambient/room-switch.md, docs/ambient/room-behaviors.md, docs/terms.json]
depends: []
added: 2026-12-22
---
Found by a second reading on 2026-12-22; read in the code, nothing was run.

**What is wrong.** Checked against the strings in `crates/lumap-app/src/editor/panels/`. `cargo xtask check-docs` looks up only names in bold or italics (`xtask/src/docs_labels.rs`), and these stand in plain words. The first three old names are also the terms of `docs/terms.json` (lines 429 and 434).

| Page and line | It says | On the screen |
| --- | --- | --- |
| `docs/ambient/sound.md` 60 | *Songs all round* (Spread stereo songs to surround) | *Songs all round* alone (`speakers_card.rs` 546) |
| `docs/ambient/room-switch.md` 115 | Spatial menus on your pieces | the switch is *Wall controls & menus* (`steps/ambient/menu.rs` 107); say "menus on your pieces" |
| `docs/ambient/room-behaviors.md` 68 | puts Spatial menus on your pieces | the same |
| `docs/get-started/window.md` 125 | swap Front/Rear or L/R channels | only *Swap left and right* (`speakers_card.rs` 534); there is no swap of front and rear |
| `docs/get-started/window.md` 116, 118, 120, 122 | `Settings -> Live shows`, `Settings -> Speakers`, once with an arrow character | the names *Live shows* (`settings.rs` 125) and *Speakers* (`speakers_card.rs` 467) are right; `docs/STYLE.md` writes a path as **Menu > Settings... > Speakers**, and a heading needs only the name |

**What a person meets.** They look for a button or a name that is not there.

**Done looks like.** The five places say what is on the screen. In `docs/terms.json` the label on the screen is the term and the old name goes into `also`, or goes. Links to the two headings of `window.md` still work.

**How it is proved.** `cargo xtask check-docs` and `cargo xtask check-site-docs` pass, and `grep -rn "Spatial menus\|Spread stereo songs" docs/` finds neither name as something to press.

## Docs & ADRs to update

- The four pages and `docs/terms.json` above; `docs/reference/glossary.md` and `site/` made again with `cargo xtask docs`.
- ADR: none expected.
