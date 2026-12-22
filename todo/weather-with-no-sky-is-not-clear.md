---
id: weather-with-no-sky-is-not-clear
title: A forecast that does not say what the sky is must not say Clear
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/widget/weather.rs]
depends: []
added: 2026-12-22
---
Found while doing words-on-the-wall-tell-the-truth (2026-12-22), read from the code, not run.
`parse_forecast` in weather.rs reads a missing or unreadable `weather_code` as 0, and `sky(0)` is
"Clear": the wall then says a sky nobody reported. Done looks like: the code is optional, a forecast
without one shows the temperature and the place and no sky, and a test with an answer that has no
`weather_code` finds no "Clear" in its text. If weather-source-licence is done first (its parser is
new), check the same thing there and close this.

## Docs & ADRs to update

None beyond a CHANGELOG line under Fixed.
