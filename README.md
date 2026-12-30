<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <img src="assets/logo-light.svg" alt="precedent logo" height="96">
  </picture>
</p>

# precedent

[![CI](https://github.com/dariye/precedent/actions/workflows/ci.yml/badge.svg)](https://github.com/dariye/precedent/actions/workflows/ci.yml) [![precedent](https://github.com/dariye/precedent/actions/workflows/precedent.yml/badge.svg)](https://github.com/dariye/precedent/actions/workflows/precedent.yml) [![crates.io](https://img.shields.io/crates/v/precedent)](https://crates.io/crates/precedent) [![License](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#licence)

precedent links code and tests to the product decisions behind them. It pairs a markdown format for rules and decisions with a Rust CLI that checks citations and an agent skill. Change a decision, and `precedent impact` lists every file and test that cites it. Delete a cited decision, and `precedent check` stops the commit.

Status: pre-1.0, details may change.

## What it looks like

A library lends books for 21 days and switches to 28. The code and test still say 21, so tests pass. `precedent impact` lists what to update:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/cli-dark.svg">
  <img src="assets/cli-light.svg" alt="precedent impact output showing §1 Loan length cited in src/loans.py:1, tests/test_loans.py:5, and PRODUCT.md:3">
</picture>

Delete a cited decision, and the pre-commit hook stops the commit:

```console
$ git commit
src/reminders.py:1: error: §4 is cited but DECISIONS.md has no entry 4.
  fix  Cite an existing decision, or add entry 4 to DECISIONS.md.
...
precedent: the commit was stopped. Fix what is listed above and commit again.
```

## Install

Mac and Linux only (WSL untested). Requires Rust 1.88 or newer and a C compiler:

```sh
cargo install precedent --locked
```

<details>
<summary>Without Rust, or from source</summary>

- Script: `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/dariye/precedent/releases/latest/download/precedent-installer.sh | sh`
- Homebrew: `brew install dariye/tap/precedent`
- mise: `mise use -g github:dariye/precedent`
- Source: `git clone https://github.com/dariye/precedent && cd precedent && cargo install --path . --locked`
- Verify download (0.1.2+): `gh attestation verify <file> --repo dariye/precedent`

Cargo and the script install into `~/.cargo/bin`. See [Setup](docs/setup.md) for Rust and C compiler prerequisites.

</details>

## Start

At the top of a git repo:

```sh
cd your-project
precedent
precedent check
```

In a terminal, `precedent` shows what setup will add (`precedent.toml`, `DECISIONS.md`, a pre-commit hook, optional [beads](https://github.com/gastownhall/beads), and the Claude Code skill) and asks before writing. It never replaces files, collects nothing, and goes online only if you answer yes to `brew install beads`.

For scripts or agents, run `precedent init` (no prompts; `--tracker none` skips beads, `--ci` adds GitHub Actions). For other agents, install the skill with `npx skills add dariye/precedent` (see [Setup](docs/setup.md) for details).

Then ask your agent:

> Record a decision: a loan lasts 21 days.

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-dark.svg">
  <img src="assets/how-light.svg" alt="Flow: decisions go into markdown rules and decisions; code and tests cite them as §1; precedent checks citations without AI and reports broken links or files to reread">
</picture>

- **Rules** (what the product does) live in `PRODUCT.md`. **Decisions** (what was chosen and why) live in `DECISIONS.md` as `## 1. Loan length: **21 days**` with a `YYYY-MM-DD` date.
- **Cite** a decision by number: `LOAN_DAYS = 21  # §1: two weeks is too short` (Mac US/ABC: Option+6). Cite only what someone might undo by mistake.
- **RFCs** (written proposals) live in `rfcs/`. **Beads** (an optional local task tracker) lets `impact` list open tasks that cite a changed decision.

See [Thinking in precedent](docs/thinking-in-precedent.md).

## Commands

| Command | Purpose |
| --- | --- |
| `precedent` | Interactive setup in a new repo, or list commands |
| `precedent init` | Non-interactive setup (`--tracker`, `--ci`) |
| `precedent check` | Check citations, paths, and records (`--strict` fails on warnings) |
| `precedent impact [N]` | List files, tests, records, and open beads for branch changes or `N` |
| `precedent coverage` | List decisions with no citing test |
| `precedent status` | Show layout, RFC states, and check counts (`--json`) |
| `precedent entries` | List decisions in file order (`--json`) |
| `precedent skill install` | Install the Claude Code skill to `~/.claude/skills/precedent` |

[Commands](docs/commands.md) · [Setup, CI and undo](docs/setup.md) · [Reading files](docs/reading-files.md) · [JSON output](docs/json.md)

## With an agent

| Prompt | What the skill does |
| --- | --- |
| "This project already exists. Find the decisions in it." | Scans docs, tests, and commits; lets you keep, edit, or drop up to ten candidates |
| "Members can renew twice now" | Restates the change; on your yes, rewrites the decision and citing rules |
| "Is this allowed?" | Checks whether an idea fits existing rules or contradicts one |
| "Fix this bug" | Reads cited decisions in the file and its tests; skips changes that undo one |
| "Let's build a booking app" | Interviews you and writes `PRODUCT.md` and `DECISIONS.md` |
| "Does the code still match?" | Compares code against rules |
| "You decide until v0 is done" | Settles open questions, marks them as agent-decided, and queues them for your review |

Agents always ask you before changing the goal, changing who may decide, reversing your decision, or taking public, costly, or hard-to-undo actions (unless project docs allow a public step like a release).

<details>
<summary>No skill? Paste these lines into AGENTS.md or CLAUDE.md</summary>

```markdown
- Before you change a file, search it and the tests that cover it for `§`, even if you won't run them. `§7` is the entry headed `## 7.` in `DECISIONS.md`. Search the whole file for that heading and read the entry first: a long file gets cut short when you print it. If your change would undo it, leave the change out and say which entry.
- If a test that cites a decision fails, read the entry before you touch the test.
```

See [Setup](docs/setup.md#agent-file-lines) for the full agent snippet.

</details>

## Limits

- A pass checks that citations and records hold up. It does not prove code follows a decision.
- Citing `§2` where you meant `§1` still passes.
- Only explicit citations like `§1` are tracked ([citation syntax](docs/reading-files.md#citations-and-lists)).

## How it differs

| Tool | Focus | Starts from |
| --- | --- | --- |
| **precedent** | Product rules and decisions (a product constitution) | Markdown files already in your repo |
| [statute](https://github.com/Luolc/agent-constitution) | Agent behaviour | A rule library compiled into `AGENTS.md` |
| [LLP](https://github.com/ccheever/llp) | Taste and decisions | Numbered documents in `llp/` linked from code |

precedent reads your existing markdown files, lists what cites a changed decision, and lists decisions with no test. Neither statute nor LLP works from existing files as they are or provides `impact` and `coverage`.

precedent checks its own [rules](PRODUCT.md) and [decisions](DECISIONS.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), whichever you prefer.
