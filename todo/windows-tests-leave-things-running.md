---
id: windows-tests-leave-things-running
title: On Windows 628 tests pass but leave something running behind them
status: open
priority: 3
area: tests
files: [.config/nextest.toml, .github/workflows/ci.yml]
depends: []
added: 2026-12-22
---
CI's Windows test job on 303ebcc8 (run 51123922417) ended with '6186 passed (628 leaky)': nextest calls a test leaky when it passes but a child program or a handle it opened is still open after it. Linux shows none. By crate: lumap-session 492, lumap-app 130, lumap-sources 6. The largest groups: state::notify::manners 19, editor::ui_tests::party_tests 17, state::new_show::party 16, state::rules 15, state::perform_tests 11, player_seats::party_tests 10, scan::session::again_tests 10, assistant_companion 10.

It is not a failure today, but it is the smell of a real fault: almost every Editor made in a test seems to start something (a helper program, a listening socket, a watcher thread with a pipe) that is not stopped when the Editor is dropped. In the product that would be a helper left behind when lumap closes, which is what the watchdog and the installer's uninstall then trip over.

Find it: run one small leaky test on Windows (state::tests is a short one) and see what is still open: the likeliest are the voice or microphone helper, the camera hub's worker, ffmpeg or ffplay started for the soundtrack, or the phone remote's listener. Then make dropping the Editor stop it, with a test that an Editor made and dropped leaves no child program, and ask nextest to treat a leak as a failure (leak-timeout with result = fail in .config/nextest.toml) once the count is zero, so it cannot come back.

Done looks like: the Windows job says no test is leaky, and the nextest setting makes a new leak fail.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
