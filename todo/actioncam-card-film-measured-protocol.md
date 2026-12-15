---
id: actioncam-card-film-measured-protocol
title: Pulling a film from the action camera's card speaks the protocol the camera does, and says it ends the live picture
status: open
priority: 2
area: record
files: [crates/lumap-sources/src/recorder/card_film.rs, crates/lumap-sources/src/live_input/camera/actioncam_wire.rs]
depends: []
added: 2026-12-15
---
card_film.rs was written from guesses like the old live picture was: its requests carry a length the camera does not expect (a request is the tag, type 1 and the command's two bytes, then the payload: see actioncam_wire.rs), its command bytes (CARD_CMD_LIST = 0x01 and the rest) are not the measured ones (PlaybackGetFileCount is 0x0302; the list needs SetMode(browse) first), it reads to the end of the stream where the camera sends chunks of at most 242 bytes ended by an empty ack, and it opens a second control connection although the camera answers one client at a time. And on the real camera SetMode(browse) hangs up the live picture at once, which then does not come back until the battery is out and in. Sightline has the working code (protocol/dotnet/Sightline.Protocol/GpSock). Done: the card commands go through the camera session's one control channel with the measured framing, a fake camera that behaves like the measured one tests them, the UI says before pulling that the live picture ends until the camera is restarted, and it is tried on the camera.
