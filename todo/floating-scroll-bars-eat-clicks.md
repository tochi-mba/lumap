---
id: floating-scroll-bars-eat-clicks
title: Other panels' floating scroll bars take clicks on their rightmost 10 px
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/theme.rs, crates/lumap-app/src/editor/frame.rs]
depends: []
added: 2026-12-14
---
Done in code: every scroll area takes theme::scroll_style() (egui's solid bar: 6 px, 4 px from
the content, allocating its own room), set once in theme::apply; the per-panel override in
editor/frame.rs is gone; ui_tests/scroll_bar_tests.rs clicks a button's last pixels at a
scrolling panel's right edge. Left: rerun the ignored render_doc_screenshots test on Windows
(DX12) and commit the images, as every scrolling panel is now up to 10 px narrower with a
visible bar when it overflows. The Stage dock's own floating override is its own task
(stage-dock-scroll-bar-floats).
