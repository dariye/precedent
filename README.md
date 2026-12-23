# precedent

A framework for keeping many agents building to one product constitution: the rules, decisions and RFCs you keep in markdown, and the code and tests that rely on them.

A product built by many agents has a big organisation's communication problem. Decisions and taste don't reach whoever is doing the work, and nothing notices when the code drifts from them. The more agents there are, the worse it gets.

precedent is a way of writing those decisions down, a command-line tool that checks them, and a skill for the judgement calls. The tool will find code and tests citing a decision that's gone, show what a changed decision touches, and list decisions no test cites.

**Status:** not released yet. `precedent check` works from source: run `cargo build --release` here, then run `target/release/precedent check` from the root of a repo that has a `precedent.toml`. It checks that every citation of a decision or RFC points at one that exists, and that the records are complete. Exit code 0 is a pass, 1 a fail, and 2 means it couldn't run. A pass means the links and records hold up, not that the code follows a decision. `status`, `impact`, `coverage` and `init` come next. See the [build plan](docs/build-plan.md), the [rules](PRODUCT.md) and the [decisions](DECISIONS.md).

## Similar tools

- [LLP](https://github.com/ccheever/llp) is a fuller way of writing linked docs, with its own format and a reference checker. precedent reads the markdown files you already have.
- [statute](https://github.com/Luolc/agent-constitution) manages rules for how coding agents behave and compiles them into `AGENTS.md`. precedent is about what the product should do.
