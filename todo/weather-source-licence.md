---
id: weather-source-licence
title: Decide where the weather comes from: the free service is not for commercial products
status: blocked
priority: 2
area: ambient
files: []
depends: []
added: 2026-12-15
---
Waits for the owner: pay for Open-Meteo, ask MET Norway, or leave the weather out of a product
that is sold. Nothing here is legal advice.

What is wrong: **The free weather service is not for commercial products. Terms read, not a legal
opinion.**
- Open-Meteo's [terms](https://open-meteo.com/en/terms) limit the free service to non-commercial
  use and list commercial products as commercial. lumap is a company's product. Settle it before
  relying on it: a paid plan, or another source. [MET
  Norway](https://docs.api.met.no/doc/TermsOfService) gives data under CC BY 4.0 with credit, but
  wants the app named in each request, caching, and counts its limit over all installs together;
  its pages did not plainly say commercial use is allowed, so ask.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.
