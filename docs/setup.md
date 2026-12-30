# Set up

Run these at the top of your repo. The examples are from a made-up town library.

- [What init does](#what-init-does)
- [Existing projects and migrations](#existing-projects-and-migrations)
- [Add folders later](#add-folders-later)
- [Tests beside the code](#tests-beside-the-code)
- [The hook](#the-hook)
- [Write a decision and cite it](#write-a-decision-and-cite-it)
- [When a decision changes](#when-a-decision-changes)
- [Run it in CI](#run-it-in-ci)
- [Undo it](#undo-it)
- [Optional](#optional)

## What init does

After installing, open a new terminal and run `precedent --version` to check that your shell finds it.

In a terminal at the top of a new repo, typing `precedent` shows what setup would write and asks once before writing anything (`Enter` sets up, `c` chooses, `n` cancels). It runs `precedent init` and, when `~/.claude` is there with no precedent skill yet, `precedent skill install`. For other agents, run `npx skills add dariye/precedent`. When `bd` isn't installed and Homebrew is available, it asks a separate question before running `brew install beads`.

`precedent init` does the repo setup without questions, for scripts, agents and anyone who prefers a direct command. It guesses where things are, writes `precedent.toml`, sets up beads on the first run when `bd` is installed (`--tracker none` leaves beads out), and adds `precedent check` to your pre-commit hook. It never replaces a file. This made-up repo has `PRODUCT.md`, `src` and `tests`, without `bd` installed:

```console
$ precedent init
Wrote
  ✓ DECISIONS.md           empty, for your decisions
  ✓ precedent.toml         says what gets checked
      rules      PRODUCT.md
      decisions  DECISIONS.md
      code       src
      tests      tests
  ✓ .git/hooks/pre-commit  runs precedent check before each commit

Not found
  - an rfcs folder         if you add one, list it in precedent.toml

Note
  - Beads isn't installed. Install it from https://github.com/gastownhall/beads, then run precedent init --tracker beads.

Next
  1. Read precedent.toml and correct anything it got wrong.
  2. Run precedent check.
  3. CI is optional. precedent init --ci adds a GitHub Actions workflow, which checks what the hook can't: other clones, pull requests and cloud sessions.
  4. Add the two lines at https://github.com/dariye/precedent/blob/main/skill/references/formats.md#a-line-for-the-projects-agent-file to your agent file, such as AGENTS.md, so an agent that never loads the skill still reads a decision before it changes the code.
  5. Write a decision and cite it where the code relies on it: https://github.com/dariye/precedent/blob/main/docs/setup.md#write-a-decision-and-cite-it
```

`precedent.toml` lists what gets checked. Fix what `init` guessed wrong. Then run `precedent check`. [Commands](commands.md#init) has more.

Add these two lines to `AGENTS.md`, or whichever file your agent reads (if `check` scans that file, replace `7` in both places with a decision number your `DECISIONS.md` has):

```markdown
- Before you change a file, search it and the tests that cover it for `§`, even if you won't run them. `§7` is the entry headed `## 7.` in `DECISIONS.md`. Search the whole file for that heading and read the entry first: a long file gets cut short when you print it. If your change would undo it, leave the change out and say which entry.
- If a test that cites a decision fails, read the entry before you touch the test.
```

## Existing projects and migrations

For a project that already has code, run `precedent init`, give your agent the skill, and say: "This project already exists. Find the decisions in it."

The skill reads the docs, tests and commit messages, and shows you up to ten things that look like decisions. You keep, change or drop each one, and only what you keep becomes a decision. What you drop is listed in `precedent/dropped.md`. A later round leaves it out, unless its source changed or a new goal touches it.

For a migration, it also asks what is changing and what ends it, and puts first what the change threatens. You sort each one you don't drop: it must stay the same, it changes on purpose, or it isn't decided yet.

At the end it offers to add two lines to your `AGENTS.md`, or another file your agent reads, so that an agent which never loads the skill still reads a decision before it changes the code. It adds them only on a yes.

If your code already uses `§` for something else, such as a contract, `check` reads it as a citation. Put a space after the sign, as in `§ 4`, and write "sections" for `§§`. Or list those files under `ignore` in `precedent.toml`, and `check` won't read them at all.

The skill's own examples cite decisions your repo doesn't have. If the skill is installed in the project and `code` covers its folder, as `code = ["."]` does, add that folder, such as `.claude/skills/precedent`, to `ignore`.

## Add folders later

If you add `PRODUCT.md`, an RFC folder, or a code or test folder later, add its line to `precedent.toml` too. `check` doesn't read what isn't listed.

## Tests beside the code

For tests beside the code, add a name pattern such as `*_test.go` to the `tests` line in `precedent.toml`. `*` stands for any characters. `init` adds the usual ones. [Reading files](reading-files.md#tests-beside-the-code) has the detail.

## The hook

If `init` added the hook, a commit now stops when `check` fails. If `init` can't change your hook safely, it leaves the hook alone and says what to do.

The hook checks your files as they are on disk, not what is staged, so it can pass a commit that leaves out a fix or a new file. It says so when a tracked file has changes that aren't staged. A check in CI catches what a commit left out.

The hook needs `precedent` on your PATH. If it isn't there, or the branch has no `precedent.toml`, the hook says nothing was checked and lets the commit through.

The hook is only in your copy of the repo, so run `precedent init` in each fresh clone. [A check in CI](#run-it-in-ci) covers what the hook can't: clones where it wasn't run, pull requests and cloud sessions.

### With pre-commit, lefthook or husky

These tools run the hooks from their own config. When pre-commit or lefthook installs its hooks again, `init`'s block is gone without a word, and `init` leaves husky's hooks alone. So have the tool run `precedent check`.

pre-commit, in `.pre-commit-config.yaml`:

```yaml
repos:
  - repo: local
    hooks:
      - id: precedent
        name: precedent check
        entry: precedent check
        language: system
        pass_filenames: false
        always_run: true
```

lefthook, in `lefthook.yml`:

```yaml
pre-commit:
  commands:
    precedent:
      run: precedent check
```

husky, a line in `.husky/pre-commit`:

```sh
precedent check
```

Unlike `init`'s block, these stop the commit when `precedent` isn't installed.

## Write a decision and cite it

A decision says what was chosen and why. Add one to `DECISIONS.md`:

```markdown
## 1. Loan length: **21 days**

Decided 2026-03-04. Most members need more than two weeks to finish a book.
**Refused:** 14 days, and no limit.
```

It needs a number, a title, a choice in bold and a date.

A rule in `PRODUCT.md` cites it:

```markdown
- A loan lasts 21 days (§1).
```

Code cites it, with the reason beside it, in `src/loans.py`:

```python
LOAN_DAYS = 21  # §1: two weeks is too short to finish most books
```

So does a test, in `tests/test_loans.py`:

```python
from src.loans import LOAN_DAYS


def test_loan_length():
    assert LOAN_DAYS == 21  # §1
```

```console
$ precedent check
Scanned
  PRODUCT.md      1 citation
  DECISIONS.md    0 citations   1 decision
  src             1 citation    1 file
  tests           1 citation    1 file
Ignored nothing.
Left out nothing.
Not listed in precedent.toml: rfcs, ignore.

✓ The links and records hold up. 0 errors, 0 warnings.
```

Cite a decision only where someone might undo it by mistake. Most code cites nothing. To type `§` on a Mac with the US or ABC layout, press Option+6. Otherwise copy it from here.

## When a decision changes

Rewrite its entry. Here, with the work committed on main, a branch changes the loan to 28 days:

```console
$ precedent impact
Compared with d536451, where this branch left main.
Changed: §1

§1 changed: Loan length
  code
    src/loans.py:1
  tests
    tests/test_loans.py:5
  records
    PRODUCT.md:3

Changed: §1
1 decision changed, cited in 3 places. Check that each place still holds.

What this branch changed cites no other decision.
```

`check` still passes. The places `impact` lists still say 21. If you change a code file, `impact` also lists every other decision that file cites. The places for §1 stay listed after you fix them.

## Run it in CI

CI is optional, and a project that only runs on your machine needs none. `precedent init --ci` writes `.github/workflows/precedent.yml`, on the first run or any later one. Without `--ci`, `init` writes no workflow. Commit the file it writes. It works on GitHub Actions only, and it runs `precedent check`. On pull requests it also prints `precedent impact` in the log and on the summary page, in a step that never fails the job. It installs one release, so a newer one can't change your results until you change the version in the address.

The job is called `precedent`. A failing job stops a merge only when your branch rules require it.

`init --ci` never writes over a file or through a link, and never edits a workflow. It writes nothing and says why when:

- a `.yml` or `.yaml` file in `.github/workflows` already holds `precedent check` outside a comment. A check run through a script or `make` isn't seen, so you then get a second one. A `#` after a space that isn't a comment, such as a quoted one, can also hide a check later on the same line, as in `sed -e's/ #.*//' f && precedent check`. The cost is again a second workflow.
- `.github/workflows/precedent.yml` is there and doesn't run the check.
- the folder is inside a bigger git repo, or isn't in one.
- a workflow there can't be read.
- git can't tell which branch is the main one, or its name can't be written safely into a workflow.

The branch in the file is the one `origin/HEAD` names, when that branch exists, or else `main` or `master` if there is one, or else the current branch. `init` prints the name, so change it if it isn't your main branch. This is the file for a main branch called `main`:

```yaml
name: precedent

on:
  pull_request:
  push:
    branches: ['main']

permissions:
  contents: read

jobs:
  precedent:
    runs-on: ubuntu-latest
    timeout-minutes: 10
    steps:
      # actions/checkout v7.0.1, pinned to its commit
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
        with:
          persist-credentials: false
          # impact compares with where the branch left main, so it needs the history.
          fetch-depth: 0
      - name: Install precedent
        run: |
          curl --proto '=https' --tlsv1.2 -LsSf https://github.com/dariye/precedent/releases/download/v0.3.0/precedent-installer.sh | sh
          echo "$HOME/.cargo/bin" >> "$GITHUB_PATH"
      - name: List what to reread
        if: ${{ !cancelled() && github.event_name == 'pull_request' }}
        continue-on-error: true
        # The list holds names from the repo, so no command is read in it, and the fence is
        # longer than any in it.
        run: |
          list=$(precedent impact 2>&1) || true
          fence='```'
          while [[ $list == *"$fence"* ]]; do fence+='`'; done
          token=$(openssl rand -hex 16)
          echo "::stop-commands::$token"
          printf '%s\n' "$list"
          echo "::$token::"
          printf '%s\n' "${fence}text" "$list" "$fence" >> "$GITHUB_STEP_SUMMARY"
      - name: Check
        run: |
          token=$(openssl rand -hex 16)
          echo "::stop-commands::$token"
          status=0
          precedent check || status=$?
          echo "::$token::"
          exit "$status"
```

For a main branch with another name, `init --ci` writes that name, and adds a step that runs `git remote set-head origin <branch>` before "List what to reread". If you change the branch under `branches`, or your main branch's name later, make that step match: it names the branch, and `main` and `master` need none.

To show a badge, add this to your README, with your own owner and repo:

```markdown
[![precedent](https://github.com/OWNER/REPO/actions/workflows/precedent.yml/badge.svg)](https://github.com/OWNER/REPO/actions/workflows/precedent.yml)
```

## Undo it

To undo `init`, delete `precedent.toml` and the block marked `precedent` in your pre-commit hook. Delete `DECISIONS.md` too if `init` wrote it, and `.github/workflows/precedent.yml` if `init --ci` wrote it. If beads was set up, delete `.beads`, the Beads lines in `.git/info/exclude` and `[beads]` in `.git/config`.

## Optional

**Pin the version for a project.** With [mise](https://mise.jdx.dev), `mise use github:dariye/precedent@0.3.0` writes the version to the project's `mise.toml`, so everyone who uses mise runs the same one. The hook runs the `precedent` on your PATH, so mise has to be active where you commit.

**Track tasks.** On a first setup in the main checkout, `precedent init` sets up [beads](https://github.com/gastownhall/beads), a task tracker, when `bd` is installed, keeping its files out of git. `precedent init --tracker none` leaves beads out, and `precedent init --tracker beads` sets it up later (`--beads` still works too). If `bd` is missing, `init` prints how to install it and never downloads it itself.
