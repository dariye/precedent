# Product

_The rules for precedent. A line marked **Proposed** isn't a rule yet: it waits on the decision it names, and nobody builds from it._

## Premise

- **Problem:** agents change code without seeing the decision behind it, and nothing notices when the two stop agreeing. **Proposed** wording (precedent-mup).
- **For:** the user first, then other people who build with coding agents (§3).
- **What it is:** a command-line tool that checks a product constitution, meaning whether rules, decisions, RFCs, code and tests still agree (§16), with a skill beside it for judgement: interviewing, writing decisions, classifying RFCs and review (§7).
- **Done when:** every rule has an example that fails without its check, this repo passes its own check in CI, three of the user's own repos pass with no known false alarms, and a clean machine can install it from the README alone. **Proposed** (precedent-mup).

## Rules

- A decision is rewritten in place. A replaced decision is never reported just because it isn't marked superseded (§1).
- A decision is a numbered entry, `## 7. Title: **choice**`, with a date. An em dash works in place of the colon, because existing files use one. Code, tests and rules cite it as `§7`. Its reason, refused options and bead link are optional, so leaving them out is never a finding (§6).
- An RFC starts with a bullet-list header (§6).
- An RFC's status is Draft, Accepted or Refused. An optional `Built:` line in the header says what shipped and when. `status` lists accepted RFCs without one as not marked built, and `check` never reports it (§13).
- Any `§7` in code or tests is a citation, wherever it sits in the line. The CLI never asks for a reason. The skill does (§9).
- `RFC 0012`, with a leading zero, is the repo's own RFC. Other RFC numbers are ignored. `RFC 0012 §4` cites only the RFC (§9).
- `precedent.toml` says where the decisions, RFCs, code and tests are, and what to ignore. `init` detects these and writes the file. Every other command reads only the file (§8).
- A path listed there that doesn't exist is an error. `check` prints what it scanned (§8).
- The CLI is one Rust binary (§2).
- It names no user, employer or private project in its code, examples or output. Examples are made up (§3).
- `check` fails on errors: a reference to a decision or RFC that doesn't exist, two entries with the same number, a listed path that doesn't exist, or a file it can't read (§10).
- `check` passes with warnings: a decision with no choice or no date, an RFC missing from the index, or an accepted RFC that names no decision. With `--strict`, warnings fail too (§10).
- This repo runs `check --strict` (§10).
- When a branch changes a decision, `impact` lists the code and tests that cite it. That list is never an error or a warning, and CI prints it on the PR (§11).
- A decision that needs no test says so in its entry: `**No test:** reason`. `coverage` lists those as deliberate and every other decision no test cites as a gap. `check` never reports a missing test (§12).
- Every finding points at a file, and a line where there is one, and says how to fix it (§18).
- The CLI never calls a model, uses the network or sends telemetry. The same files always give the same result (§7).
- The CLI never edits a decision or a rule (§7).
- Beads is optional. A bead id is plain text to the CLI, never looked up and never reported. `init --beads` sets beads up, or prints the install command when `bd` is missing. The skill offers to run that command (§14).
- Anything a reader needs to follow a decision or build an RFC is in the repo, not only in beads (§14).
- A pass is never described as proof that code follows a decision (§7).

## Commands

- `check`: pass or fail, for hooks and CI. `check --strict` fails on warnings too (§10).
- `status --json`: what the skill reads, including accepted RFCs not marked built (§7, §13).
- `impact`: the code and tests citing each decision this branch changed. `impact §7` shows one decision (§11).
- `coverage`: decisions no test cites, split into deliberate and gaps (§12).
- `init`: set up a repo. `init --beads` sets up beads too (§8, §14).
- `skill install`: install the matching skill, `precedent`. It replaces `storyboard` (§17).

## Sharing

- Licensed under MIT or Apache-2.0, whichever the person using it prefers (§17).
- Installs on Mac and Linux from Homebrew, mise or an install script, without needing Rust. `cargo install precedent` works too (§17).
