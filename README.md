<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <img src="assets/logo-light.svg" alt="precedent logo" height="96">
  </picture>
</p>

# precedent

[![CI](https://github.com/dariye/precedent/actions/workflows/ci.yml/badge.svg)](https://github.com/dariye/precedent/actions/workflows/ci.yml) [![precedent](https://github.com/dariye/precedent/actions/workflows/precedent.yml/badge.svg)](https://github.com/dariye/precedent/actions/workflows/precedent.yml) [![crates.io](https://img.shields.io/crates/v/precedent)](https://crates.io/crates/precedent) [![License](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#licence)

precedent links your code to the decisions behind it. You use it to write down product decisions once, and cite them in your code as `§1`. When a decision changes, `precedent impact` shows you every place that needs another look, and if you delete one that's still cited, the commit stops.

You can think about it as a product constitution: the rules your product keeps to, and why. It's a small command-line tool written in Rust, with a skill for coding agents. It's still pre-1.0, so things may change.

## See it

Say a town library changes its loan length from 21 to 28 days. The code, test and rules still say 21 days. `precedent impact` shows where each one cites the decision.

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="assets/demo.png">
  <img src="assets/demo.gif" alt="A library cites its 21-day loan decision in code. An agent asks before shortening the loan. After the decision changes to 28 days, precedent impact lists the code, test and rules that cite it. The pre-commit hook stops a commit that deletes a reminder decision still in use.">
</picture>

The demo also shows what happens when you delete the reminder decision while the rules and code still cite it. The pre-commit hook stops the commit.

```console
$ git commit -am 'Drop the reminder decision'
PRODUCT.md:4: error: §2 is cited but DECISIONS.md has no entry 2.
  fix  Cite an existing decision, or add entry 2 to DECISIONS.md.
src/reminders.py:1: error: §2 is cited but DECISIONS.md has no entry 2.
  fix  Cite an existing decision, or add entry 2 to DECISIONS.md.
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

</details>

[Prerequisites](docs/setup.md#prerequisites) says how to get Rust and a C compiler, and what to do if your shell can't find `precedent`.

## Start

Run `precedent` at the top of your git repo:

```sh
cd your-project
precedent
precedent check
```

In a terminal, `precedent` shows you what setup will add (`precedent.toml`, `DECISIONS.md`, a pre-commit hook, optional [beads](https://github.com/gastownhall/beads) and, if you have `~/.claude`, the Claude Code skill) and asks before it writes anything. It won't replace your files. precedent itself never goes online and collects nothing. If you say yes, it runs `brew install beads`, and what Homebrew downloads and reports is up to Homebrew.

In a script, or when an agent sets up the repo, run `precedent init`, which never asks anything (`--tracker none` leaves beads out and `--ci` adds a GitHub Actions workflow). It doesn't install the skill, so run `precedent skill install` for Claude Code, or `npx skills add dariye/precedent` for other agents ([what it needs and sends](docs/setup.md#skill-for-other-agents)).

Once the skill is installed, you can ask your agent:

> Record a decision: a loan lasts 21 days.

Or write it yourself: [Write a decision and cite it](docs/setup.md#write-a-decision-and-cite-it) has the lines to copy. `check` and `impact` read only what `precedent.toml` lists, so if you add `PRODUCT.md`, a code folder or a tests folder after setup, list it there too.

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-dark.svg">
  <img src="assets/how-light.svg" alt="Agents propose, and you or a guide you name decide. That goes into the rules and decisions. Agents build code and tests that cite them as §1. precedent checks every citation, without AI, and says what broke and what to reread.">
</picture>

- Your **rules** say what the product does. They live in `PRODUCT.md`. Your **decisions** say what you chose and why. They live in `DECISIONS.md`, each with a heading like `## 1. Loan length: **21 days**` and a date like 2026-03-04 under it.
- You **cite** a decision by its number, like `LOAN_DAYS = 21  # §1: two weeks is too short` (Option+6 types `§` on a Mac with the US or ABC layout). Most code cites nothing, so you only add a citation where someone might undo a choice by mistake.
- **RFCs** are written proposals in `rfcs/`. **Beads** is an optional to-do list for your agents. With it, `impact` also shows which open tasks cite a decision you changed.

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

`precedent impact` compares your files with main, so run it on a branch, or on main before you commit or push. `precedent impact 1` works at any time.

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
| "You decide until v0 is done" | Settles the open questions, marks each as decided by an agent and offers once to name a guide, who decides for you and writes down why, until v0 is done. You go through those choices before v0 counts as done. |

The skill tells your agent to ask you before it changes the goal, changes who may decide, reverses a decision you made or does anything public, costly or hard to undo. Your project's docs can let agents do a public step, such as a release.

<details>
<summary>No skill? Paste these lines into AGENTS.md or CLAUDE.md</summary>

```markdown
- Before you change a file, search it and the tests that cover it for `§`, even if you won't run them. `§7` is the entry headed `## 7.` in `DECISIONS.md`. Search the whole file for that heading and read the entry first: a long file gets cut short when you print it. If your change would undo it, leave the change out and say which entry.
- If a test that cites a decision fails, read the entry before you touch the test.
```

See [Setup](docs/setup.md#agent-file-lines) for the full snippet (use your own decisions file name, and check that section if `check` reads that file).

</details>

## Limits

- A pass means your citations and records hold up, not that the code follows a decision.
- If you cite `§2` where you meant `§1`, it still passes.
- It only finds explicit citations such as `§1` ([which forms count](docs/reading-files.md#citations-and-lists)).

In a small project, searching for `§1` does the same job.

## How it differs

| Tool | What it covers | What it starts from |
| --- | --- | --- |
| **precedent** | product rules and decisions | the markdown files already in your repo |
| [statute](https://github.com/Luolc/agent-constitution) | how coding agents behave | a rule library compiled into `AGENTS.md` |
| [LLP](https://github.com/ccheever/llp) | your taste and decisions | numbered documents in `llp/` linked from code |

precedent works on the markdown files you already have. It shows what cites a decision you change, and which decisions no test cites. statute and LLP give you neither list, and neither works from the files you already have.

precedent checks its own [rules](PRODUCT.md) and [decisions](DECISIONS.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), whichever you prefer.
