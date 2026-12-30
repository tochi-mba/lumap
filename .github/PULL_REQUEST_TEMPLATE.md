## Summary

- What changed:
- Why:

## Design Rationale & Alternatives

- Why this approach over alternatives:

## Checks run vs not run

- Run:
- Not run (mark any test as "written, not run", any picture as "not looked at", and anything needing hardware as a `tryout/` card):

## Risk boundaries touched

Tick every area this pull request changes:

- [ ] Rendering or shaders
- [ ] Project schema / format
- [ ] Show mode
- [ ] Updater or installer
- [ ] Phone remote, MCP, or companion permissions
- [ ] File writes or deletes
- [ ] New dependencies (justify why and verify `cargo deny`)
- [ ] None of the above

## Human ownership and independent review

- [ ] A human owns this change and has read the diff.
- [ ] If any risk boundary above is ticked, a reviewer who did not write the change has reviewed the code and tests.
- [ ] Feature claims are wired end-to-end (no uncalled helpers claimed as shipped features).
- [ ] No secrets, real personal paths, burned-in hardware addresses, hidden Unicode, or em-dashes were added.
- [ ] No new skipped/weakened tests (`#[ignore]`, deleted assertions, lint suppressions without reason).

## AI Assistance Disclosure

- [ ] No AI assistance used.
- [ ] AI-assisted (include `Assisted-by:` trailer in commits; human author reviewed, understands, and accepts responsibility for every line; no forged `Signed-off-by`).

## Rollback

- Exact rollback command or step (e.g. `git revert <sha>`):
