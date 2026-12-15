---
id: remote-my-phone-cant-open-it
title: 'My phone can't open it': one button finds what is wrong and offers the fix
status: open
priority: 2
area: remote
files: [docs/reference/troubleshooting.md, docs/reference/requirements.md, crates/lumap-control/src/platform.rs, crates/lumap-control/src/web/nics.rs, crates/lumap-control/src/web/mod.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs]
depends: []
added: 2026-12-15
---
What is wrong: **When the phone cannot reach lumap, lumap says nothing.** Seen in code. The
Windows firewall, a guest Wi-Fi that keeps phones apart, or a phone on mobile data all end in a
blank browser page. The advice exists only in `docs/troubleshooting.md:255` and
`docs/requirements.md:51`; the card never mentions it. *Fix*: this task.

The plan: "My phone can't open it".

What: one button under the code. lumap checks and says the one thing that is wrong, with the way
out. Why the user would notice: instead of a blank browser page they read "Windows is blocking
phones on this network. Press Fix it". How: three checks. (a) Did any phone reach the port since
the remote started? The server counts addresses that are not its own. If yes: "A phone reached
lumap at 20:14, so the network is fine: scan the new code." (b) On Windows, read the network's
kind and whether a rule lets lumap in, through a new function in `lumap-control/src/platform.rs`.
**Fix it** asks Windows for permission and adds a rule for lumap's own program on private networks
only; the installer offers the same with its tick. (c) More than one network: say which one the
code points at and offer the next. If nothing was heard after 60 s: "Turn off mobile data on the
phone and join <network>", then "Some guest Wi-Fis keep devices apart: use the laptop's own
hotspot", with a link that opens that Windows page. Nothing is sent anywhere. Files:
`crates/lumap-control/src/platform.rs`, `web/{nics,mod}.rs`, `panels/steps/controllers.rs`,
`installer/lumap.iss`, `docs/troubleshooting.md`. Needs: nothing. Risk and fallback: changing the
firewall weakens a protection: lumap asks each time, says exactly what opens, and *Remove the
rule* stands beside it. If the check cannot be read it says so. Done when: tests drive each of the
three answers from made-up facts; on a machine with lumap blocked the card says so within 5 s.
Size: medium. Value 4. Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.
