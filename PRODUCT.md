# Product

_The rules for precedent. A line marked **Proposed** isn't a rule yet: it waits on the decision it names, and nobody builds from it._

## Premise

- **Problem:** a product built by many agents has a big organisation's communication problem. Decisions and taste don't reach whoever is doing the work, and nothing notices when the code drifts from them. The more agents there are, the worse it gets (§19).
- **For:** the user first, then other people who build with coding agents (§3).
- **What it is:** a framework for keeping many agents building to one product constitution (§16, §19). It has three parts: a way of writing down rules, decisions and RFCs, a command-line tool that checks they still agree with the code and tests, and a skill for judgement, such as interviewing, writing decisions, classifying RFCs and review (§7).
- **Goal:** 0.1, the first public release. A stranger can install it, run it on a normal repo without false alarms, and trust what it reports (§20).
- **Done when:** every rule that `check` enforces has an example that fails without its check, this repo passes `check --strict` in CI, the 21 repos it was tried on in December 2026 show no known false alarms, the user has looked through every decision made for them, and a clean machine can install the release build and run `init` and `check` from the README alone (§20).

## Rules

- The developer experience is plain, simple and human. That covers the commands, flags, output, errors, `precedent.toml`, the README and the skill: few flags, defaults that work, output a person understands on first read, and errors that say what to do next (§21).
- How we got here matters as much as getting here, so every decision leaves a trail: what was chosen, why, and what was refused. The skill asks for it, and `check` never reports it missing (§6, §20).
- The code is the record of how things work now. A decision says what was chosen and why, not how it's built. Code cites a decision only where someone might otherwise undo it by mistake, and code that cites nothing is normal (§25).
- A decision is rewritten in place. A replaced decision is never reported just because it isn't marked superseded (§1).
- A decision is a numbered entry, `## 7. Title: **choice**`, with a date. An em dash works in place of the colon, because existing files use one. The choice is the bold text in the heading after the colon or em dash, and the date is any `YYYY-MM-DD` in the entry, with or without the word "Decided". Code, tests and rules cite it as `§7`. Its reason, refused options and bead link are optional, so leaving them out is never a finding (§6).
- An RFC is a file named `NNNN-title.md` directly in the `rfcs` folder. It starts with a bullet-list header. Its index is the table in `README.md` there, and the number in a row's first cell may be a link (§6).
- An RFC's status is Draft, Accepted or Refused: the first of those words in the Status item of its header, in any case. A status with none of them is a warning. An optional `Built:` line in the header says what shipped and when. The change that finishes the work, or a part of it, adds or updates it, and the review of that change confirms it. `status` lists accepted RFCs without one as not marked built, and `check` never reports it (§13).
- An accepted RFC names its decision with a `§7` in its header or in the index's Decision column (§13).
- Below its header, the text of an accepted RFC stays as it was accepted, except that a citation of a decision that is gone is fixed (§9), and a name the user wants gone is taken out, with the clauses that depend on it. Where it disagrees with a rule or a decision, the rule or decision wins (§13).
- Any `§7` in code or tests is a citation, wherever it sits in the line, in backticks or not. The rules file, the decisions file and accepted RFCs, with their index rows, are checked the same way, except that code spans and code blocks in them are examples. Draft and refused RFCs are not checked. The CLI never asks for a reason. The skill does (§8, §9).
- Every number in a list or range is a citation, as in `§1, §9`, `§§1, 2 and 9` and `§4-6`, and a list right after an RFC number belongs to that RFC. After a single `§`, bare numbers joined by a comma, `and`, `or` or `&` count only when the list ends the line or closing punctuation follows, so `§3, 5 minutes` cites only `§3`. A number followed by a dot and a digit, as in `§3.5`, cites decision 3 when there is one and is ignored when there isn't, because standards number their sections that way. A number only inside a range is treated the same way when either end is written so (§9).
- `RFC 0012`, with a leading zero, is the repo's own RFC. Other RFC numbers are ignored. A `§N` right after any RFC number belongs to that RFC, even with a link between them, so `RFC 0012 §4` and `[RFC 0012](rfcs/0012-reminders.md) §4` cite only the RFC, and `RFC 6761 §4` cites nothing here. A `§N` after the list ends still counts, with all its digits (§9).
- `precedent.toml` says where the rules, decisions, RFCs, code and tests are, and what to ignore. Its keys are `rules`, `decisions`, `rfcs`, `code`, `tests` and `ignore` (§8). An item in `tests` may also be a file name pattern such as `*_test.go` (§12). `init` detects these and writes the file. Every other command reads only the file for the layout (§8).
- Every file in a listed folder is read, hidden files too, except `.git`, the `ignore` paths and files named by the repo's own `.gitignore` files. Each file is read once, and the rules file, the decisions file and the `rfcs` folder never count as code or tests. [Reading files](docs/reading-files.md) has the detail (§8).
- A file that isn't text, because it has a zero byte or isn't valid UTF-8, is skipped, except in the rules file, the decisions file, an RFC file or the RFC index, where it is an error. One leading byte order mark is ignored. Anything that isn't a regular file, a folder or a link, such as a named pipe, is a file it can't read, and is never opened. Links to folders aren't followed. `check` counts what it leaves out (§8).
- A path listed in `precedent.toml` that doesn't exist, an `ignore` path included, is an error. So is a pattern in `tests` that matches no file, that is only `*`, or that has no `code` path to look in. `check` prints what it scanned and what it left out (§8).
- With no `precedent.toml`, broken TOML, an unknown key, no `decisions` key, or a listed path that is absolute or has a `..` part, `check` stops with exit code 2 and says why. The other keys may be left out, and the summary says which (§8).
- The CLI is one Rust binary (§2).
- It names no user, employer or private project in its code, examples or output, except in the address it installs from. Examples are made up (§3, §17).
- `check` fails on errors: a reference to a decision or RFC that doesn't exist, two decisions or two RFCs with the same number, a decisions file with no entry when something cites a decision, a listed path that doesn't exist, or a file it can't read. A broken link in a listed folder is a file it can't read, reported at the link (§10).
- A missing rules, decisions or `rfcs` path is one error, and the citations that depend on it aren't reported as well. A decisions file with no numbered entry is one error too when something cites a decision, and those citations aren't reported as well. With nothing cited it passes, so a new project passes after `init`. With no `rfcs` key, citing an RFC with a leading zero is an error saying no RFC folder is listed. Citations in an RFC with an unknown status aren't checked (§10).
- A rules file, a decisions file, an RFC or the RFC index with an unfinished merge in it is one error. Nothing else is reported about that file, and the citations that depend on it aren't reported (§10, §18).
- `check` passes with warnings: a decision with no choice or no date, an RFC missing from the index, an RFC whose status is none of Draft, Accepted or Refused, or an accepted RFC that names no decision. With `--strict`, warnings fail too (§10).
- This repo runs `check --strict` (§10).
- When a branch changes a decision, `impact` lists every place that cites it, with its file and line: code, tests, and the rules file, other decisions and accepted RFCs. That list is never an error or a warning (§11).
- `impact` then lists the other decisions cited by what the branch changed: anywhere in a changed code or test file (one that was only moved doesn't count), or on a changed line of the rules file, an accepted RFC or its index row (an RFC or index that was moved and edited counts whole). It gives each one's title and choice, and the files or lines. It says what to reread, never that something is wrong, and doesn't name a changed file that cites nothing (§11).
- `impact` compares the working tree with the commit where the branch left main, and prints which commit that is. Main is the first of `origin/HEAD`, `origin/main`, `origin/master`, `main` and `master` that exists. It reads history with the `git` command and never fetches. When it finds no main, it stops with exit code 2 and says what to fetch (§11).
- A decision changed when its entry's text differs, with runs of white space counted as one space, or when the entry is gone. A new entry is listed as added. The base's own `precedent.toml` says where its decisions file was, and a base without one has no decisions (§11).
- A base `precedent.toml` or decisions file that is a link, or a decisions file under a linked folder, stops `impact` with exit code 2, and so does a base decisions file that isn't readable text, or a decisions path that was a folder at the base (§11).
- CI prints the `impact` list in the job's log and on its summary page, which the PR links to. That step never fails the job (§11).
- A decision that needs no test says so in its entry, at the start of a line: `**No test:** reason`. `coverage` lists those as deliberate and every other decision no test cites as a gap. A line with no reason is still a gap. When a test cites a decision that has the line, `coverage` says the line is out of date. `check` never reports a missing test (§12).
- A test is a file under a `tests` path, or a file under a `code` path whose name matches a pattern in `tests`. In a pattern, `*` stands for any characters and nothing else is special. It is compared with the file's name, never its folder. A file under both `code` and `tests` is a test. With no `tests` key, `coverage` says so and every decision without a `**No test:**` line is a gap (§12).
- `status`, `impact` and `coverage` exit with code 0 when they ran and 2 when they couldn't, which includes a decisions file that can't be read or has an unfinished merge. When `check` would find errors, they say how many, that their list may be incomplete, and to run `check` (§22).
- `status`, `impact` and `coverage` print text. Only `status` takes `--json`, and `docs/json.md` lists its fields (§22).
- With no numbered entry in the decisions file, `status`, `impact` and `coverage` say so and show how to add one (§22).
- `check` prints how many citations it found under each path it scanned (§22).
- Every finding points at a file, and a line where there is one, and says how to fix it (§18).
- The CLI never calls a model, uses the network or sends telemetry. The same files always give the same result (§7).
- precedent runs git so that a repo's own git settings can't run a program or fetch anything (§7).
- The CLI never changes or removes a decision, and never edits a rule. From 0.2 it may add a decision (§7).
- Beads is optional. A bead id is plain text to the CLI, never looked up and never reported. `init --beads` sets beads up with its files kept out of git and no agent files written, does nothing when `.beads` exists, and prints the install command when `bd` is missing. The skill offers to run that command (§14).
- `init` never replaces or deletes a file. The one file it adds to is a git hook that is already there. It prints what it wrote, what it left alone and why, and what to do next. A second run changes nothing (§23).
- `init` looks for `PRODUCT.md`, `DECISIONS.md` and an `rfcs` folder, in any case, at the root and then in `docs`. Every other top-level folder with a file git doesn't ignore is listed as code, or as tests when it is named `test`, `tests`, `spec` or `specs`. When a file `check` would read in a code folder, and git doesn't ignore, is named like `*_test.go`, `*.test.*`, `*.spec.*`, `test_*.py` or `*_test.py`, `init` lists that pattern under `tests`. Hidden folders, `docs`, `examples` and `precedent` aren't listed, and `init` names what it left out. The last holds the skill's logs and hand-over page. Links to folders and git repos at the top aren't listed either, and are named. With no code folder, and a file at the top that isn't hidden and isn't a record, `init` says files at the top aren't listed and that `code = ["."]` checks them, the README included. It never writes `"."` itself (§23).
- With no decisions file, `init` writes a `DECISIONS.md` with a title, one line on what goes in it, and no entry. If it finds a folder that looks like decision records, it names the folder and says what to do (§23).
- `init` adds a marked block to the `pre-commit` hook, right after its first line, and writes the hook when there is none. Outside a git repo it adds no hook and says so. The block runs `precedent check` on the files on disk and stops the commit when that exits with anything but 0. When it passes and a tracked file has changes that aren't staged, the block says so. When `precedent` isn't installed, or the branch has no `precedent.toml`, the block says nothing was checked and lets the commit through (§23).
- `init` leaves the hook alone and says what to do when the hook isn't a shell script, may pass itself to another program, is a link, has Windows line endings, holds only part of the block, is one husky rewrites, or is in a folder outside the repo and its worktrees. It does the same in a subfolder of a git repo, because git runs hooks from the top (§23).
- A hooks folder that ends in `.husky/_` is husky's, even when husky's files are gone. When a repo has a `.husky` folder that git doesn't take its hooks from yet, `init` says the hook it added to will stop running once husky is set up (§23).
- A hook that isn't executable gets the block and keeps its mode, and `init` says git won't run it (§23).
- `init` says a hook already runs `precedent check` only when the whole block is there and nothing but comments, blank lines and other precedent blocks comes before it. Otherwise it says the block may not run (§23).
- When `precedent.toml` is already there, `init` detects nothing and writes no decisions file (§23).
- `init --beads` runs `bd` only in the main checkout of a git repo, with usage reporting off, and never changes the user's own `bd` settings (§14, §23).
- Inside git's own folder or a bare repo, `init` writes nothing. In a worktree of a bare repo, `init --beads` says there is no main checkout and leaves beads alone (§23).
- `init` exits with code 0 when it finished, 1 when `bd` failed and 2 when it couldn't run or couldn't write (§23).
- `init` prints the commands to run in CI. From a release after 0.1, it writes `.github/workflows/precedent.yml` for a repo with a `.github` folder or a GitHub remote, and never edits another workflow (§23).
- `skill install` takes no flags. It writes the skill to `.claude/skills/precedent` in the home folder of whoever runs it, where Claude Code looks (§24).
- precedent supports every agent. For any agent other than Claude Code, and for anyone who prefers it, the skill is installed with `npx skills add dariye/precedent` (§24).
- The skill's files carry the version they are written for. The binary bundles the files as they are in the repo. `npx skills add` takes them from main, so the version on main goes up only in the change that is released next, and the skill there never needs a command that isn't released or about to be. Installing again with `skill install` replaces the files nobody edited. At an edited file, a file of the user's own where a new one belongs, or a link where one of the skill's files or folders goes, it stops, changes nothing, names what is in the way and says what to do. It exits with 0 when the skill is installed and current, and 2 otherwise (§24).
- The skill covers interviewing for a new product, settling one decision, writing an RFC and classifying it, accepting one, a fresh reader's review of the rules against each other, comparing code with the rules, handing over to a builder, the loop that repeats until the product is ready to build, and `adopt`, which gets the decisions out of a project that already exists (§24).
- `adopt` is for a project with code and few or no decisions. It reads the README, the docs, any decision records, `AGENTS.md` or `CLAUDE.md`, the tests and the commit messages before it asks anything. It lists what looks like a decision, with where it found each (§24).
- `adopt` puts first what someone could undo by mistake and what is hard to put back, and shows ten at most. More can wait for another round. It never tries to write down the whole codebase (§24).
- In `adopt`, the user keeps, changes or drops each one, and only a kept one is written as a decision. When nobody remembers why, the entry says "The reason wasn't recorded." It never makes up a reason (§24).
- What the user drops in `adopt` goes on a list in `precedent/dropped.md`, and a later round leaves it out. One is raised again only if its source changed or a new goal touches it. The list holds no decisions, and a drop doesn't mean the thing may be removed (§24).
- `adopt` leaves decision records where they are. One that still holds becomes an entry that links to it (§24).
- `adopt` proposes citations last: for each entry, the one or two places in the code where someone might undo it (§24, §25).
- After `decide` writes an entry, it proposes citations the same way, and a test that is already there if it would fail when someone undoes the decision. Only what the user accepts is added (§24, §25).
- For a migration, `adopt` sorts what it finds into three. What must stay the same gets an entry, and a test before the code moves, and `coverage` lists the ones without a test. What changes on purpose has its entry rewritten when it changes, and `impact` then lists the places that cite it, but not code that does it the old way without citing it. What isn't decided yet is a line marked Proposed in the rules file. The goal and `Done when:` say when the migration is over (§24).
- The skill has one file format, no scripts, no short forms such as `/decide`, and no command for shortening old decision files. It writes no superseded marks or amendment notes, and marks a withdrawn RFC as Refused (§24).
- Ready to build means `check` passes, no question is open, and a fresh reader found nothing serious. A review counts while the rules, decisions and RFCs are the same as at the commit it read. The loop stops at a number of reviews agreed with the user, and stopping there is never called ready (§24).
- A job that changes files commits only those, and never skips a git hook. precedent doesn't say how a project uses version control or releases. The project's own docs do: whether to ask first, work on a branch, push or merge. Nothing needs a remote (§24).
- The skill starts from `precedent status --json`, runs `coverage` and `impact` in reviews, and never counts for itself what the CLI reports. When its version isn't the binary's, it says to update the older one: precedent itself, or the skill, with `skill install` or the way it was installed. When no newer precedent is out yet, it says so and goes on (§24).
- The skill writes a decision only when the user confirmed it in one restated line, or asked someone to decide in their place, once or as a guide. Then the entry says who decided. It never accepts an RFC in the session that drafted it (§24, §26).
- In an interview and in `adopt`, the skill asks once what a builder should look at to see what good looks like, such as screens, copy, a design file or another product. The rules file points to them under Examples, and precedent never stores or judges one (§28).
- The page a builder starts from lists the examples, to look at before building. When the work is done, the skill asks the user to compare the result with them, and never says itself that it feels right. Where an example disagrees with a rule or a decision, the rule or decision wins (§28).
- The rules file names the current goal, such as v0, beside `Done when:`, and both are rewritten in place for the next goal. It also names the guide, if there is one, until that goal is reached (§26).
- The user may name a guide, a person or a model, for one goal. The guide settles open questions that stand in the way of that goal and accepts RFCs it didn't draft. Its role ends when the goal is reached or the user says so (§26).
- Four things always go to the user: changing the goal, reversing a decision the user made, changing who may decide, and anything public, costly or hard to undo. The exception is something public, such as a release, that the project's own docs let agents do (§24, §26).
- A guide's decision holds as soon as it's written. Before a goal counts as reached, the user looks through every decision the guide made since the user last looked, the hardest to undo first (§26).
- A guide may hand over to a builder while the only open questions wait for the user. The page lists them and says the product isn't fully ready (§26).
- A guide's entry says `by the guide`. It writes a decision only for a choice someone could reasonably have made the other way, and the rest stays in the code (§26).
- A builder stops only for a choice the user would want a say in that nothing covers: what people see or can do, what is stored, or a public interface. It asks the guide, or the user when there is none. Everything else it settles in the code (§25, §26).
- Anything a reader needs to follow a decision or build an RFC is in the repo, not only in beads (§14).
- A pass is never described as proof that code follows a decision (§7).

## Commands

- `check`: pass or fail, for hooks and CI. Exit code 0 is a pass, 1 is a fail and 2 means it couldn't run. `check --strict` fails on warnings too (§10).
- `status`: the paths in `precedent.toml`, how many decisions there are, each RFC with its status, the decision it names and its `Built:` line, the accepted RFCs not marked built, and how many errors and warnings `check` finds. `status --json` is what the skill reads (§7, §13, §22).
- `impact`: every place citing each decision this branch changed, then the decisions cited by the other things it changed. `impact §7`, also written `impact 7`, lists the places citing one decision, changed or not, and needs no git (§11).
- `coverage`: decisions no test cites, split into deliberate and gaps (§12).
- `init`: set up a repo. `init --beads` sets up beads too (§8, §14, §23).
- `skill install`: install the matching skill, `precedent` (§17, §24).

Every command prints the same words and layout in a terminal, a pipe and CI. Colour shows only in a terminal, never when `NO_COLOR` is set and not empty, and never carries meaning on its own. `status --json` is never coloured (§27).

Text that comes from the repo, such as names, titles and messages from git, is shown as text: control characters are shown as escapes, and it can't start a CI workflow command. JSON is unchanged (§27).

## Sharing

- precedent goes public with the first release, once it passes on the user's own repos. The public repo is a new one that takes this name, with a cleaned copy of every commit, and the first repo stays private. The user makes it public (§15).
- Licensed under MIT or Apache-2.0, whichever the person using it prefers (§17).
- Installs on Mac and Linux from Homebrew, mise or an install script, without needing Rust. `cargo install precedent` works too (§17).

## Examples

- `assets/logo-light.svg` and `assets/logo-dark.svg`: the logo.
- `assets/how-light.svg`, `assets/think-light.svg` and `assets/cli-light.svg`: how a picture looks, each with a dark twin.
- `README.md`: how precedent writes to a reader.
- The console blocks in `docs/commands.md`: how output looks.
