# Setup

Run these commands at the top of your repo. Examples use a made-up town library.

- [Prerequisites](#prerequisites)
- [Guided setup and init](#guided-setup-and-init)
- [Agent file lines](#agent-file-lines)
- [Skill for other agents](#skill-for-other-agents)
- [Write a decision and cite it](#write-a-decision-and-cite-it)
- [When a decision changes](#when-a-decision-changes)
- [Existing projects and migrations](#existing-projects-and-migrations)
- [Folders and tests beside code](#folders-and-tests-beside-code)
- [The pre-commit hook](#the-pre-commit-hook)
- [Run it in CI](#run-it-in-ci)
- [Beads](#beads)
- [Undo it](#undo-it)
- [Pin the version](#pin-the-version)

## Prerequisites

For `cargo install precedent --locked`, install Rust 1.88 or newer from [rustup.rs](https://rustup.rs) and a C compiler:

- Mac: `xcode-select --install`
- Debian/Ubuntu: `build-essential`
- Fedora: `gcc`
- Alpine: `build-base`

Cargo and the install script put `precedent` in `~/.cargo/bin`. Open a new terminal and run `precedent --version` to verify your `PATH`.

## Guided setup and init

In a terminal at the top of a new git repo, run `precedent`. It lists what setup will add (`precedent.toml` for settings, `DECISIONS.md` for decisions, `.git/hooks/pre-commit`, optional beads, and the Claude Code skill if `~/.claude` exists) and asks once: `Enter` to set up, `c` to choose, `n` to cancel. It never replaces existing files. When `bd` is missing and Homebrew is available, a separate prompt asks before running `brew install beads`.

For scripts and agents, run `precedent init` instead. It asks no questions, guesses the repo layout, writes `precedent.toml` and `DECISIONS.md` (if missing), sets up beads on the first run when `bd` is installed, and adds `precedent check` to `.git/hooks/pre-commit`.

Example output in a repo with `PRODUCT.md`, `src`, and `tests`, without `bd`:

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

Check `precedent.toml` and fix any wrong paths, then run `precedent check`. See [Commands](commands.md#init) for flags.

## Agent file lines

Some agent sessions never load a skill. Add these two lines to `AGENTS.md` or `CLAUDE.md` (using your own decisions file name):

```markdown
- Before you change a file, search it and the tests that cover it for `§`, even if you won't run them. `§7` is the entry headed `## 7.` in `DECISIONS.md`. Search the whole file for that heading and read the entry first: a long file gets cut short when you print it. If your change would undo it, leave the change out and say which entry.
- If a test that cites a decision fails, read the entry before you touch the test.
```

If `precedent check` scans that agent file (for example with `code = ["."]`), replace `7` in both places with a decision number your file has, then run `precedent check`.

<details>
<summary>Full snippet for repos without the skill</summary>

```markdown
## Decisions

This repo uses precedent. The rules are in `PRODUCT.md`, and why they hold is in `DECISIONS.md`.

- Before you change a file, search it and the tests that cover it for `§`, even if you won't run them. `§7` is the entry headed `## 7.` in `DECISIONS.md`. Search the whole file for that heading and read the entry first: a long file gets cut short when you print it. If your change would undo it, leave the change out and say which entry.
- If a test that cites a decision fails, read the entry before you touch the test.
- When a decision changes, rewrite its entry and its date. Don't add a second one. Then update the rules that cite it.
- Never add a decision without a yes from the user, someone the user asked to decide, or the guide the rules file names, if it names one. Only the user can change a decision the user made.
- Cite a decision in code only where someone might undo it by mistake, with the reason beside it.
- Before you hand over, run `precedent check`. Then run `precedent impact` and reread what it lists. If you work on main, run both before you commit.
```

</details>

## Skill for other agents

For Codex, Cursor, GitHub Copilot, Gemini CLI, OpenCode, and [other agents](https://skills.sh/docs), or to install per project:

```sh
npx skills add dariye/precedent
```

Use `-g` to install for all projects. `npx skills` is a separate tool requiring Node.js 22.20 or newer; set `DISABLE_TELEMETRY=1` to disable its telemetry. Re-running it replaces the skill folder and drops any local edits.

For Claude Code without Node, run `precedent skill install` (installs to `~/.claude/skills/precedent`, then type `/precedent`).

Only install from `precedent skill install` or `npx skills add dariye/precedent`. The skill contains no scripts and never asks an agent to fetch one.

## Write a decision and cite it

Add an entry to `DECISIONS.md` with a number, a title, a bold choice, and a `YYYY-MM-DD` date:

```markdown
## 1. Loan length: **21 days**

Decided 2026-03-04. Most members need more than two weeks to finish a book.
**Refused:** 14 days, and no limit.
```

Cite it in `PRODUCT.md`:

```markdown
- A loan lasts 21 days (§1).
```

Cite it in code (`src/loans.py`) with the reason beside it:

```python
LOAN_DAYS = 21  # §1: two weeks is too short to finish most books
```

Cite it in tests (`tests/test_loans.py`):

```python
from src.loans import LOAN_DAYS


def test_loan_length():
    assert LOAN_DAYS == 21  # §1
```

Run `precedent check`:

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

Cite only what someone might undo by mistake. On Mac (US or ABC layout), press Option+6 to type `§`.

## When a decision changes

Rewrite the entry in place. On a branch that changes `§1` to 28 days:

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

`check` still passes because `§1` still exists. `impact` lists the files still using 21. Changing a code file also lists every other decision that file cites.

## Existing projects and migrations

Run `precedent init`, install the skill, and tell your agent: "This project already exists. Find the decisions in it."

The skill scans docs, tests, and commits and presents up to ten candidates. You keep, edit, or drop each one. Dropped items go into `precedent/dropped.md` so later rounds skip them unless their source changes or a new goal touches them.

For a migration, it asks what is changing and what ends it, then sorts kept items into: must stay the same, changes on purpose, or undecided (`**Proposed**` in `PRODUCT.md`). At the end it offers to add the two [agent file lines](#agent-file-lines).

If your files already use `§` for contracts or laws, put a space after it (`§ 4`) and write "sections" instead of `§§`, or add those paths to `ignore` in `precedent.toml`.

If you keep the skill inside the repo and `code` covers it (such as `code = ["."]`), add its folder (for example `.claude/skills/precedent`) to `ignore` so its example citations don't fail `check`.

## Folders and tests beside code

If you add `PRODUCT.md`, an `rfcs` folder, or new code or test folders later, add them to `precedent.toml`. `check` skips unlisted paths.

For tests beside code, add a filename pattern to `tests` in `precedent.toml`, such as `tests = ["*_test.go"]`. `*` matches any characters. `init` detects common patterns in Go, JavaScript, TypeScript, and Python. See [Reading files](reading-files.md#tests-beside-the-code).

## The pre-commit hook

`init` adds a marked block to `.git/hooks/pre-commit` that stops commits when `precedent check` fails. If the hook cannot be edited safely, `init` leaves it alone and prints what to do.

- The hook checks files on disk, not staged contents. It warns when tracked files have unstaged changes.
- If `precedent` is not on `PATH` or the branch has no `precedent.toml`, the hook prints a note and lets the commit through.
- Hooks are local to a checkout; run `precedent init` in fresh clones, or add [CI](#run-it-in-ci).

### With pre-commit, lefthook, or husky

These tools manage hooks from their own config (`pre-commit` and `lefthook` overwrite `init`'s block; `init` leaves `husky` hooks untouched). Configure them to run `precedent check`:

`.pre-commit-config.yaml`:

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

`lefthook.yml`:

```yaml
pre-commit:
  commands:
    precedent:
      run: precedent check
```

`.husky/pre-commit`:

```sh
precedent check
```

These stop the commit if `precedent` is missing.

## Run it in CI

CI is optional. `precedent init --ci` writes `.github/workflows/precedent.yml` (GitHub Actions only). Commit the file.

The workflow installs the version of `precedent` that generated it, runs `precedent check`, and on pull requests prints `precedent impact` in the log and step summary (never failing the job). The job is named `precedent`; require it in your branch rules if you want it to block merges.

`init --ci` never overwrites files, follows links, or edits existing workflows. It skips writing and explains why when:

- a `.yml` or `.yaml` file in `.github/workflows` already contains `precedent check` outside a comment (checks hidden behind a script or `make`, or after a quoted ` #`, are not detected)
- `.github/workflows/precedent.yml` already exists without running the check
- the current folder is not a git repo root
- a workflow file cannot be read
- git cannot determine a safe branch name

Branch selection uses `origin/HEAD` if that branch exists, else `main` or `master`, else the current branch. `init --ci` prints the branch it chose. For a `main` branch, it writes:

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

For any main branch other than `main` or `master`, `init --ci` adds a `git remote set-head origin <branch>` step before "List what to reread". If you rename your default branch later, update both `branches:` and that step.

README badge (replace `OWNER/REPO`):

```markdown
[![precedent](https://github.com/OWNER/REPO/actions/workflows/precedent.yml/badge.svg)](https://github.com/OWNER/REPO/actions/workflows/precedent.yml)
```

## Beads

[Beads](https://github.com/gastownhall/beads) is an optional local task tracker. With beads, `precedent impact` lists open tasks that cite a changed decision.

- **Add during first setup:** `precedent` (in a terminal) offers to set up beads, and asks before running `brew install beads` if `bd` is missing and Homebrew is available. `precedent init` sets up beads automatically on the first run when `bd` is installed, keeping `.beads` out of git.
- **Skip:** `precedent init --tracker none`
- **Add later:** install `bd`, then run `precedent init --tracker beads` (`--beads` also works).
- **Remove:** delete `.beads` and remove the Beads lines from `.git/info/exclude`.

## Undo it

Delete `precedent.toml` and remove the `precedent` block from `.git/hooks/pre-commit`. Also delete `DECISIONS.md` (if `init` created it), `.github/workflows/precedent.yml` (if `init --ci` created it), and `.beads` plus the Beads lines in `.git/info/exclude` (if beads was set up).

## Pin the version

With [mise](https://mise.jdx.dev), run `mise use github:dariye/precedent@0.3.0` to pin the version in `mise.toml`. Keep mise active in the shell where you commit so the hook finds `precedent`.
