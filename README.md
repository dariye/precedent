<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <img src="assets/logo-light.svg" alt="precedent logo" height="96">
  </picture>
</p>

# precedent

**A product constitution for software built by agents.**

[![CI](https://github.com/dariye/precedent/actions/workflows/ci.yml/badge.svg)](https://github.com/dariye/precedent/actions/workflows/ci.yml) [![precedent](https://github.com/dariye/precedent/actions/workflows/precedent.yml/badge.svg)](https://github.com/dariye/precedent/actions/workflows/precedent.yml) [![crates.io](https://img.shields.io/crates/v/precedent)](https://crates.io/crates/precedent) [![License](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#licence)

precedent links your code to the decisions behind it. Change a decision, and it lists every place that cites it. Delete one that is still in use, and your next commit stops. It is for projects where agents write much of the code, and what you decided doesn't always reach them.

**Status:** new. Things may change before 1.0. [Install it](#install).

## See it

A town library lends books for 21 days and moves to 28. The code and its test still say 21, so the tests pass. `impact` lists them, and the rule that says 21:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/cli-dark.svg">
  <img src="assets/cli-light.svg" alt="The command $ precedent impact and its output, with three dots where lines are left out. ... §1 changed: Loan length. Under code: src/loans.py:1. Under tests: tests/test_loans.py:5. Under records: PRODUCT.md:3. ...">
</picture>

Delete a cited decision, and the commit stops:

```console
$ git commit
src/reminders.py:1: error: §4 is cited but DECISIONS.md has no entry 4.
  fix  Cite an existing decision, or add entry 4 to DECISIONS.md.
...
precedent: the commit was stopped. Fix what is listed above and commit again.
```

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/how-dark.svg">
  <img src="assets/how-light.svg" alt="How precedent fits. Agents propose to you, or a guide you name. You decide, and that goes into the rules and decisions: what holds, and why. Agents read the rules first, then build code and tests, which cite a decision, as §1. The rules and decisions, and the code and tests, both go to precedent, which checks every §, without AI. It tells the agents what broke, and what to reread.">
</picture>

- Rules go in `PRODUCT.md`. A decision goes in `DECISIONS.md` as `## 1. Loan length: **21 days**`, then a date.
- `§1` means decision 1. Cite it with the reason: `LOAN_DAYS = 21  # §1: two weeks is too short`. On a Mac, Option+6 types `§` (US or ABC layout).
- Most code cites nothing. Cite only what someone might undo by mistake.
- precedent itself never goes online and collects nothing. In one place, guided setup in a terminal, it runs `brew install beads` after you answer yes to a question showing that command; what Homebrew fetches and reports is Homebrew's. For `check`, the same files always give the same answer.

[Thinking in precedent](docs/thinking-in-precedent.md)

## Install

precedent runs on Mac and Linux only, not Windows. WSL is untested. With Rust 1.88 or newer and a C compiler:

```sh
cargo install precedent --locked
```

<details>
<summary>Without Rust, or from source</summary>

- Script: `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/dariye/precedent/releases/latest/download/precedent-installer.sh | sh`
- Homebrew: `brew install dariye/tap/precedent`
- mise: `mise use -g github:dariye/precedent`

From 0.1.2, GitHub attests each release file. To check that GitHub built one you downloaded, run `gh attestation verify <file> --repo dariye/precedent`.

From source:

```sh
git clone https://github.com/dariye/precedent && cd precedent && cargo install --path . --locked
```

</details>

Get Rust from [rustup.rs](https://rustup.rs), and a C compiler with `xcode-select --install` (Mac), `build-essential` (Debian, Ubuntu), `gcc` (Fedora) or `build-base` (Alpine).

Cargo and the script put `precedent` in `~/.cargo/bin`. Then open a new terminal. If an agent or script can't find `precedent`, add that folder to its PATH.

## Start

In a terminal, at the top of your git repo:

```sh
cd your-project
precedent          # shows what setup would write, then asks before writing
precedent check
```

Setup never replaces a file. It writes `precedent.toml` (its guess at where things are), adds a pre-commit check, sets up [beads](https://github.com/gastownhall/beads) (optional, kept out of git) if you accept, and installs the Claude Code skill when `~/.claude` is present with no precedent skill yet. Fix `precedent.toml` if the guess is wrong: `check` reads only what is listed there.

In a script or an agent, run `precedent init` instead: it asks no questions (`precedent init --tracker none` leaves beads out). To run the check on GitHub Actions too, run `precedent init --ci`. CI is optional.

For another agent, or to install the skill per project:

```sh
npx skills add dariye/precedent
```

This adds it to the current project. Use `-g` for all your projects. It works with Claude Code, Codex, Cursor, GitHub Copilot, Gemini CLI, OpenCode and [other agents](https://skills.sh/docs).

`npx skills` is another tool. It needs Node.js 22.20 or newer, and sends its own telemetry unless you set `DISABLE_TELEMETRY=1`. For Claude Code without Node, run `precedent skill install` and type `/precedent`.

The skill comes only from `precedent skill install` or `npx skills add dariye/precedent`. A skill named precedent under another owner isn't this one. The skill holds no scripts and never tells an agent to fetch one and run it.

Then ask:

> Record a decision: a loan lasts 21 days.

## What your agent does

| You say | The skill |
| --- | --- |
| "This project already exists. Find the decisions in it." | reads the docs, tests and commits, and you pick what to keep |
| "Members can renew twice now" | restates it. When you say yes, it rewrites the decision and the rules that rely on it |
| "Is this allowed?" | says whether it fits, adds a rule or contradicts one |
| "Fix this bug" | reads the decisions cited in the file and in the tests that cover it, leaves out a change that would undo one, and says which |
| "Let's build a booking app" | interviews you, then writes the rules and decisions |
| "Does the code still match?" | compares code with the rules |
| "You decide until v0 is done" | settles the open questions and marks them as an agent's, and offers once to record a guide. A guide writes down why. Either way, you check what was decided before v0 is done |

These always come to you:

- the goal, and who may decide
- changing a decision you made
- anything public, costly or hard to undo. Your project's docs may let agents do a public step, such as a release.

<details>
<summary>No skill? Paste this into AGENTS.md or CLAUDE.md, with your own file names</summary>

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

## Commands

| Command | What it does |
| --- | --- |
| `precedent` | guide setup in a new repo, or list the commands |
| `precedent init` | set up a repo without questions |
| `precedent check` | fail when something cites a missing decision or RFC (a written proposal) |
| `precedent impact` | list what to reread before you merge |
| `precedent coverage` | list the decisions no test cites |
| `precedent status` | show what is in the repo |
| `precedent entries` | list the decisions |
| `precedent skill install` | install the skill for Claude Code |

[Every command](docs/commands.md) · [Set up, CI and undo](docs/setup.md)

## What it can't tell you

- Whether the code is right. A pass only means the links hold.
- Whether you cited the right decision. `§2` where you meant `§1` passes.
- What nobody cited. It finds only citations such as `§1`. [Which forms count](docs/reading-files.md#citations-and-lists).

In a small project, searching for `§1` does the same job.

## How it differs

| | It is about | It starts from |
| --- | --- | --- |
| **precedent** | what the product does | the rules and decisions in your repo |
| [statute](https://github.com/Luolc/agent-constitution) | how coding agents work | a constitution and a library of rules, compiled into `AGENTS.md` |
| [LLP](https://github.com/ccheever/llp) | your taste and decisions | numbered documents in `llp/`, linked from code |

precedent reads the markdown files you already have, lists what cites a decision you change, and lists the decisions no test cites. Neither statute nor LLP works from those files as they are, or has a command for either list.

precedent checks its own [rules](PRODUCT.md) and [decisions](DECISIONS.md). The [`precedent`](precedent) folder holds the skill's own notes on this repo, such as `review.log`, a line for each fresh review of the rules.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), whichever you prefer.
