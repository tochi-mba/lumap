---
id: osc-list-lightbar-rgb
title: List /lightbar/rgb among the OSC addresses and in the show skill
status: open
priority: 3
area: control
files: [crates/lumap-app/src/editor/panels/steps/controllers.rs, .claude/skills/lumap-show/references/games.md]
depends: []
added: 2026-12-14
---
The room lamp's colour can now be set with one parameter, /lightbar/rgb (text, #rrggbb), so a colour never shows a mix of the old and the new channel. The phone remote uses it. The OSC address list on the Control tab (OSC_ADDRESSES in controllers.rs) and the lumap-show skill's games reference still name only /lightbar/r, /g and /b.

Done looks like: /lightbar/rgb is in OSC_ADDRESSES with a one-line description, the skill reference names it as the way to set a colour in one message, and the UI test that reads the address list still passes.
