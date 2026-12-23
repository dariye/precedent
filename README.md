# precedent

A framework for keeping many agents building to one product constitution: the rules, decisions and RFCs you keep in markdown, and the code and tests that rely on them.

A product built by many agents has a big organisation's communication problem. Decisions and taste don't reach whoever is doing the work, and nothing notices when the code drifts from them. The more agents there are, the worse it gets.

precedent is a way of writing those decisions down, a command-line tool that checks them, and a skill for the judgement calls. The tool will find code and tests citing a decision that's gone, show what a changed decision touches, and list decisions no test cites.

**Status:** not released yet. `precedent check` works from source: run `cargo build --release` here, then run `target/release/precedent check` from the root of a repo that has a `precedent.toml`. It checks that every citation of a decision or RFC points at one that exists, and that the records are complete. Exit code 0 is a pass, 1 a fail, and 2 means it couldn't run. A pass means the links and records hold up, not that the code follows a decision. `status`, `impact` and `coverage` come next. See the [build plan](docs/build-plan.md), the [rules](PRODUCT.md) and the [decisions](DECISIONS.md).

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
precedent isn't released yet, so CI has to build it from source first.
```

When it can't safely change your hook, for example one written in another language, it leaves the hook alone and says what to do. The hook checks the files as they are on disk, not only what you staged, so CI should run `precedent check` too.

`precedent init --beads` also sets up [beads](https://github.com/gastownhall/beads), with its files kept out of git.

## Similar tools

- [LLP](https://github.com/ccheever/llp) is a fuller way of writing linked docs, with its own format and a reference checker. precedent reads the markdown files you already have.
- [statute](https://github.com/Luolc/agent-constitution) manages rules for how coding agents behave and compiles them into `AGENTS.md`. precedent is about what the product should do.
