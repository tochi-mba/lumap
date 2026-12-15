---
id: actioncam-connects-from-its-adapter
title: An action camera's connections leave from the Wi-Fi adapter its slot names
status: open
priority: 3
area: camera
files: [crates/lumap-sources/src/live_input/camera/actioncam.rs]
depends: []
added: 2026-12-15
---
A slot's stream key carries bind=<the adapter's address>, and ActionCamConfig::bind_addr holds it, but the control and picture connections are plain TcpStream::connect_timeout: the route to 192.168.100.0/24 picks the adapter. With one action camera that is right. With two (each on its own adapter, both at 192.168.100.1) both keys reach whichever adapter the route table prefers, and the sessions table (keyed by address and ports) takes them for one camera. Done: the connections bind to bind_addr before connecting (std has no bind-then-connect for TCP: a small safe socket crate, kept inside live_input), the sessions are keyed by the bind address too, and a loopback test binds 127.0.0.2.
