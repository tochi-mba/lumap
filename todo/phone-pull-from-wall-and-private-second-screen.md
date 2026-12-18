---
id: phone-pull-from-wall-and-private-second-screen
title: Two-way "Pull From Wall" pocket and Private Second Screen mode
status: open
priority: 2
area: control
files: [crates/lumap-control/src/web/types.rs, crates/lumap-control/src/web/wire.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/assets/remote.html, crates/lumap-control/assets/remote-companion.js, crates/lumap-control/assets, crates/lumap-session/src/state/notify.rs, crates/lumap-session/src/state/companion_runtime.rs, tests/remote]
depends: [phone-cast-media-links-and-flick-to-wall, phones-as-players]
added: 2026-12-18
---
Make the phone <-> wall loop truly bidirectional: add **Pull From Wall ("Take with me")** so notes, recipes, URLs, checklists, and Companion answers travel with you out the door, PLUS **Private Second Screen** so personal notifications, full Companion chats, or secret Jackbox/board-game hands stay strictly on your phone while the shared walls show calm public summaries.

**What to build & every edge case to handle:**

1. **Wall -> Phone "Take with me" Pocket:**
   - Every eligible item in the Phone Remote's wall inventory/menu (Memory Pin, Checklist/To-Do widget, Cast Web Link / Media card, recent Companion answer) has a **Take with me** button.
   - Pulling saves a clean structured card (`title`, `body`, `url`, `source_wall`, `captured_at`) into an offline-capable **Phone Pocket** list backed by `localStorage` so the recipe, shopping list, or note remains readable even after walking away from home Wi-Fi!
   - One-tap **Copy**, **Open link** (with sanitized `http://` / `https://` check -- block `javascript:`/`data:`), native **Share** (`navigator.share` when supported), and **Clear / Archive** actions. Optional `"Dismiss pin on wall after taking"` toggle on Memory Pins.

2. **Private Second Screen Mode (Personal Feed vs Public Wall):**
   - **Privacy toggle ("Keep personal on phone"):** When enabled (great when hosting guests!), incoming personal desktop/phone notifications (`NoticeGate`) and full Companion replies route exclusively to `Full` / `Room`-authenticated phones' private inbox while projected walls show only a calm neutral `"1 private note on phone"` badge (or nothing during Focus).
   - **Guest Party / Board-Game Private Hands (`phones-as-players` bridge):** Expose `/api/game/player/<seat>/private` (and SSE `player_private` event scoped per connected phone player seat/token) so indie & built-in wall games can render shared boards on the walls while dealing secret cards, trivia prompts, or hidden roles privately to each player's phone.

3. **Security, Cleanliness & Verification:**
   - Strictly enforce role isolation (`Guest` and wrong-seat game tokens never receive owner notifications or another player's private hand).
   - Verify XSS-safe rendering (`textContent`, sanitized URL schemes), offline Pocket persistence, and private routing isolation in Rust tests (`lumap-control` + `lumap-session`) and `tests/remote/second-screen.test.mjs`.
