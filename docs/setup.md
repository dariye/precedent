# Setup

Run these commands at the top of your repo. The examples come from a made-up town library.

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

To install with `cargo install precedent --locked`, you need Rust 1.88 or newer from [rustup.rs](https://rustup.rs) and a C compiler:

- Mac: `xcode-select --install`
- Debian or Ubuntu: `build-essential`
- Fedora: `gcc`
- Alpine: `build-base`

Cargo and the install script put `precedent` in `~/.cargo/bin`. Open a new terminal and run `precedent --version` to check that your shell finds it. If an agent or script can't find `precedent`, add `~/.cargo/bin` to its `PATH`.

## Guided setup and init

In a terminal at the top of a new git repo, run `precedent`. It shows what setup will add (`precedent.toml` for your settings, `DECISIONS.md` for your decisions, your pre-commit hook (usually `.git/hooks/pre-commit`), beads and the Claude Code skill when `~/.claude` is there with no precedent skill yet) and asks once: `Enter` to set up, `c` to choose or `n` to cancel. Files you already have won't be replaced. When `bd` isn't installed yet and Homebrew is available, a separate question asks before running `brew install beads`.

In a script or an agent, run `precedent init` instead. It never asks anything. It guesses where your files are, writes `precedent.toml` and an empty `DECISIONS.md` if you don't have one, sets up beads on the first run when `bd` is installed and adds `precedent check` to your pre-commit hook (usually `.git/hooks/pre-commit`).

Here is what `precedent init` prints in a repo with `PRODUCT.md`, `src` and `tests`, without `bd` installed:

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

Read `precedent.toml` and fix anything it guessed wrong, then run `precedent check`. See [Commands](commands.md#init) for its flags.

## Agent file lines

Some agent sessions never load a skill. Add these two lines to `AGENTS.md` or `CLAUDE.md`, using your own decisions file name:

```markdown
- Before you change a file, search it and the tests that cover it for `§`, even if you won't run them. `§7` is the entry headed `## 7.` in `DECISIONS.md`. Search the whole file for that heading and read the entry first: a long file gets cut short when you print it. If your change would undo it, leave the change out and say which entry.
- If a test that cites a decision fails, read the entry before you touch the test.
```

If `precedent check` scans that agent file (for example when `code = ["."]`), replace `7` in both places with a decision number your file already has, then run `precedent check`.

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

For Codex, Cursor, GitHub Copilot, Gemini CLI, OpenCode and [other agents](https://skills.sh/docs), or to install the skill per project, run:

```sh
npx skills add dariye/precedent
```

Pass `-g` to install it for all your projects. `npx skills` is a separate tool that needs Node.js 22.20 or newer and sends its own telemetry unless you set `DISABLE_TELEMETRY=1`. Run it again after you update precedent. That replaces the skill folder, so any edits or files you added there are lost.

For Claude Code without Node, run `precedent skill install` to put the skill in `~/.claude/skills/precedent`, then type `/precedent`.

Install the skill only from `precedent skill install` or `npx skills add dariye/precedent`. A skill named precedent under another owner isn't this one. The skill holds no scripts and never tells an agent to fetch one.

## Write a decision and cite it

Add an entry to `DECISIONS.md`. It needs a number, a title, a choice in bold and a `YYYY-MM-DD` date:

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

Cite it in a test (`tests/test_loans.py`):

```python
from src.loans import LOAN_DAYS


def test_loan_length():
    assert LOAN_DAYS == 21  # §1
```

If any of these files or folders are new, list them in `precedent.toml` first: `rules = "PRODUCT.md"`, `code = ["src"]` and `tests = ["tests"]`. `check` skips what isn't listed.

Then run `precedent check`:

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

Cite a decision only where someone might undo it by mistake. Most code cites nothing. On a Mac with the US or ABC layout, press Option+6 to type `§`.

## When a decision changes

Commit your work on main, then make a branch and rewrite the entry in place. Here the branch changes `§1` to 28 days:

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

`check` still passes because `§1` still exists, even though the files `impact` lists still say 21. If you change a code file, `impact` also lists every other decision that file cites. The places for `§1` stay listed after you update them.

## Existing projects and migrations

For a project that already has code, run `precedent init`, install the skill and tell your agent: "This project already exists. Find the decisions in it."

The skill reads your docs, tests and commit messages, then shows up to ten things that look like decisions. You decide whether to keep, change or drop each one, and only the ones you keep become decisions. Anything you drop goes into `precedent/dropped.md`, so later rounds skip it unless its source changes or a new goal touches it.

For a migration, the skill also asks what you're changing and how you'll know it's finished. It lists first what the change could break. You sort each item you keep into one of three groups: it must stay the same, it changes on purpose or it isn't decided yet (marked `**Proposed**` in `PRODUCT.md`). At the end, the skill offers to add the two [agent file lines](#agent-file-lines) and adds them only if you say yes.

If your files already use `§` for something else, such as a contract or a law, put a space after the sign (`§ 4`) and write "sections" instead of `§§`. Or add those files to `ignore` in `precedent.toml` so `check` skips them.

If you keep the skill inside your repo and `code` covers its folder (as `code = ["."]` does), add that folder (such as `.claude/skills/precedent`) to `ignore`. Otherwise its example citations will fail `check`.

## Folders and tests beside code

If you add `PRODUCT.md`, an `rfcs` folder or new code or test folders later, add them to `precedent.toml`. `check` skips anything that isn't listed there.

When your tests live beside your code, add a filename pattern such as `*_test.go` to `tests` in `precedent.toml`. `*` matches any characters. `init` detects the usual patterns in Go, JavaScript, TypeScript and Python. See [Reading files](reading-files.md#tests-beside-the-code) for the full rules.

## The pre-commit hook

`init` adds a marked block to your pre-commit hook (usually `.git/hooks/pre-commit`) that stops a commit when `precedent check` fails. If `init` can't edit your hook safely, it leaves the hook alone and tells you what to do.

- The hook checks your files as they are on disk, not what is staged, so it can pass a commit that leaves out a fix or a new file. It warns you when a tracked file has unstaged changes. A check in CI catches what a commit leaves out.
- If `precedent` isn't on your `PATH` or the branch has no `precedent.toml`, the hook prints a note and lets the commit through.
- Git hooks live only in your local clone. Run `precedent init` in each fresh clone, or add [CI](#run-it-in-ci) to cover other clones, pull requests and cloud sessions.

### With pre-commit, lefthook or husky

These tools manage hooks from their own config. `pre-commit` and `lefthook` overwrite `init`'s block when they reinstall hooks, and `init` leaves `husky` hooks alone. Configure your tool to run `precedent check` instead.

In `.pre-commit-config.yaml`:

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

In `lefthook.yml`:

```yaml
pre-commit:
  commands:
    precedent:
      run: precedent check
```

In `.husky/pre-commit`:

```sh
precedent check
```

Unlike `init`'s block, these stop the commit if `precedent` isn't installed.

## Run it in CI

CI is optional. `precedent init --ci` writes `.github/workflows/precedent.yml` for GitHub Actions, on the first run or a later one. Commit that file.

The workflow installs the version of `precedent` that generated it, so a newer release can't change your results until you bump the version in the URL. It runs `precedent check`, and on pull requests it also prints `precedent impact` in the job log and summary page without failing the job. The job is called `precedent`, and a failing job blocks a merge only when your branch rules require it.

`init --ci` never overwrites a file, follows a symlink or edits an existing workflow. It writes nothing and explains why when:

- a `.yml` or `.yaml` file in `.github/workflows` already runs `precedent check` outside a comment (a check hidden behind a script or `make`, or after a quoted ` #` on the same line, isn't spotted and can produce a second workflow)
- `.github/workflows/precedent.yml` already exists and doesn't run the check
- you aren't at the top of a git repo
- a workflow file in `.github/workflows` can't be read
- git can't name a main branch, or its name can't be written safely into a workflow

`init --ci` picks the branch named by `origin/HEAD` when that branch exists, else `main` or `master`, else the current branch, and prints the name it chose. Change it in the file if it isn't your main branch. For `main`, it writes:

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

For any main branch other than `main` or `master`, `init --ci` adds a step running `git remote set-head origin <branch>` before "List what to reread". If you change your main branch name later, update both `branches:` and that step.

To show a badge in your README, replace `OWNER/REPO`:

```markdown
[![precedent](https://github.com/OWNER/REPO/actions/workflows/precedent.yml/badge.svg)](https://github.com/OWNER/REPO/actions/workflows/precedent.yml)
```

## Beads

[Beads](https://github.com/gastownhall/beads) is an optional to-do list for your agents. With beads, `precedent impact` can show which open tasks a changed decision affects.

- **During first setup:** `precedent` in a terminal offers to set up beads in the main checkout, and asks before running `brew install beads` when `bd` isn't installed yet and Homebrew is available. `precedent init` sets up beads on the first run in the main checkout when `bd` is already installed, keeping `.beads` out of git.
- **Skip beads:** run `precedent init --tracker none`.
- **Add beads later:** install `bd`, then run `precedent init --tracker beads` (`--beads` also works).
- **Remove beads:** see [Undo it](#undo-it).

## Undo it

To undo setup, delete `precedent.toml` and remove the block marked `precedent` from your pre-commit hook (usually `.git/hooks/pre-commit`). Delete `DECISIONS.md` too if `init` created it, and `.github/workflows/precedent.yml` if `init --ci` created it. If beads was set up, delete `.beads`, the Beads lines in `.git/info/exclude` and `[beads]` in `.git/config`.

## Pin the version

With [mise](https://mise.jdx.dev), run `mise use github:dariye/precedent@0.3.0` to pin the version in `mise.toml`. Keep mise active in the shell where you commit so the hook finds `precedent`.
