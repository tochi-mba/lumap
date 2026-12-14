---
id: stage-dock-scroll-bar-floats
title: The Stage dock's card row keeps a floating scroll bar over its cards' bottom edge
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/stage/dock.rs, crates/lumap-app/src/theme.rs]
depends: []
added: 2026-12-14
---
Every scroll area now takes theme::scroll_style() (a solid 6 px bar that allocates its own room, set in theme::apply), so no bar floats over content. The one exception is the Stage dock (stage/dock.rs, the 'lumap-stage-dock-cards' horizontal ScrollArea): it sets dock_ui.spacing_mut().scroll = ScrollStyle::thin(), a floating bar that allocates 6 px but senses clicks and drags over 10 px at the row's bottom, above the bottom 4 px of every dock card, so a pointer click or drag that starts on a card's lower edge goes to the bar. It was left alone because another worker owned stage/ at the time. Do: drop the override (the theme's solid bar is always shown when the row overflows, which was the reason for thin) or use crate::theme::scroll_style(); keep always_scroll_the_only_direction. Done: a UI test drags a dock card by a point 2 px above its bottom edge onto the stage and it is placed.
