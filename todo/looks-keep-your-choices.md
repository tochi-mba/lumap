---
id: looks-keep-your-choices
title: Choosing a look again keeps its colour, and looks can be found by occasion
status: open
priority: 1
area: looks
files: [crates/lumap-core/src/looks.rs,crates/lumap-core/src/project/generators.rs,crates/lumap-app/src/editor/panels/looks.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5; notes file library-audit-looks-2026-12-21.md has the maths for the ten worst). Choosing a look again or on a second surface resets colour, speed and music. Disco above speed 1.5 passes 3 flashes a second with no warning. Only 4 of 59 follow the music by default. Halloween, christmas, snow and birthday find nothing. Four blurbs are wrong; the source menu uses other names. Lead with a mixed best twelve.

## Docs & ADRs to update

docs/design/looks.md or the page that lists the looks, then cargo xtask docs.
