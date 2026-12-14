---
id: remote-secure-context-wake-voice
title: Phone remote: keep the screen awake and offer hold-to-talk over the LAN (needs a secure context)
status: open
priority: 2
area: remote
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-control/assets/remote.js, crates/lumap-control/assets/remote-ask.js, docs/manual.md]
depends: []
added: 2026-12-14
---
Two things are left.

1. Check the screen-awake fallback on the rig's phones. Over plain HTTP the page has no Wake
   Lock API, so `keepAwake` in `crates/lumap-control/assets/remote.js` loops a 1-second silent
   16 x 16 clip (inline `data:` MP4 with H.264 and AAC, then WebM with VP8 and Opus; muted,
   `playsinline`, looped, 1 px in a corner) from the first tap, pauses it while the page is
   hidden and plays it again when the page comes back. The top bar says *Screen stays on* or
   *Tap once to keep the screen on*. Tested on the fake DOM only. On a real Android phone
   (Chrome) and a real iPhone (Safari), open the QR link over Wi-Fi, tap once, leave the phone
   alone for longer than its screen timeout and check the screen stays on, that it sleeps
   normally after the page is switched away from, and that it stays on again once the page is
   back in front. If a phone sleeps anyway, try the clip without `muted` and with an audible
   but silent track first (some browsers do not hold a wake lock for a muted film), then a
   clip that is visible on the page.

2. HTTPS, for *Hold to talk* (speech recognition) and the light sensor, which need a secure
   context; the real Wake Lock API would come with it. Notes from looking into it (none of it
   built: `cargo deny` could not be run here):
   - tiny_http 0.12 offers TLS only through its `ssl-openssl` feature (native OpenSSL: a
     vendored OpenSSL build with Perl on the Windows job; avoid) or `ssl-rustls`, which pins
     rustls 0.20, which pulls ring 0.16 and webpki 0.22. Expect `cargo deny check advisories`
     to fail on that line (RUSTSEC-2024-0336 in rustls before 0.21.11, RUSTSEC-2025-0009 in
     ring before 0.17.12), so do not use either feature.
   - Instead keep tiny_http on plain HTTP and add a small TLS listener of our own: `rustls`
     0.23 with the `ring` provider (not the default `aws-lc-rs`, which needs CMake and NASM on
     Windows), accepting on a second port, wrapping each `TcpStream` in
     `rustls::StreamOwned` and copying bytes both ways to the plain server on 127.0.0.1 (a
     thread per connection, as the event stream already holds one per phone). The token,
     roles and PIN checks stay where they are.
   - The certificate: `rcgen` (MIT OR Apache-2.0) makes a self-signed one at first start, with
     the LAN addresses `nics.rs` lists (`lan_interfaces`) as IP subject names; made again when
     the address `pick_lan_ip` chooses is not in it. Kept beside the settings file as
     `remote-cert.pem` and `remote-key.pem`, the key made owner-only through
     `lumap-control::platform::restrict_owner_only` (the only place file-mode code may live).
   - Licences under `deny.toml`: rustls, rustls-pki-types, rustls-webpki and rcgen are
     Apache-2.0/ISC/MIT, all allowed. ring 0.17 now says `Apache-2.0 AND ISC`, both allowed;
     the old `[[licenses.clarify]]` entry for ring (`MIT AND ISC AND OpenSSL`, with a LICENSE
     hash from ring 0.16) would no longer match and should be removed, since `OpenSSL` is not
     in the allow list. rcgen also brings `pem`, `yasna` and `time` (MIT/Apache-2.0). Run
     `cargo deny check` before pushing.
   - The QR link (`state/control.rs` builds `http://{addr}` today, and `lab/mod.rs` too) would
     point at `https://<lan ip>:<tls port>/?t=...`, with the plain link kept as a fallback for
     a phone that refuses the certificate. Phones warn once about a self-signed certificate:
     the manual must say what to tap (Chrome: *Advanced*, *Proceed*; Safari: *Show Details*,
     *visit this website*).
   - Check before building: whether Chrome and Safari still give a page whose certificate
     warning was tapped through the secure-context APIs (Chrome withholds some features, such
     as service workers, from such pages). If not, the only way is a certificate the phone
     trusts (a profile installed on the iPhone, a user CA on Android), which is a much bigger
     ask of the person setting up.

Done looks like: both phones keep their screen on over Wi-Fi while the remote is in front;
if HTTPS is built, *Hold to talk* appears on the Ask tab there, and the manual's paragraph
under Phone remote says what is true.
