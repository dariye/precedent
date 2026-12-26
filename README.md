<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <img src="assets/logo-light.svg" alt="precedent logo" height="96">
  </picture>
</p>

# precedent

**A product constitution for software built by agents.**

[![CI](https://github.com/dariye/precedent/actions/workflows/ci.yml/badge.svg)](https://github.com/dariye/precedent/actions/workflows/ci.yml) [![precedent](https://github.com/dariye/precedent/actions/workflows/precedent.yml/badge.svg)](https://github.com/dariye/precedent/actions/workflows/precedent.yml) [![License](https://img.shields.io/badge/license-MIT%20or%20Apache--2.0-blue)](#licence)

Agents write code fast. What you decided, and why, doesn't always reach them. precedent keeps those decisions in your repo, links them to the code and tests, and shows what to reread when one changes.

**Status:** not released yet. For now, [build it from source](#install).

## See it

A town library changes its loan from 21 to 28 days. The tests still pass. Three places still say 21:

```console
$ precedent impact
...
§1 changed: Loan length
  code
    src/loans.py:1
  tests
    tests/test_loans.py:5
  records
    PRODUCT.md:3

1 decision changed, cited in 3 places. Check that each place still holds.
...
```

Someone deletes a decision that code still relies on. The commit stops:

```console
$ git commit
src/reminders.py:1: error: §4 is cited but DECISIONS.md has no entry 4.
  fix: Cite an existing decision, or add entry 4 to DECISIONS.md.
...
precedent: the commit was stopped. Fix what is listed above and commit again.
```

## How it works

```text
PRODUCT.md      what the product does     "A loan lasts 21 days (§1)."
     │ cites
     ▼
DECISIONS.md    what you chose, and why   "## 1. Loan length: **21 days**"
     ▲
     │ cite
code and tests  where it matters          LOAN_DAYS = 21  # §1: two weeks is too short
```

- **Plain markdown.** It reads the files you have. Each decision needs a number, a title, a choice in bold and a date.
- **`§1` means decision 1.** On a Mac, press Option+6 (US or ABC layout), or copy it from here.
- **Cite only what someone might undo by mistake.** Most code cites nothing.
- **The command uses no model, no network and no telemetry.** The same files always give the same answer.

## Install

Cargo, Homebrew, mise, the script and `npx skills add` work from the first release.

precedent runs on Mac and Linux only for now. With Rust 1.88 or newer and a C compiler:

```sh
cargo install precedent --locked
```

<details>
<summary>Without Rust</summary>

- Script: `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/dariye/precedent/releases/latest/download/precedent-installer.sh | sh`
- Homebrew: `brew install dariye/tap/precedent`
- mise: `mise use -g github:dariye/precedent`

</details>

From source:

```sh
git clone https://github.com/dariye/precedent && cd precedent && cargo install --path . --locked
```

Rust comes from [rustup.rs](https://rustup.rs). C compiler: `xcode-select --install` on a Mac, `build-essential` on Debian and Ubuntu, `gcc` on Fedora, `build-base` on Alpine.

Cargo and the script put it in `~/.cargo/bin`. If an agent or script can't find `precedent`, add that folder to its PATH.

## Start

Set up your repo:

```sh
cd your-project
precedent init     # finds your files, adds a check before each commit
precedent check
```

`init` never replaces a file. Read the `precedent.toml` it writes, because `check` only reads what is listed there.

Then give your agent the skill:

```sh
npx skills add dariye/precedent
```

Works with Claude Code, Codex, Cursor, GitHub Copilot, Gemini CLI, OpenCode and [many more](https://skills.sh/docs). It needs Node.js 22.20 or newer, and is a separate tool with its own telemetry, which `DISABLE_TELEMETRY=1` turns off. For Claude Code without Node, run `precedent skill install` and type `/precedent`.

Then ask it:

> Record a decision: a loan lasts 21 days.

## What your agent does with it

| You say | The skill |
| --- | --- |
| "Let's build a booking app" | interviews you, then writes the rules and decisions |
| "Members can renew twice now" | restates it, and on your yes rewrites the decision and the rules that relied on it |
| "Is this allowed?" | says whether it fits, adds a rule or contradicts one |
| "Does the code still match?" | compares the code with the rules |
| "You decide until v0 is done" | asks you to name a guide for that goal, who records the choices that could have gone another way for you to look through |

**Still yours, always:**

- the goal, and who may decide
- changing a decision you made
- anything public, costly or hard to undo. Your project's docs may let agents do a public step, such as a release.

<details>
<summary>No skill? Paste this into AGENTS.md or CLAUDE.md, with your own file names</summary>

```markdown
## Decisions

This repo uses precedent. The rules are in `PRODUCT.md`, and why they hold is in `DECISIONS.md`.

- Before you change code that cites a decision, such as `§7`, read that entry in `DECISIONS.md`.
- Cite a decision in code only where someone might undo it by mistake, with the reason beside it.
- Before you hand over, run `precedent check`. Then run `precedent impact` and reread what it lists. If you work on main, run both before you commit.
- Never add a decision without a yes from the user, or from the guide the rules file names, if it names one. Only the user can change a decision the user made.
- When a decision changes, rewrite its entry and its date. Don't add a second one. Then update the rules that cite it.
```

</details>

## Commands

| Command | What it does |
| --- | --- |
| `precedent init` | set up a repo |
| `precedent check` | fail when something cites a missing decision or RFC (a written proposal) |
| `precedent impact` | list what to reread before you merge |
| `precedent coverage` | list the decisions no test cites |
| `precedent status` | show what is in the repo |
| `precedent skill install` | install the skill for Claude Code |

[Every command, with examples](docs/commands.md) · [Set up in detail, CI and undo](docs/setup.md)

## What it can't tell you

- **That the code is right.** A pass means the links hold, not that the code does what the decision says.
- **That you cited the right one.** `§2` where you meant `§1` passes.
- **What nobody cited.** It follows numbers, not meaning. [Reading files](docs/reading-files.md#citations-and-lists) says which forms count.

In a project of a few files, searching for `§1` does the same job.

## How it differs

| | Keeps in line | Starts from |
| --- | --- | --- |
| **precedent** | what the product does | the rules and decisions you already keep |
| [statute](https://github.com/Luolc/agent-constitution) | how agents behave | a library of rules, compiled into `AGENTS.md` |
| [LLP](https://github.com/ccheever/llp) | the design behind each piece of code | linked design docs in a folder of their own |

We built precedent with precedent. Read our [rules](PRODUCT.md) and [decisions](DECISIONS.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), whichever you prefer.
