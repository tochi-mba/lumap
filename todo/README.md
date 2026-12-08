# The to-do list

lumap's shared list of work to do, made for several agents (Claude sessions in their own
worktrees, and people) working at once. Every task is one file here; who is on what is a claim
kept outside the branches, so it is seen everywhere at once. `scripts/todo.py` does all of it.

## Using it

```text
python scripts/todo.py list            # every task, first things first, and who has it
python scripts/todo.py list --free     # only the ones free to take
python scripts/todo.py next --claim    # take the first free task (and print it)
python scripts/todo.py claim <id>      # take a given task; refused if someone has it
python scripts/todo.py show <id>       # one task in full, with its claim
python scripts/todo.py release <id>    # give it back, unfinished
python scripts/todo.py done <id>       # delete its file (commit that with the work)
python scripts/todo.py add <id> --title "..." --area lab --priority 2 --body "..."
python scripts/todo.py check           # what CI runs
```

Claims are made in your name: `--owner`, else `$LUMAP_TODO_OWNER`, else your branch. Set
`LUMAP_TODO_OWNER` to something a person can recognise (a session's name).

## The rules

1. **Claim before you start.** `claim` is atomic: when two agents ask for the same task at the
   same moment, one gets it and the other is told who has it. Do not work on a task someone
   else holds; pick another (`next --claim` does that for you).
2. **Finish it in the change that does it.** `done <id>` deletes `todo/<id>.md` and takes
   it out of other tasks' `depends`; commit all of that with the work, so the task closes when that change reaches `main`. Do not keep
   done tasks around: git history is the record.
3. **Add what you find.** Work you notice and will not do now becomes a task (`add`), in the
   change you are making. One task per file means two branches adding tasks never conflict.
4. **Give back what you drop.** `release` a task you stop on, and say in its file what you
   learned, if anything, in the same commit.
5. **Read before you take.** A task names the files it touches; if another task you can see
   is claimed and touches the same files, coordinate with whoever holds it first.

## A task file

```markdown
---
id: lab-preview-route
title: POST /lab/preview shows a picture, photographs it and clears it in one call
status: open
priority: 2
area: lab
files: [crates/lumap-app/src/editor/lab/mod.rs]
depends: []
added: 2026-12-08
---
What is wanted and why, and what done looks like (tests, docs).
```

- `id`: lower-case words joined by `-`, the same as the file's name. Never reused.
- `status`: `open`, or `blocked` (say why in the text). There is no `done`: a done task is
  deleted.
- `priority`: 1 (do first), 2, or 3.
- `area`: a word to filter by: `lab`, `scan`, `record`, `render`, `ui`, `ambient`, `site`...
- `files`: paths that exist, so CI catches a task that went stale.
- `depends`: tasks that must be done first; a task waiting on one cannot be claimed.
- ASCII only.

## How it works

- `list` reads the tasks on `main` as well as this checkout's, so a branch cut weeks ago still
  sees what was added since, and a task `main` has deleted is done even if this branch still
  has its file.
- A claim is `<git common dir>/lumap-todo/claims/<id>.json`, shared by every worktree of
  this clone, made with an exclusive create. It names the owner, branch, worktree and time. A
  claim is stale, shown as such and free to take, once its worktree is gone or after 7 days.
- Claims are per clone: an agent on another machine or in the cloud cannot see this
  machine's. There, the branch or pull request that does the task is how others know.
