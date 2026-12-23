# Product

_The rules for precedent. A line marked **Proposed** isn't a rule yet: it waits on the decision it names, and nobody builds from it._

## Premise

- **Problem:** agents change code without seeing the decision behind it, and nothing notices when the two stop agreeing. **Proposed** wording.
- **For:** the user first, then other people who build with coding agents (§3).
- **What it is:** a command-line tool that checks whether rules, decisions, RFCs, code and tests still agree, with a skill beside it. **Proposed** (precedent-6vi.2).
- **Done when:** every rule has an example that fails without its check, this repo passes its own check in CI, three of the user's own repos pass with no known false alarms, and a clean machine can install it from the README alone. **Proposed.**

## Rules

- A decision is rewritten in place. A replaced decision is never reported just because it isn't marked superseded (§1).
- A decision is a numbered entry, `## 7. Title: **choice**`, with a date. An em dash works in place of the colon, because existing files use one. Code, tests and rules cite it as `§7`. Its reason, refused options and bead link are optional, so leaving them out is never a finding (§6).
- An RFC starts with a bullet-list header (§6).
- The CLI is one Rust binary (§2).
- It names no user, employer or private project in its code, examples or output. Examples are made up (§3). **Proposed.**
- It reports a finding only when it can point at a file and line, and says how to fix it. **Proposed** (precedent-6vi.5).
- It makes no network calls and sends no telemetry. **Proposed** (precedent-6vi.2).
- It never edits a decision or a rule. **Proposed** (precedent-6vi.2).

## Commands

All **Proposed**. Each waits on the decisions its build task needs.

- `check`: pass or fail, for hooks and CI.
- `status --json`: what the skill reads.
- `impact §7`: the code and tests that cite a decision.
- `coverage`: decisions with no test.
- `init`: set up a repo.
- `skill install`: install the matching skill.
