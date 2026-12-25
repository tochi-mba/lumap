---
id: update-download-size-and-host
title: The update download: exact size, the storage host, and no downgrade from the settings file
status: later
priority: 3
area: updater
files: [crates/lumap-session/src/update/worker.rs]
depends: []
added: 2026-12-21
---
Left as the owner's decisions after hardening the fetch (2026-12-21). Check the downloaded size against the release's stated size; whether to pin the storage host GitHub redirects to (updates stop when GitHub moves it); a hand-edited settings file can still point at an older release's matching URL and name, a downgrade; the installer is not signed.

Where it lives (checked 2026-12-22): crates/lumap-session/src/update/worker.rs (`download`, the
`Fetcher` trait, `verify_sha256_file`), crates/lumap-session/src/update/offer.rs (the offer
already carries `size`, the release's stated size), flow.rs for the decisions over the saved
`UpdateSettings`. The update card is under "App update" in
crates/lumap-app/src/editor/panels/start.rs. The rules for the updater are in CLAUDE.md.

Four separate decisions for the owner, in plain words:
1. Size: refuse a download that is not exactly as big as the release says. Cheap, safe, no
   downside. Recommended: yes.
2. Host: only accept the download from the storage address GitHub uses today. Safer, but updates
   stop for everybody the day GitHub moves it, until a new lumap is installed by hand.
   Recommended: no; the `.sha256` and the release's own address already tie the file to the
   repository.
3. Downgrade: a settings file edited by hand can point at an older release. Refuse any installer
   whose version is not newer than the running one. Recommended: yes.
4. Signing: the installer is not signed, so Windows warns. That needs a certificate, which costs
   money: the owner's to buy.

Done looks like (for 1 and 3): tests with a fake `Fetcher` in worker.rs: a file one byte short is
refused and deleted; a pending update naming an older version is refused; both leave the running
lumap untouched and say why.

UI/UX: the person sees this only when it goes wrong, on the update card, in words with a next
step and no hash on screen: "The download did not arrive whole. Nothing was installed." with
*Try again*; "This update is older than the lumap you have. Nothing was installed." with no
button. The details (sizes, names) go to the log for the expert. The updater's rules hold:
nothing during a show or with an output window open, installing always asks. Guide:
docs/get-started/files.md only if words change; CHANGELOG under Security or Fixed.

Split when taken: 1 and 3 are one small change and need no more from the owner than a yes. 2 and
4 stay parked here until the owner decides.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: owner's standing rule 2026-12-22: nothing may cost money, so the updater stays on GitHub Releases. Stays 'later'.
