---
id: secrets-leave-the-show-file-and-the-rules-panel
title: Secrets, what is left: a notify-only key, keys off command lines and query strings, and no remote without a random source
status: open
priority: 1
area: security
files: [crates/lumap-control/src/web/auth.rs, crates/lumap-control/src/mcp_config.rs, crates/lumap-core/src/shortcuts.rs, crates/lumap-app/src/cli.rs, crates/lumap-app/src/editor/panels/steps/rules_actions.rs]
depends: []
added: 2026-12-22
---
Security audit 2026-12-22, read from the code, not run. No critical finding. The first part is done (2026-12-22): the secret of an inbound webhook and the key of a room shortcut are never written in a show, its autosave or an earlier version (`lumap-core private_keys.rs`, `Project::to_toml` takes them out); the editor keeps them per show in this-computer.toml and puts them back on opening (`lumap-session state/private_here/keys.rs`, tests in `keys_tests.rs`); an older show that holds them says so on opening and loses them on the first save. The rules panel and the shortcut row show `(hidden)` for the key and copy the whole address with a button. Phone uploads and the QR picture of a cast link are written under `uploads` in the settings folder, owner-only (`lumap-control uploads.rs`). An empty hook secret already matched nothing (`InboundHookConfig::matches_secret`): that claim of the audit was out of date.

What is left:

- **A notify-only key.** *Copy notify address* in the rules panel (lumap-app editor/panels/steps/rules_actions.rs, `webhook_guide_body`) still copies the owner's Full token, over plain http. Make a key that only `POST /api/notify` accepts (a role in lumap-control web/roles.rs and auth.rs) and copy that one.
- **A UI test for what was masked.** An egui_kittest test in crates/lumap-app/src/editor/ui_tests that opens *Connect other things* with the remote on, finds no token in any label, and presses *Copy notify address*; the same for a room shortcut's row (panels/steps/ambient/snapshots.rs). Neither was built or run when the masking was written: lumap-app was not compiled in that change.
- **`lumap migrate` in place.** It writes over a show whose file holds webhook or shortcut keys without saying so (lumap-app cli.rs `refuse_to_lose` and `PrivateParts::left_out` know only tokens, addresses and safety sources). Say it, and refuse in place as for a token.
- **The words of a save held back.** `NOT_SAFE_YET` (lumap-session state/private_here.rs) names tokens, addresses and safety sources; a save held back because the keys could not be kept on this computer says the same sentence. Name the keys too.
- **Keys on a command line and in a URL.** The MCP key sits on a command line and in a URL (lumap-control mcp_config.rs 179, 189); the hook secret is accepted in the query string (web/mod.rs 303) and a shortcut's key is in its link by design (`/go/<id>?k=`). Decide which stay, and keep them out of logs.
- **No random source, no remote.** If the OS random source fails, tokens and PINs are made from the clock or a counter, silently, in four places (web/auth.rs 156, 195; web/phones.rs 949, 956; lab/server.rs 612), and shortcut keys come from RandomState (lumap-core shortcuts.rs `fresh_shortcut_secret`), not getrandom. Done: no random source means the remote does not start, with words; shortcut keys from the same source as link tokens; tests.
- **The room file.** ambient-room.toml in the settings folder holds the room's shortcuts with their keys and is written with ordinary permissions; write it owner-only like this-computer.toml.
- **A draft that was never saved, started before the keys were kept.** Covered for a show with a file and for a draft whose keys reached this-computer.toml; a kittest of *recover* through the start screen would prove the real way in.

UI/UX: nothing new to do for the person; a sent show simply asks the friend to make their own link.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 5: a security fault was filed under a p3 (osc-feedback-not-to-itself): /api/hook/<id> skips the token and an empty hook secret matches anything (lumap-control web/mod.rs 337, lumap-core smart_home.rs 177-180). Refuse an empty secret here, with the other hook-secret work; osc-feedback-not-to-itself now points here. Audit U2: this to-do owns where keys live (the MCP key on a command line and in a URL included); lab-pause-really-pauses-and-mcp-keys-stay owns pause and revoke.
