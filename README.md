# precedent

A framework for keeping many agents building to one product constitution: the rules, decisions and RFCs you keep in markdown, and the code and tests that rely on them.

A product built by many agents has a big organisation's communication problem. Decisions and taste don't reach whoever is doing the work, and nothing notices when the code drifts from them. The more agents there are, the worse it gets.

precedent is a way of writing those decisions down, a command-line tool that checks them, and a skill for the judgement calls. The tool will find code and tests citing a decision that's gone, show what a changed decision touches, and list decisions no test cites.

**Status:** not released yet. `init`, `check`, `status`, `impact`, `coverage` and `skill install` work from source: [build it from source](#build-from-source), then run `precedent` from the root of your repo. See the [build plan](docs/build-plan.md), the [rules](PRODUCT.md) and the [decisions](DECISIONS.md).

## Install

These work from the first release. Until then, [build it from source](#build-from-source).

On Mac or Linux:

```
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/dariye/precedent/releases/latest/download/precedent-installer.sh | sh
```

It goes in `~/.cargo/bin`, and you don't need Rust. Open a new terminal, then run `precedent --version`. If an agent or a script can't find it, add `~/.cargo/bin` to its PATH.

Or use one of these:

- Homebrew: `brew install dariye/tap/precedent`
- mise: `mise use -g github:dariye/precedent`
- Rust: `cargo install precedent --locked`

## Build from source

This works today. You need Rust from [rustup.rs](https://rustup.rs), which picks up the version this repo pins by itself.

```
git clone https://github.com/dariye/precedent
cd precedent
cargo install --path . --locked
```

That builds `precedent` and puts it in `~/.cargo/bin`. Run `precedent --version` to check.

## Start in a repo

Run `precedent init` at the top of your repo. It guesses where things are, writes `precedent.toml` and adds `precedent check` to your pre-commit hook. It asks no questions and never replaces a file.

```
$ precedent init
Wrote precedent.toml:
  rules      PRODUCT.md
  decisions  DECISIONS.md
  rfcs       rfcs
  code       scripts, src
  tests      tests
Left out docs and examples, because their text often shows citations as examples.
Left out .github, because hidden folders usually hold settings.
Add any of these to precedent.toml if you want them checked.
Added precedent check to .git/hooks/pre-commit. It runs before each commit.

Next: read precedent.toml and correct anything it got wrong, then run precedent check.
In CI, run precedent check. On pull requests, also run precedent impact, with full git history.
CI needs precedent installed first. The Install part of precedent's README says how.
```

When tests sit beside the code, list their file names under `tests`, as in `tests = ["*_test.go"]`. `init` does this for the usual names in Go, JavaScript, TypeScript and Python.

When it can't safely change your hook, for example one written in another language, it leaves the hook alone and says what to do. The hook checks the files as they are on disk, not only what you staged, so CI should run `precedent check` too.

`precedent init --beads` also sets up [beads](https://github.com/gastownhall/beads), with its files kept out of git.

## The skill

The command-line tool checks facts. The skill is for the judgement calls, such as writing rules, settling decisions and reviewing RFCs. With precedent [installed](#install), run `precedent skill install` to put it in `~/.claude/skills/precedent`, then type `/precedent` in Claude Code. Run it again after you update precedent. It never writes over a file you edited.

For another agent, copy that folder to where the agent looks for skills, and copy it again after each update. To keep a copy in a repo, use a hidden folder such as `.claude/skills/precedent`, which `precedent init` doesn't list as code.

## Commands

The examples are from a made-up library's repo.

`precedent check` fails when something cites a decision or RFC that doesn't exist, or a record is broken. Exit code 0 is a pass, 1 a fail, and 2 means it couldn't run. A pass means the links and records hold up, not that the code follows a decision. Each count of citations is how many that path holds.

```console
$ precedent check
Scanned PRODUCT.md (2 citations), DECISIONS.md (4 decisions, 0 citations in the file), rfcs (3 RFCs, 3 citations), src (2 files, 3 citations), tests (1 file, 1 citation).
Ignored src/vendor. Left out 0 files named by .gitignore, 0 files that aren't text, 0 links to folders and 0 files in the rfcs folder.
0 errors, 0 warnings.
The links and records hold up.
```

`precedent status` shows what is in the repo. `precedent status --json` prints [the same facts for a program](docs/json.md).

```console
$ precedent status
Rules      PRODUCT.md
Decisions  DECISIONS.md, 4 decisions
RFCs       rfcs, 3 RFCs
Code       src
Tests      tests
Ignored    src/vendor

RFC 0012  Accepted  §3  Reminders  not marked built
RFC 0013  Draft     -   Ladders
RFC 0014  Refused   -   Fines

Accepted, not marked built: RFC 0012.
Check: 0 errors, 0 warnings.
```

`precedent impact` lists what to reread before you merge. First, every place citing a decision your branch changed, so you can check that each still holds. Then the decisions cited by what else your branch changed, so you can check that each change still does what they say: a code or test file counts whole, and the rules file and accepted RFCs by their changed lines. A file that a filter stores in another form, such as with Git LFS, is always listed. So is a file in a submodule or a nested repository, a rules file or RFC under a linked folder, and a link that goes through a linked folder, to another link, to a file git doesn't track, or out of the repository. It compares your files with the commit where the branch left main. `precedent impact 1` lists the places citing decision 1, changed or not, and needs no git.

```console
$ precedent impact
Compared with 11c3f42, where this branch left main.

§1 changed: Loan length
  code
    src/loans.py:3
  tests
    tests/test_loans.py:5
  records
    PRODUCT.md:7

1 decision changed, cited in 3 places. Check that each place still holds.

This branch changed places that cite this decision, and the decision stayed as it was:

§4: Reminders: two days before the due date
  code
    src/reminders.py
  records
    PRODUCT.md:9

1 decision to reread. Check that each change still does what it says.
```

`precedent coverage` lists the decisions no test cites. A decision that needs no test says why in its entry, on a line starting `**No test:**`.

```console
$ precedent coverage
Gaps: no test cites these.
  §2  Renewals
  §5  Opening hours
No test, on purpose:
  §3  Late returns: this is a policy, there is nothing to run.
1 of 4 decisions is cited by a test.
```

## Similar tools

- [LLP](https://github.com/ccheever/llp) is a fuller way of writing linked docs, with its own format and a reference checker. precedent reads the markdown files you already have.
- [statute](https://github.com/Luolc/agent-constitution) manages rules for how coding agents behave and compiles them into `AGENTS.md`. precedent is about what the product should do.
