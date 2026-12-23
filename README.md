# precedent

A framework for keeping many agents building to one product constitution: the rules, decisions and RFCs you keep in markdown, and the code and tests that rely on them.

A product built by many agents has a big organisation's communication problem. Decisions and taste don't reach whoever is doing the work, and nothing notices when the code drifts from them. The more agents there are, the worse it gets.

precedent is a way of writing those decisions down, a command-line tool that checks them, and a skill for the judgement calls. The tool will find code and tests citing a decision that's gone, show what a changed decision touches, and list decisions no test cites.

**Status:** nothing to install yet. The first decisions are settled and the build is next. See the [build plan](docs/build-plan.md), the [rules](PRODUCT.md) and the [decisions](DECISIONS.md).

## Similar tools

- [LLP](https://github.com/ccheever/llp) is a fuller way of writing linked docs, with its own format and a reference checker. precedent reads the markdown files you already have.
- [statute](https://github.com/Luolc/agent-constitution) manages rules for how coding agents behave and compiles them into `AGENTS.md`. precedent is about what the product should do.
