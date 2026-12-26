# Contributing

## What you need

- Rust, from [rustup.rs](https://rustup.rs). It picks up the version this repo pins.
- A C compiler. [The README](README.md#install) says how to get one.
- git, and `jq` for the tests.

## Before you send a change

Run the checks listed in [AGENTS.md](AGENTS.md#checks). CI runs them too. The two `dist` checks need dist 0.34.0, and [releasing](docs/releasing.md#changing-the-release-setup) says how to get it.

## Changing a rule or a decision

The rules are in [PRODUCT.md](PRODUCT.md), and why they hold is in [DECISIONS.md](DECISIONS.md). The maintainer decides what goes in them. Propose a change as an RFC in [rfcs/](rfcs/README.md) before you build it.

Once it is accepted, rewrite the decision in place and update `PRODUCT.md` in the same commit. Don't add a second entry that replaces the first.

## Examples

Every example is made up. Never copy text from a real project. A new check starts with an example that breaks the rule, in [examples/](examples/README.md).

## Drawings

The sources of the drawings are in [docs/diagrams/](docs/diagrams/), and the exports in `assets/`. Round a new export's coordinates to two decimals and keep its `seed` and `versionNonce` numbers small, or `scripts/leak-check` stops the commit.
