---
id: sound-surround-set
title: "Surround: a 5.1 or 7.1 set plays all round the room, films and songs included"
status: open
priority: 2
area: ambient
files: [crates/lumap-sources/src/audio/sink.rs, crates/lumap-sources/src/audio/mixer.rs, crates/lumap-sources/src/audio/feed.rs, crates/lumap-sources/src/live_input/os.rs]
depends: [sound-comes-from-where-it-is, sound-knock-where-are-your-speakers]
added: 2026-12-15
---
What is wrong: everything is squeezed to two channels. `sink.rs` writes a stereo WAV header, and
`decode_ffmpeg` (`mixer.rs`) and the song feed ask ffmpeg for `-ac 2`, so even a film or a song that HAS
a 5.1 sound track is folded to stereo.

What: on a receiver over HDMI, a sound bar with rear speakers, or a 5.1 or 7.1 sound card, ambient sounds
use every speaker. A film or song with its own surround track plays it as it was made.

How:
- Ask Windows how many channels the output has and which (the mix format and its channel mask). The
  `wasapi` crate that `hear-anything-the-computer-plays` brings can read it; behind the same
  platform module, "two" everywhere else.
- `wav_stream_header(layout)`: above two channels it must be the extensible form with the channel mask,
  or a player guesses the order and the sides and backs swap. Order: front left, front right, centre,
  low, back or side left, back or side right (7.1: backs, then sides).
- MEASURE FIRST, before building on it: does the ffplay lumap ships open a six-channel output and keep
  the order? Its SDL may fold to the output's own count. If it does not, write the output with `wasapi`
  behind the `PcmSink` trait and keep ffplay as the fallback.
- The low speaker gets only what a film or song sent it, plus the sounds' part below 80 Hz at -10 dB.
  Never place a sound in it. The centre is used for the middle of the wall only when it stands there.
- Songs stay front left and right, with a switch *Songs all round* (off): the rest get the same song
  6 dB down and 15 ms later, so it still comes from the wall.
- The meter, the beat and the recorder keep getting two channels: fold down with the usual numbers
  (centre and rears at 0.707). Films recorded by lumap stay stereo.

Not promised: Dolby Atmos or sound from above. Those need a licensed encoder. Say "5.1 and 7.1" in the
app and docs, nothing more.

Done when: header bytes for 2, 6 and 8 channels are tested against a known-good file; a made six-channel
clip with a different tone on each channel comes out with each tone in its place; a stereo output still
gets bit for bit what it gets now. On real hardware, once (nobody knows yet whether the owner has such a
set): the bell of the Speakers card goes round, and the result is noted here.
Size: medium to large. Value: 4 with such a set, 0 without. Sure: 3.
