---
id: remote-qr-opens-the-secure-page
title: The phone remote's QR link opens the https page, with the plain link as a fallback
status: open
priority: 2
area: remote
files: [crates/lumap-session/src/state/control.rs, crates/lumap-session/src/lab/mod.rs, crates/lumap-control/src/web/tls/mod.rs, docs/manual.md]
depends: []
added: 2026-12-14
---
The phone remote can now serve itself over https too (RemoteServer::serve_secure, crates/lumap-control/src/web/tls/: a rustls door on a second port in front of the plain tiny_http server, and a self-signed certificate made at first start for this machine's addresses and kept in a folder you name as remote-cert.pem, remote-key.pem (owner-only) and remote-cert.json). Nothing opens it yet. Wanted: Editor::set_remote_port opens it beside the settings file (lumap_session::settings::settings_path's folder) on remote_port + 1 (or a free port when that is taken), and opens it again once lan_interfaces has been listed and after a Rescan, so the certificate names the address pick_lan_ip chose; remote_base_url and remote_role_url give https://<lan ip>:<secure port>/?t... and the desktop shows the plain http link beside the QR as the fallback for a phone that refuses the certificate (lab/mod.rs builds http:// too). The page already hides Hold to talk on plain http and offers the secure page there (state.secure_port). Done: control_tests and the UI tests that expect http:// updated, a test that the QR link is https while the door is open and http when it could not be opened, and the manual passage under Phone remote (what to tap at the one-time certificate warning: Chrome Advanced then Proceed, Safari Show Details then visit this website).
