# release-needs-a-person: merging a new version publishes nothing; a person starts a release by hand

This is the release path, so it is not "written first": it cannot be run here, and a second agent
who did not write it has to read the diff before it lands.

Why this design. A release needs a run started by hand on main **with the version typed in**. That
is in the workflow file, so nobody can forget to switch it on, and an ordinary test run started by
hand (field empty) cannot publish. A push of a `v*` tag was the other choice; it was not taken
because a tag is easily pushed by a script, stays behind when its run fails, and would have to
start all the checks on a second trigger. The `release` environment adds a second yes, but only
once the owner has set its reviewer: GitHub makes a missing environment by itself **without**
protection, and the job would then publish without asking. The workflow cannot enforce that
approval. Anyone (or any program) with write access can start a run, so until the reviewer is set
the typed version is the only guard.

## Files changed

- `.github/workflows/ci.yml`: the `release_version` field, `concurrency`, the `publish` job.
- `.github/workflows/release.yml`: its opening comment only.
- `CONTRIBUTING.md` "Releasing", one sentence of `CLAUDE.md`, `CHANGELOG.md`.
- `todo/release-needs-a-person.md` (what is left), `todo/owner-decisions-2026-12-22.md` (a note).

## Tests written (name, and the exact command that runs them)

No test file. What was run, 2026-12-22:

- `python3 -c "import yaml; yaml.safe_load(open('.github/workflows/ci.yml'))"`, and the same for
  `release.yml`: both load. `actionlint` is not installed here, so it was not run.
- The publish step's own script, taken out of `ci.yml` and run with `bash -e` against stand-ins
  for `gh` and `git`: the right version reaches `gh release create` with the installer, the zip,
  both `.sha256` files and `lumap-Setup.exe`; a wrong version, `v0.17.0`, a value with shell code
  in it, a version already released, a tag already there, a failed `git ls-remote` and a wrong
  checksum each stop with an error before it.

GitHub's side (the `if:`, the field, the environment, the concurrency group) was only read.

## To check by hand in the app

Nothing in the app; all of it is on GitHub. Once, by the owner:

1. **Settings** > **Environments** > **New environment**, name `release` > **Configure
   environment**. (If `release` is already in the list, open it.)
2. Tick **Required reviewers**, add yourself, leave **Prevent self-review** off (you both start
   and approve), and press **Save protection rules**.
3. Under **Deployment branches and tags** choose **Selected branches and tags** and add `main`.

To see that a merge publishes nothing: after merging, open **Actions** > **Build lumap** > the run
on main. **Publish a new version** is skipped, and **Releases** has nothing new.

To release 0.17.0, once it is merged and you want it out:

1. **Actions** > **Build lumap** > **Run workflow**, branch `main`, type `0.17.0`, press **Run
   workflow**.
2. When the checks are green the run says it is waiting. That is the release waiting for you:
   nothing is public yet. **Review deployments** > tick `release` > **Approve and deploy**, or
   **Reject** to stop it.
3. **Releases** shows `lumap 0.17.0` with five files, two of them `.sha256`. An installed older
   lumap then offers the update.

If step 2 does not wait and the release just appears, the reviewer was not set.

## To check on the real rig

Nothing on the wall. On the show computer: an older installed lumap finds 0.17.0 and updates.

## Least sure of

- `inputs.release_version` in the top-level `concurrency` is taken to be empty on a push, a pull
  request and the merge queue, which leaves those groups and their cancelling as they were.
- `github.event.repository.fork` is taken to be in the payload of a run started by hand.
- `git ls-remote origin` without saved credentials works because the repository is public. If it
  is ever made private this step fails and nothing is published.
- A release run waiting for approval holds its group: a second release run on main waits behind
  it until the first is approved, rejected or cancelled.
- Old runs keep the old workflow. The newest release is 0.15.0 while main says 0.16.0 (its runs
  have been red), so until this is on main a green run there, or a green **re-run** of an old
  one, still publishes 0.16.0 without asking. Do not re-run old runs on main.
- The website is published by the merge, not by the release: `site/index.html` says 0.17.0 while
  the download button still gives the older installer, until the release is out.

## Left on the to-do

The owner's settings, the second reading, `CODEOWNERS`, and build split from publish in
`release.yml` and `pages.yml`. No page of `docs/nav.json` changed, so the generated site pages
need nothing for this.
