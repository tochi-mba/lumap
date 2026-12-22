---
id: weather-source-licence
title: Weather from MET Norway and places from a built-in list, once the owner accepts their terms
status: blocked
priority: 2
area: ambient
files: [crates/lumap-sources/src/widget/weather.rs, crates/lumap-sources/src/widget/forecasts.rs, crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs]
depends: []
added: 2026-12-15
---
**Recommendation (terms read 2026-12-22, not legal advice): forecasts from MET Norway
(api.met.no, Locationforecast 2.0), places from a GeoNames list built into lumap.** No key, no
account, no payment, the whole world, commercial use allowed in plain words, one credit line.
Open-Meteo's free service does not fit: its terms name "Commercial products" as commercial use.

## Waits on the owner: one thing, about ten minutes

MET Norway's terms (https://docs.api.met.no/doc/TermsOfService, "Use of AI agents") say: "The
Terms of Service constitute a legally binding agreement which must be read, understood and accepted
by a human in authority before using our service." No agent can do that. The owner reads that page
and writes here "read and accepted, <date>". Also theirs to confirm: that GitHub issues on lumap's
repository are a contact somebody reads (it is what each request names; see rule 1).

Nothing needs asking of MET Norway: their FAQ answers it, and the terms ask not to be sent
questions the FAQ already answers. The code can be written and tested now with a fake fetcher; it
must not reach main (main publishes) or call api.met.no before the owner's yes.

## The terms, quoted (all read 2026-12-22)

MET Norway:
- https://docs.api.met.no/doc/FAQ "Is this API free, even for commercial use? Yes! You can use our
  data (and within reason, our services) for any purpose you like, as described in the CC BY 4.0
  license. This includes paid-for apps or services, including advertising revenue." (An earlier
  version of this to-do said their pages did not plainly say so. They do.)
- https://docs.api.met.no/doc/License "all data and products are licensed under the Norwegian
  Licence for Open Government Data (NLOD) 2.0 and Creative Commons 4.0 BY International licences.
  Credit should be given to The Norwegian Meteorological Institute, shortened MET Norway, as the
  source of data. Some suggestions: 'Data from MET Norway', 'Based on data from MET Norway'."
- Terms, "Attribution": "You must give appropriate credit, provide a link to the license, and
  indicate if changes were made." FAQ: "you can show it on a separate page as long as that is easy
  to find and navigate to."
- Terms, "Identification": "All requests must (if possible) include an identifying User Agent-string
  (UA) in the request with the application/domain name, optionally version number. You should also
  include a company email address or a link to the company website". The FAQ accepts a "link to
  github repo with possibility to open issues".
- Terms, "Bandwidth": "Anything over 20 requests/second per application (total, not per client)
  requires special agreement. If you have a mobile app, this means the total traffic from all
  installations."
- Terms, "Caching headers": "Never repeat requests until the time indicated in the Expires response
  header. Use the If-Modified-Since request header".
- https://api.met.no/weatherapi/locationforecast/2.0/documentation "Identical requests should not be
  repeated more often than every 30 mins for the Nordic region, or every 3rd hour for the rest of
  the world."
- Direct calls from an app. Terms: "Browsers and mobile apps should not contact the API directly,
  but instead use a local proxy". FAQ: "For moderate traffic amounts it is ok to contact the API
  directly". lumap has no server and calls directly; that rests on the FAQ's sentence and on staying
  small. The owner should know this is the softest point.
- Terms, "Personal data": "the user's IP address will be stored in our logs, along with any possible
  geocoordinates used in requests." The guide must say so.
- No guarantee: "There are no guarantees of delivery regarding this service".

GeoNames:
- https://www.geonames.org/export/ "cc-by licence (creative commons attribution license). You should
  give credit to GeoNames when using data or web services with a link or another reference to
  GeoNames. commercial usage is allowed".
- https://download.geonames.org/export/dump/readme.txt "This work is licensed under a Creative
  Commons Attribution 4.0 License".

Open-Meteo (what lumap uses today, for both requests):
- https://open-meteo.com/en/terms "You may only use the free API services for non-commercial
  purposes." "Non-commercial use is defined as elaborated by creative commons" (that is "not
  primarily intended for or directed towards commercial advantage or monetary compensation",
  https://creativecommons.org/licenses/by-nc/4.0/legalcode.en). Counted as commercial: "Commercial
  products or promotional activities."
- https://open-meteo.com/en/licence "You must include a link next to any location Open-Meteo data
  are displayed". lumap shows none today, so it misses this condition whatever counts as commercial.
- The geocoder is their API too: its page offers the same non-commercial, commercial and self-hosted
  choice, and commercial use needs a key. So the place lookup has to move as well.
- Self-hosting does change the answer
  (https://github.com/open-meteo/open-meteo/blob/main/docs/getting-started.md): "Self-hosting is
  available for non-commercial and commercial use." The server is AGPL-3.0. But somebody must run and pay for a server, so it
  fails the "0 money" rule.

## The others

| Source | Commercial use | Key | Covers | Why not |
| --- | --- | --- | --- | --- |
| US National Weather Service, api.weather.gov | yes: "open data, free to use for any purpose" (https://www.weather.gov/documentation/services-web-api) | no, a User-Agent; "will be replaced with an API key in the future" | US only (Lagos answered 404, "Unable to provide data for requested point") | not the world |
| Bright Sky (DWD data) | yes: "free-to-use for all purposes" (https://brightsky.dev/); DWD's data is CC BY 4.0 | no | mostly Germany (Lagos: "No sources match your criteria") | not the world; one person's spare-time server |
| Environment Canada | yes: "including for commercial purposes" (licence/readme_en.md in the docs of github.com/ECCC-MSC/open-data) | none seen | its answers for a single place outside Canada were not checked | a third format, no gain over MET Norway |
| 7Timer | no: "as long as you are not using them for commercial purpose" (https://www.7timer.info/doc.php) | no | world | not allowed |
| wttr.in | its README states no terms for using the service or its data | no | world | nothing to rely on |
| Nominatim (places) | allowed but warned about: at most 1 request a second summed over all users, and the app must be able to switch service without an update (https://operations.osmfoundation.org/policies/nominatim/) | no | world | the limit is shared by every install |
| Photon (places) | "please be fair - extensive usage will be throttled" (https://photon.komoot.io/) | no | world | no promise; share-alike data |
| GeoNames web service | yes, 1000 an hour for each username | a username | world | one name shared by every copy; the downloaded list has no such limit |

## What to build (one change, medium)

Checked against the code 2026-12-22. All of it is in crates/lumap-sources/src/widget/weather.rs and
forecasts.rs, plus words in crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
The widget needs the temperature now, the sky in words and up to 12 hourly temperatures, in
Celsius; MET Norway gives all three.

Request (nothing else is sent):

    GET https://api.met.no/weatherapi/locationforecast/2.0/compact?lat=6.45&lon=3.39&altitude=11
    User-Agent: lumap/<version> https://github.com/tochi-mba/lumap
    If-Modified-Since: <the Last-Modified of the answer kept, word for word>

Answer, shortened from a real one (Oslo, 2026-12-22; 83 entries, the first 51 with `next_1_hours`,
later ones further apart):

    {"type":"Feature","geometry":{"type":"Point","coordinates":[10.75,59.91,3]},
     "properties":{"meta":{"updated_at":"2026-12-22T14:28:09Z","units":{"air_temperature":"celsius"}},
      "timeseries":[{"time":"2026-12-22T15:00:00Z","data":{
        "instant":{"details":{"air_temperature":5.1,"cloud_area_fraction":100.0,"wind_speed":2.8}},
        "next_1_hours":{"summary":{"symbol_code":"lightrain"},"details":{"precipitation_amount":0.1}},
        "next_6_hours":{"summary":{"symbol_code":"lightrain"},"details":{"precipitation_amount":0.9}}}}]}}

1. `Fetcher::get` returns only a body. It must also take If-Modified-Since and give back the status,
   Expires and Last-Modified, and name lumap in the User-Agent (a blank or generic one gets a 403).
   Today `Curl` uses `-f`, which hides the status. Use only flags the Windows 10 curl has: the
   updater's `curl_args` (crates/lumap-session/src/update/worker.rs) lists how that was checked, and
   its `-q` is wanted here too. The terms ask for gzip; whether the oldest Windows curl takes
   `--compressed` was NOT checked.
2. `parse_forecast` reads the timeseries. Times are UTC. "Now" is the entry for the current hour,
   chosen when it is drawn, not when it was fetched: a kept answer then stays right for hours.
   `without_hours` must agree with that. Keep about two days of hours, not 12.
3. The sky comes from `symbol_code` (`next_1_hours`, else `next_6_hours`). Drop `_day`, `_night`,
   `_polartwilight`, then map the words. All codes:
   https://github.com/metno/weathericons/tree/main/weather. Two are misspelt by them on purpose:
   `lightssleetshowersandthunder`, `lightssnowshowersandthunder`. An unknown code stays "Weather".
4. Waiting. `REFRESH` is 30 minutes, too often for most of the world. Ask again only after Expires
   AND three hours since the last answer, plus a few random minutes, never on the hour. A 304 keeps the forecast and counts as
   fresh. `OLD` is 90 minutes and would call every healthy forecast old: raise it above two missed
   refreshes, say 7 hours, and change what the tests pin.
5. Backing off. 429: wait at least an hour, doubling. 403: they refuse this version; stop until
   lumap restarts and say so at the computer. 203: the service is being retired; log it. The present retries (1, 2, 5, 10, then 15 minutes) are only for "could not be reached". **Ask for
   the weather now** (`try_now`) must not break the Expires rule either: before it, keep what is
   shown and say when the next one comes.
6. Places from a file, no request. Trim GeoNames `cities15000.zip` to name, plain name, country,
   region, latitude, longitude, ground height (`dem`) and other Latin-letter names; order by
   population. Measured 2026-12-22: 34,304 places, 3.0 MB, 1.4 MB compressed. (`cities5000` has
   70,266 places at 5.3 MB, 2.6 MB compressed: take it if small towns matter more than size.) The other names are
   needed: "New York", "Zurich", "Cologne" and "Munchen" with its umlaut are not main names. Match
   without accents or case; the largest place wins. A country after a comma ("Springfield, US")
   chooses among namesakes. Also accept typed coordinates ("6.45, 3.39") for a place not in the
   list. The script that makes the file is committed with it, with the date.
7. Coordinates are cut to two decimals (about 1 km; their limit is four): better for their cache
   and says less about the user. The typed name no longer leaves the computer.

Rules in short: name lumap truthfully, never pretend to be a browser; wait for Expires; no request
while no weather widget is shown; keep the answer; stop when told; HTTPS only; never use "Yr" or its logo in a name.
Traffic: one request each 3 hours per place shown is far under the limit; 20 a second would be
about 216,000 places on walls at once.

UI/UX: under the internet box, a small line that can be clicked, with an accessible name:
**Based on data from MET Norway (CC BY 4.0). Places from GeoNames (CC BY 4.0).** It links to
https://www.met.no/, https://www.geonames.org/ and https://creativecommons.org/licenses/by/4.0/.
"Based on" is right: lumap rounds and rewords. The same in NOTICE.md and docs/design/widgets.md.
Never on the wall (a separate page is allowed). The internet box's hover text says what is now
sent and to whom.

Done looks like, with a fake fetcher and no network: a stored answer gives the same words as
today; a second look before Expires asks nothing; a 304, 429 and 403 each do as above; the exact
arguments given to curl are pinned; no request ever holds the place's name; "Lagos", "New York",
"Zurich" and "Springfield, US" are found; a UI test finds the credit by name when the box is ticked.

For the widgets that wait on this: hourly rain amount, wind and cloud are there for the whole
world. Chance of rain and of thunder are listed for the Nordic region only
(https://docs.api.met.no/doc/locationforecast/datamodel), so `widget-rain-on-the-shelf` and
`widget-on-the-door-handle` must work from the rain amount elsewhere. "Feels like"
(`apparent_air_temperature`, added 2026-08-31) and `ultraviolet_index_clear_sky` are not in the
`compact` answer above; they need `complete`, which was not tried. Those two, `room-effects-read-live-information` and
`window-light-step-two` still name Open-Meteo: change that text with this work.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md`, "What leaves the computer", and `docs/design/room-widgets.md`: the new
    service, that the place's name no longer leaves the computer, how often, and the credit.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
