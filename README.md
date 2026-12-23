# precedent

A command-line tool that checks your product constitution: the rules, decisions and RFCs you keep in markdown, and the code and tests that rely on them.

It will find code and tests citing a decision that's gone, show what a changed decision touches, and list decisions no test cites.

**Status:** nothing to install yet. The first decisions are settled and the build is next. See the [build plan](docs/build-plan.md), the [rules](PRODUCT.md) and the [decisions](DECISIONS.md).

## Similar tools

- [LLP](https://github.com/ccheever/llp) is a fuller way of writing linked docs, with its own format and a reference checker. precedent reads the markdown files you already have.
- [statute](https://github.com/Luolc/agent-constitution) manages rules for how coding agents behave and compiles them into `AGENTS.md`. precedent is about what the product should do.
