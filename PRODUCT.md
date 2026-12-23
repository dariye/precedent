# Product

_The rules for precedent. A line marked **Proposed** isn't a rule yet: it waits on the decision it names, and nobody builds from it._

## Premise

- **Problem:** a product built by many agents has a big organisation's communication problem. Decisions and taste don't reach whoever is doing the work, and nothing notices when the code drifts from them. The more agents there are, the worse it gets (§19).
- **For:** the user first, then other people who build with coding agents (§3).
- **What it is:** a framework for keeping many agents building to one product constitution (§16, §19). It has three parts: a way of writing down rules, decisions and RFCs, a command-line tool that checks they still agree with the code and tests, and a skill for judgement, such as interviewing, writing decisions, classifying RFCs and review (§7).
- **Done when:** every rule has an example that fails without its check, this repo passes its own check in CI, three of the user's own repos pass with no known false alarms, and a clean machine can install it from the README alone (§20).

## Rules

- How we got here matters as much as getting here, so every decision leaves a trail: what was chosen, why, and what was refused. The skill asks for it, and `check` never reports it missing (§6, §20).
- A decision is rewritten in place. A replaced decision is never reported just because it isn't marked superseded (§1).
- A decision is a numbered entry, `## 7. Title: **choice**`, with a date. An em dash works in place of the colon, because existing files use one. The choice is the bold text in the heading after the colon or em dash, and the date is any `YYYY-MM-DD` in the entry, with or without the word "Decided". Code, tests and rules cite it as `§7`. Its reason, refused options and bead link are optional, so leaving them out is never a finding (§6).
- An RFC is a file named `NNNN-title.md` directly in the `rfcs` folder. It starts with a bullet-list header. Its index is the table in `README.md` there, and the number in a row's first cell may be a link (§6).
- An RFC's status is Draft, Accepted or Refused: the first of those words in the Status item of its header, in any case. A status with none of them is a warning. An optional `Built:` line in the header says what shipped and when. `status` lists accepted RFCs without one as not marked built, and `check` never reports it (§13).
- An accepted RFC names its decision with a `§7` in its header or in the index's Decision column (§13).
- Any `§7` in code or tests is a citation, wherever it sits in the line, in backticks or not. The rules file, the decisions file and accepted RFCs, with their index rows, are checked the same way, except that code spans and code blocks in them are examples. Draft and refused RFCs are not checked. The CLI never asks for a reason. The skill does (§8, §9).
- `RFC 0012`, with a leading zero, is the repo's own RFC. Other RFC numbers are ignored. A `§N` right after any RFC number belongs to that RFC, even with a link between them, so `RFC 0012 §4` and `[RFC 0012](rfcs/0012-reminders.md) §4` cite only the RFC, and `RFC 6761 §4` cites nothing here (§9).
- `precedent.toml` says where the rules, decisions, RFCs, code and tests are, and what to ignore. Its keys are `rules`, `decisions`, `rfcs`, `code`, `tests` and `ignore` (§8). `init` detects these and writes the file. Every other command reads only the file for the layout (§8).
- Every file in a listed folder is read, hidden files too, except `.git`, the `ignore` paths and files named by the repo's own `.gitignore` files. Each file is read once, as its most specific kind: the rules file, the decisions file and everything in the `rfcs` folder never count as code or tests, even when a listed folder holds them, and `check` counts the files it leaves out that way. Links to folders aren't followed, and are counted. A file with a zero byte isn't text and is skipped, except in the rules file, the decisions file, the RFC files and the RFC index, where it is an error. Text that isn't UTF-8 is an error, but one leading byte order mark is ignored. Anything that isn't a regular file, a folder or a link is a file it can't read (§8).
- A path listed in `precedent.toml` that doesn't exist, an `ignore` path included, is an error. `check` prints what it scanned and what it left out (§8).
- With no `precedent.toml`, broken TOML, an unknown key, no `decisions` key, or a listed path that is absolute or has a `..` part, `check` stops with exit code 2 and says why. The other keys may be left out, and the summary says which (§8).
- The CLI is one Rust binary (§2).
- It names no user, employer or private project in its code, examples or output. Examples are made up (§3).
- `check` fails on errors: a reference to a decision or RFC that doesn't exist, two decisions or two RFCs with the same number, a listed path that doesn't exist, or a file it can't read. A broken link in a listed folder is a file it can't read, reported at the link (§10).
- A missing rules, decisions or `rfcs` path is one error, and the citations that depend on it aren't reported as well. With no `rfcs` key, citing an RFC with a leading zero is an error saying no RFC folder is listed. Citations in an RFC with an unknown status aren't checked (§10).
- `check` passes with warnings: a decision with no choice or no date, an RFC missing from the index, an RFC whose status is none of Draft, Accepted or Refused, or an accepted RFC that names no decision. With `--strict`, warnings fail too (§10).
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

- `check`: pass or fail, for hooks and CI. Exit code 0 is a pass, 1 is a fail and 2 means it couldn't run. `check --strict` fails on warnings too (§10).
- `status --json`: what the skill reads, including accepted RFCs not marked built (§7, §13).
- `impact`: the code and tests citing each decision this branch changed. `impact §7` shows one decision (§11).
- `coverage`: decisions no test cites, split into deliberate and gaps (§12).
- `init`: set up a repo. `init --beads` sets up beads too (§8, §14).
- `skill install`: install the matching skill, `precedent`. It replaces `storyboard` (§17).

## Sharing

- Licensed under MIT or Apache-2.0, whichever the person using it prefers (§17).
- Installs on Mac and Linux from Homebrew, mise or an install script, without needing Rust. `cargo install precedent` works too (§17).
