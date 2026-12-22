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

`tests/site/test_release_publish.py`, added by the second reading. CI's Website job and `cargo xtask
ci` run it with the rest of that folder: `python3 -m unittest discover -s tests/site -p "test_*.py"`.
What the writer ran before it existed, 2026-12-22:

- `python3 -c "import yaml; yaml.safe_load(open('.github/workflows/ci.yml'))"`, and the same for
  `release.yml`: both load. `actionlint` is not installed here, so it was not run.
- The publish step's own script, taken out of `ci.yml` and run with `bash -e` against stand-ins
  for `gh` and `git`: the right version reaches `gh release create` with the installer, the zip,
  both `.sha256` files and `lumap-Setup.exe`; a wrong version, the right one with a `v`, a value with shell code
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

To release 0.16.1, once it is merged and you want it out (delete the seven old runs first: see
"Second reading"):

1. **Actions** > **Build lumap** > **Run workflow**, branch `main`, type `0.16.1`, press **Run
   workflow**.
2. When the checks are green the run says it is waiting. That is the release waiting for you:
   nothing is public yet. **Review deployments** > tick `release` > **Approve and deploy**, or
   **Reject** to stop it.
3. **Releases** shows `lumap 0.16.1` with five files, two of them `.sha256`. An installed older
   lumap then offers the update.

If step 2 does not wait and the release just appears, the reviewer was not set.

## To check on the real rig

Nothing on the wall. On the show computer: an older installed lumap finds 0.16.1 and updates.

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
- The website is published by the merge, not by the release: `site/index.html` says the new version while
  the download button still gives the older installer, until the release is out.

## Left on the to-do

The owner's settings, the second reading, `CODEOWNERS`, and build split from publish in
`release.yml` and `pages.yml`. No page of `docs/nav.json` changed, so the generated site pages
need nothing for this.

## Second reading 2026-12-22

By an agent that did not write the change. Nothing ran on GitHub; no release, run or setting was
touched.

### Looked up in GitHub's documentation

- `inputs` exists only in a run started by hand or a reusable workflow, and a property that does not
  exist is an empty string. `inputs` is allowed in the top-level `concurrency`. So on a push, a pull
  request and the merge queue the group is the old one and `cancel-in-progress` is true, as before.
  The page does not show this exact case; it follows from those three sentences.
  <https://docs.github.com/en/actions/reference/workflows-and-actions/contexts>,
  <https://docs.github.com/en/actions/reference/workflows-and-actions/expressions>
- `github.event.repository.fork`: GitHub's page for the `workflow_dispatch` event lists only
  `inputs`, `ref` and `workflow`, not `repository`. The example payload kept by octokit has
  `repository.fork: false`. Were it missing, the job would still run here, and a fork would only not
  be stopped from releasing to itself.
  <https://docs.github.com/en/webhooks/webhook-events-and-payloads#workflow_dispatch>,
  <https://github.com/octokit/webhooks/blob/main/payload-examples/api.github.com/workflow_dispatch/payload.json>
- A missing environment is created by the run, and "will not have any protection rules or secrets
  configured". As the writer said.
  <https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments>

No assumption was wrong, so the workflow's conditions stay as written.

### Every way the publish job could run without a person typing the version

- Push, merge, pull request, merge queue: stopped by the `if:`. A schedule, a tag and
  `workflow_call` are not in the file's `on:`.
- A program: anybody or anything with write access, an agent included, can start the run through
  the API and send the version. Only the environment's reviewer stands in the way, and a program
  that holds the owner's own sign-in may be able to approve that too.
- Somebody with write access can change a workflow on a branch of their own; nothing here stops
  that.
- A re-run of a release run keeps the version typed the first time. It asks the reviewer again and
  is refused if the release or the tag exists.
- **A re-run of an old run on main is not covered.** It uses the old commit's workflow file, which
  has no typed version and no environment, and GitHub allows it for 30 days
  (<https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs>).
  What still protects: it must go green, and the old script stops when that version already has a
  release. All old runs that are green now are for released versions or are past the 30 days. Seven
  that are not green are for versions never released: 0.16.0 (runs 50656650101, 50541511603,
  50537749519, 50534076662, 50525118341, 50411812256) and 0.11.0 (49127781261). The old script also
  passes `--latest`, so one of the six going green would publish 0.16.0 as the latest, instead of
  0.16.1 or after it is out, and put the older version on the website's button. The cure is the
  owner's, before anything else: delete those seven runs. The last can be re-run until
  about 2027-01-19.
- Until this change is on main, a green push to main still publishes 0.16.0 by itself.

### Half a release

`gh release create` with files makes a draft, uploads, then publishes
(<https://cli.github.com/manual/gh_release_create>). If an upload fails, gh's source shows it trying
to delete the draft; if the machine dies, the draft can stay. GitHub's latest release is never a
draft (<https://docs.github.com/en/rest/releases/releases>), so the website and the updater keep
giving the older version. The new run was refused with "already released", which was not true of a
draft. It now says that it is a draft and to delete it and start again. It does not delete it by
itself: a person may have written it.

### What a visitor gets between the merge and the release

The page's What's new card and the docs name the new version. The button says "Download for
Windows"; `site/app.js` asks GitHub for the latest release, so the button gives the older installer
and the line under it says the older version and its size (without scripts, the fixed link gives the
same older installer and no version is shown). Nothing is broken, but the page describes things the
download does not have. That is so today: main says 0.16.0 and the newest release is 0.15.0.
CONTRIBUTING now says to release soon after the merge.

### Checked and left as it was

`needs`, `permissions` (only `contents: write`, only on this job), the uploaded files and both
`.sha256` files are unchanged. The typed value reaches the shell only as `$ASKED`, quoted; the
publish script has no `${{ }}` in it. The other `${{ }}` in `run:` lines are the version from
Cargo.toml, a matrix value and the run's number, none of them typed. Both files load as YAML, and
actionlint 1.7.12 with shellcheck finds nothing in either.

Release runs share one group: GitHub keeps one waiting behind the one that runs, so a third started
meanwhile replaces the second, which had not begun to publish.

### For the lane

No Rust changed, so nothing can fail to compile. Run
`python3 -m unittest discover -s tests/site -p "test_*.py"` first (32 passed here on Linux). Most
likely to surprise: the first real release run (does it wait for approval), `gh release view
--json isDraft` seeing a draft with the job's token, and `git ls-remote` without credentials.
