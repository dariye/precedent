<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <img src="assets/logo-light.svg" alt="precedent logo" height="96">
  </picture>
</p>

# precedent

[![CI](https://github.com/dariye/precedent/actions/workflows/ci.yml/badge.svg)](https://github.com/dariye/precedent/actions/workflows/ci.yml) [![precedent](https://github.com/dariye/precedent/actions/workflows/precedent.yml/badge.svg)](https://github.com/dariye/precedent/actions/workflows/precedent.yml) [![crates.io](https://img.shields.io/crates/v/precedent)](https://crates.io/crates/precedent) [![License](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#licence)

precedent links your code to the decisions behind it. You use it to write down product decisions once, and cite them anywhere in your code as `§1`. When a decision changes, `precedent impact` shows you every place that needs another look, and if you delete one that's still cited, the commit stops.

You can think about it as a product constitution: the rules your product keeps to, and why. It's a small command-line tool written in Rust, with a skill for coding agents. It's still pre-1.0, so things may change.

## What it looks like

Say a town library lends books for 21 days, and then moves to 28. The code and its test still say 21, so the tests keep passing, and `precedent impact` shows you every place you need to check:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/cli-dark.svg">
  <img src="assets/cli-light.svg" alt="precedent impact output showing §1 Loan length cited in src/loans.py:1, tests/test_loans.py:5 and PRODUCT.md:3">
</picture>

If you delete a decision that code still cites, the pre-commit hook stops your commit:

```console
$ git commit
src/reminders.py:1: error: §4 is cited but DECISIONS.md has no entry 4.
  fix  Cite an existing decision, or add entry 4 to DECISIONS.md.
...
precedent: the commit was stopped. Fix what is listed above and commit again.
```

## Install

precedent runs on Mac and Linux only, and WSL is untested. With Rust 1.88 or newer and a C compiler:

```sh
cargo install precedent --locked
```

<details>
<summary>Without Rust, or from source</summary>

- Install script: `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/dariye/precedent/releases/latest/download/precedent-installer.sh | sh`
- Homebrew: `brew install dariye/tap/precedent`
- mise: `mise use -g github:dariye/precedent`
- From source: `git clone https://github.com/dariye/precedent && cd precedent && cargo install --path . --locked`

From 0.1.2, you can verify a downloaded release with `gh attestation verify <file> --repo dariye/precedent`.

Cargo and the script install `precedent` into `~/.cargo/bin`. See [Setup](docs/setup.md#prerequisites) for Rust and C compiler prerequisites.

</details>

## Start

Run `precedent` at the top of your git repo:

```sh
cd your-project
precedent
precedent check
```

In a terminal, `precedent` shows you what setup will add (`precedent.toml`, `DECISIONS.md`, a pre-commit hook, optional [beads](https://github.com/gastownhall/beads) and the Claude Code skill) and asks before it writes anything. It won't replace your files, collects nothing and only goes online if you say yes to `brew install beads`.

When you're running it from a script or an agent, use `precedent init` instead so it doesn't stop to ask questions (`--tracker none` leaves beads out and `--ci` adds a GitHub Actions workflow). If you use another coding agent, you can install the skill with `npx skills add dariye/precedent` (see [Setup](docs/setup.md#skill-for-other-agents) for Node requirements and telemetry).

Once it's set up, you can ask your agent:

> Record a decision: a loan lasts 21 days.

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-dark.svg">
  <img src="assets/how-light.svg" alt="Decisions go into markdown rules and decisions. Code and tests cite them as §1. precedent checks citations without AI and lists broken links or files to reread.">
</picture>

- Your **rules** say what the product does and live in `PRODUCT.md`, while your **decisions** say what you chose and why in `DECISIONS.md`, written as `## 1. Loan length: **21 days**` with a `YYYY-MM-DD` date.
- You **cite** a decision by its number, like `LOAN_DAYS = 21  # §1: two weeks is too short` (Option+6 types `§` on a Mac with the US or ABC layout). Most code cites nothing, so you only add a citation where someone might undo a choice by mistake.
- **RFCs** are written proposals in `rfcs/`. **Beads** is an optional to-do list your agents share on this machine, so when a decision changes, `impact` can also show you which open tasks cite it.

See [Thinking in precedent](docs/thinking-in-precedent.md) for a walkthrough.

## Commands

| Command | What it does |
| --- | --- |
| `precedent` | set up a new repo, or list the commands |
| `precedent init` | set up a repo without questions (`--tracker`, `--ci`) |
| `precedent check` | fail when something cites a missing decision or RFC, or a record is broken (`--strict` fails on warnings too) |
| `precedent impact [N]` | list what to reread before you merge, or every place citing decision `N` |
| `precedent coverage` | list the decisions no test cites |
| `precedent status` | show the layout, RFCs and check counts (`--json`) |
| `precedent entries` | list the decisions in file order (`--json`) |
| `precedent skill install` | install the skill for Claude Code in `~/.claude/skills/precedent` |

[Every command](docs/commands.md) · [Setup, CI and undo](docs/setup.md) · [Reading files](docs/reading-files.md) · [JSON output](docs/json.md)

## With an agent

| You say | The skill |
| --- | --- |
| "This project already exists. Find the decisions in it." | Reads your docs, tests and commits, then shows up to ten candidates for you to keep, change or drop. |
| "Members can renew twice now" | Restates the change. When you say yes, it rewrites the decision and the rules that cite it. |
| "Is this allowed?" | Checks whether the idea fits your rules, adds a new rule or contradicts one. |
| "Fix this bug" | Reads the decisions cited in the file and its tests. It leaves out any change that would undo one and tells you which. |
| "Let's build a booking app" | Interviews you, then writes `PRODUCT.md` and `DECISIONS.md`. |
| "Does the code still match?" | Compares your code with the rules. |
| "You decide until v0 is done" | Settles open questions, marks them as agent-decided and offers once to record a guide (which writes down why). You review those choices before v0 ends. |

Agents always ask you before changing the goal, changing who may decide, reversing a decision you made or doing anything public, costly or hard to undo. Your project docs may still allow a public step such as a release.

<details>
<summary>No skill? Paste these lines into AGENTS.md or CLAUDE.md</summary>

```markdown
- Before you change a file, search it and the tests that cover it for `§`, even if you won't run them. `§7` is the entry headed `## 7.` in `DECISIONS.md`. Search the whole file for that heading and read the entry first: a long file gets cut short when you print it. If your change would undo it, leave the change out and say which entry.
- If a test that cites a decision fails, read the entry before you touch the test.
```

See [Setup](docs/setup.md#agent-file-lines) for the full snippet.

</details>

## Limits

- A pass tells you that your citations and records hold up, so it doesn't prove the code follows a decision.
- If you cite `§2` where you meant `§1`, it still passes.
- It only finds explicit citations such as `§1` ([which forms count](docs/reading-files.md#citations-and-lists)).

In a small project, searching for `§1` does the same job.

## How it differs

| Tool | What it covers | What it starts from |
| --- | --- | --- |
| **precedent** | product rules and decisions | the markdown files already in your repo |
| [statute](https://github.com/Luolc/agent-constitution) | how coding agents behave | a rule library compiled into `AGENTS.md` |
| [LLP](https://github.com/ccheever/llp) | your taste and decisions | numbered documents in `llp/` linked from code |

precedent reads the markdown files you already have as they are, shows you what cites a decision you change and lists the decisions no test cites. Neither statute nor LLP works from those files as they are or gives you either list.

precedent checks its own [rules](PRODUCT.md) and [decisions](DECISIONS.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), whichever you prefer.
