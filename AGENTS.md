# Agents in this repo

precedent checks that rules, decisions, RFCs, code and tests agree. It is built with its own method, so these rules apply to it too.

## Read first

- `PRODUCT.md`: the rules. Never build from a line marked **Proposed**.
- `DECISIONS.md`: what is settled. It wins where anything disagrees.
- The order of work follows the **Goal** and **Done when** lines in `PRODUCT.md`.
- `bd ready`: what can start now. Run `bd prime` for the workflow. Beads is local to the main checkout and isn't in git, because its exports carry the author's email.

## Decisions

- Beads labelled `needs-user` are the user's to settle, one at a time and in order. Bring options and a recommendation. Never settle one yourself, and never build past one.
- When the user settles one: record their answer on the bead, close it, write or rewrite the entry in `DECISIONS.md` with a one-line reason, and update `PRODUCT.md` in the same commit.
- Settle how the code does something in the code. Stop for the four things that always go to the user (§26), and ask the user about those. Stop too for a choice the user would want a say in that nothing covers: what people see or can do, what is stored, or a public interface. Ask the guide the rules file names about that, or the user when there is none. Don't guess. The exact words of a message, and how the code is split into files, are details unless a rule names them or another program reads them. Go on with the work that doesn't depend on the answer.
- The agent that drafts an RFC doesn't accept it, the one that accepts it doesn't build it, and the one that builds it doesn't review it.

## Building

- Work in a worktree on a task branch. The user approves the plan. Agents may push, and merge once the review is clean and every workflow on the pull request passes. Publishing a release or making the repo public needs the user's yes. Hand-off files go in `.handoff/`, which git ignores.
- Before review, run `precedent impact` and reread what it lists.
- Never pass by weakening a rule, a check or an example. If one can't be met, say which and why.
- A new check starts with an example that breaks the rule. After it passes, break the check on purpose and confirm a test fails.
- Examples are made up. Never copy text from a real project.
- A checker can pass itself while being wrong. The broken examples and real repos are the proof, not its own green build.
- Write "the user", never a name. No em dashes, except the example headings that show §6 accepts them and the example RFC status line that shows §13 does.
- Never skip git hooks. `scripts/leak-check` must pass.

## Checks

Run all of these before review. CI runs the same, in two workflows. `.github/workflows/precedent.yml` runs `check --strict`, and prints `impact` on pull requests. `.github/workflows/ci.yml` runs the rest, in this order:

- `scripts/leak-check`: it needs `perl` on the PATH, and so does `tests/leak_check.rs`.
- `cargo fmt --check`
- `cargo clippy --all-targets --locked -- -D warnings`
- `cargo test --locked`: `tests/release.rs` also needs `jq` on the PATH, and `tests/look.rs` needs `script`.
- `cargo run --locked -- check --strict`: this repo passes its own check.
- `dist generate --check` and `dist plan`, with dist 0.34.0: the release workflow is up to date (`docs/releasing.md`).
- `cargo package --locked`: the crate builds as crates.io would get it. It publishes nothing.
