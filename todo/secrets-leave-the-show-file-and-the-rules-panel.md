---
id: secrets-leave-the-show-file-and-the-rules-panel
title: Secrets: shortcut and webhook keys are this computer's, and the rules panel stops printing the owner's token
status: open
priority: 1
area: security
files: []
depends: []
added: 2026-12-22
---
Security audit 2026-12-22, read from the code, not run. No critical finding. Room-shortcut keys (lumap-core shortcuts.rs 123) and inbound-webhook secrets (lumap-core smart_home.rs 128-129) are saved in the show file; they open routes with no other check (/go/<id>, /api/hook/<id>) that toggle Blackout and fire cues, so a show sent to a friend carries live keys. The rules panel prints the owner's Full token in a plain-http notify URL and invites pasting it into other automations (lumap-app editor/panels/steps/rules_actions.rs 464). The MCP key sits on a command line and in a URL (mcp_config.rs 179, 189); the hook secret is accepted in the query string (web/mod.rs 303). If the OS random source fails, tokens and PINs are made from the clock or a counter, silently, in four places (web/auth.rs 156, 195; web/phones.rs 949, 956; lab/server.rs 612), and shortcut keys come from RandomState (shortcuts.rs 230), not getrandom. Done: these keys move to this computer's store the way bearer_token does (state/private_here), with the newer-file guard told about them; the rules panel has a notify-only key behind Copy; no random source means the remote does not start, with words; tests. UI/UX: nothing new to do for the person; a sent show simply asks the friend to make their own link.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 5: a security fault was filed under a p3 (osc-feedback-not-to-itself): /api/hook/<id> skips the token and an empty hook secret matches anything (lumap-control web/mod.rs 337, lumap-core smart_home.rs 177-180). Refuse an empty secret here, with the other hook-secret work; osc-feedback-not-to-itself now points here. Audit U2: this to-do owns where keys live (the MCP key on a command line and in a URL included); lab-pause-really-pauses-and-mcp-keys-stay owns pause and revoke.
