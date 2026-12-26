# precedent

precedent keeps your code and the decisions behind it in step. It tells you when code cites a decision that no longer exists, and what to reread when a decision changes.

Here is `DECISIONS.md` from a made-up town library. Each decision has a number:

```markdown
## 1. Loan length: **21 days**

Decided 2026-03-04. Most members need more than two weeks to finish a book.

## 2. Renewals: **one, unless someone is waiting**

Decided 2026-03-04. A waiting member comes first.
```

This line in `src/reminders.py` cites `§4`, meaning entry 4 in `DECISIONS.md`, which someone has since deleted:

```python
REMINDER_DAYS = 2  # §4: in time to renew, or to bring the book back
```

`precedent check` catches that:

```console
$ precedent check
src/reminders.py:1: error: §4 is cited but DECISIONS.md has no entry 4.
  fix: Cite an existing decision, or add entry 4 to DECISIONS.md.

Scanned DECISIONS.md (2 decisions, 0 citations in the file), src (1 file, 1 citation).
Ignored nothing. Left out 0 files named by .gitignore, 0 files that aren't text and 0 links to folders.
Not listed in precedent.toml: rules, rfcs, tests, ignore.
1 error, 0 warnings.
```

When many people and agents build one product, decisions often don't reach whoever is doing the work. precedent keeps them in markdown beside the code, and shows what to reread when one changes.

**Status:** not released yet. For now, [build it from source](#build-from-source).

## Install

These work from the first release. Until then, [build it from source](#build-from-source).

precedent runs on Mac and Linux only for now.

With Rust 1.88 or newer and a [C compiler](#build-from-source):

```
cargo install precedent --locked
```

Without Rust:

```
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/dariye/precedent/releases/latest/download/precedent-installer.sh | sh
```

The script puts it in `~/.cargo/bin`, and so does Cargo. Open a new terminal and run `precedent --version`. If an agent or script can't find it, add that folder to its PATH.

Or use one of these, which need no Rust either:

- Homebrew: `brew install dariye/tap/precedent`
- mise: `mise use -g github:dariye/precedent`

## Build from source

You need two things:

- Rust, from [rustup.rs](https://rustup.rs). It picks up the version this repo pins by itself.
- A C compiler. On a Mac, run `xcode-select --install`. Install `build-essential` on Debian and Ubuntu, `gcc` on Fedora, or `build-base` on Alpine.

```
git clone https://github.com/dariye/precedent
cd precedent
cargo install --path . --locked
```

That puts it in `~/.cargo/bin`. Run `precedent --version` to check.

## Start in your repo

At the top of your repo, run `precedent init`. This made-up one has `PRODUCT.md`, `src` and `tests`.

```console
$ precedent init
Wrote DECISIONS.md, an empty file for your decisions.
Wrote precedent.toml:
  rules      PRODUCT.md
  decisions  DECISIONS.md
  code       src
  tests      tests
No rfcs folder was found, so there is no rfcs line.
Added precedent check to .git/hooks/pre-commit. It runs before each commit.

Next: read precedent.toml and correct anything it got wrong, then run precedent check.
In CI, run precedent check. On pull requests, also run precedent impact, with full git history.
CI needs precedent installed first. The Install part of precedent's README says how.
```

It never replaces a file. `precedent.toml` lists what gets checked, so fix what it got wrong. Then run `precedent check`.

If you add `PRODUCT.md`, or a code or test folder, later, add its line to `precedent.toml` too. `check` doesn't read what isn't listed.

For tests beside the code, add a name pattern such as `*_test.go` to `tests`, where `*` is any characters. `init` adds the usual ones.

If `init` added the hook, a commit now stops when `check` fails. The hook checks your files as they are on disk, and says so when a tracked file has changes that aren't staged. It needs `precedent` on your PATH, or it says so and lets the commit through. It is only in your copy of the repo, so run `precedent init` in each fresh clone, and `precedent check` in CI.

To undo `init`, delete `precedent.toml` and the block marked `precedent` in your pre-commit hook. Delete `DECISIONS.md` too if `init` wrote it.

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
Scanned PRODUCT.md (1 citation), DECISIONS.md (1 decision, 0 citations in the file), src (1 file, 1 citation), tests (1 file, 1 citation).
Ignored nothing. Left out 0 files named by .gitignore, 0 files that aren't text and 0 links to folders.
Not listed in precedent.toml: rfcs, ignore.
0 errors, 0 warnings.
The links and records hold up.
```

Cite a decision only where someone might undo it by mistake. Most code cites nothing. To type `§` on a Mac with the US or ABC layout, press Option+6. Otherwise copy it from here.

When a decision changes, rewrite its entry. Here, with the work committed on main, a branch changes the loan to 28 days:

```console
$ precedent impact
Compared with d536451, where this branch left main.

§1 changed: Loan length
  code
    src/loans.py:1
  tests
    tests/test_loans.py:5
  records
    PRODUCT.md:3

1 decision changed, cited in 3 places. Check that each place still holds.

What this branch changed cites no other decision.
```

`check` still passes. The places `impact` lists still say 21. If you change a code file, `impact` also lists every other decision that file cites. The places for §1 stay listed after you fix them.

## With coding agents

A skill helps with judgement calls, such as writing rules. Run `precedent skill install`, then type `/precedent` in Claude Code. For another agent, copy `~/.claude/skills/precedent` to where it looks for skills.

With the skill, you can name a guide, a person or a model, to answer open questions until a goal is reached. Changing the goal or who decides, reversing your decisions, and anything public, costly or hard to undo still come to you, unless your project's docs let agents take that public step. You review the guide's decisions before the goal counts as reached.

Paste this into your project's `AGENTS.md` or `CLAUDE.md`, with your own file names:

```markdown
## Decisions

This repo uses precedent. The rules are in `PRODUCT.md`, and why they hold is in `DECISIONS.md`.

- Before you change code that cites a decision, such as `§7`, read that entry in `DECISIONS.md`.
- Cite a decision in code only where someone might undo it by mistake, with the reason beside it.
- Before you hand over, run `precedent check`. Then run `precedent impact` and reread what it lists. If you work on main, run both before you commit.
- Never add a decision without a yes from the user, or from the guide the rules file names, if it names one. Only the user can change a decision the user made.
- When a decision changes, rewrite its entry and its date. Don't add a second one. Then update the rules that cite it.
```

## What it can't tell you

- A pass means the citations point at real entries and nothing is broken. It doesn't mean the code does what the decision says.
- It follows decision numbers only. It can't tell that a sentence or a line of code is about a decision unless the number is there.
- A wrong number that exists passes, and `§ 3` with a space isn't a citation.
- `§3.5` cites decision 3 if there is one. If not, it is ignored, so a mistyped `§36.2` passes, as does `§4.2` after entry 4 is deleted.
- The hook checks the files on disk, not what is staged, so it can pass a commit that leaves out a fix or a new file. Running `precedent check` in CI catches that.

In a project of a few files, searching for `§1` may be all you need.

## Commands

| Command | What it does |
| --- | --- |
| `precedent init` | Sets up a repo |
| `precedent check` | Fails when something cites a missing decision or RFC (a written proposal), a listed file is missing or can't be read, or a test pattern matches nothing |
| `precedent status` | Shows what is in the repo |
| `precedent impact` | Lists what to reread before you merge |
| `precedent coverage` | Lists the decisions no test cites |
| `precedent skill install` | Installs the skill |

`check` exits with 0 on a pass, 1 on a fail and 2 when it couldn't run. [Commands](docs/commands.md) has each one with an example.

## Similar tools

- [LLP](https://github.com/ccheever/llp) is a fuller way of writing linked docs, with its own format and a reference checker. precedent reads the markdown files you already have.
- [statute](https://github.com/Luolc/agent-constitution) manages rules for how coding agents behave and compiles them into `AGENTS.md`. precedent is about what the product should do.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), whichever you prefer.
