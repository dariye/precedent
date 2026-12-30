# Decisions

_Outcomes only. Each entry is rewritten to stay true; git and the named bead keep the history. Where anything else disagrees, this file wins._

## 1. Changing a decision: **rewritten in place**

Decided 2026-12-23. Reasoning: precedent-49l. A reader should find only what is true now, and a checker shouldn't wait for a "superseded" mark that never comes.
**Refused:** dated amendment chains, append-only entries.

## 2. Language: **Rust**

Decided 2026-12-23. Reasoning: precedent-ci5. One binary runs the same in any repo, in git hooks and in CI.
**Refused:** Rattle, which only targets x86-64 Linux.

## 3. Audience: **the user first, built to be shared**

Decided 2026-12-23. Reasoning: precedent-3j6. It has to work on the user's own repos before anyone else is asked to try it.

## 4. Scope: **all of it, one decision at a time**

Decided 2026-12-23, and changed by the user 2026-12-28. Reasoning: precedent-996.

- The whole first plan gets built, and later work follows the goal in `PRODUCT.md` (§20). An agent removed `docs/build-plan.md` from the repo on 2026-12-26 from an outline shown to the user, and the user kept that the same day; git keeps the file.
- The user, or someone they asked to decide (§26; approved 2026-12-28; An agent added the reason: §26 already lets a guide settle questions), settles each open decision one at a time and in order, and the work runs through Paseo.

## 5. Name: **precedent**

Decided 2026-12-23 as a working name, and made final by the user on 2026-12-26, because publishing to crates.io can't be taken back. Reasoning: precedent-wlf. A precedent is a past decision that binds later ones until it is overruled.

## 6. File format: **numbered entries, cited as §N**

Decided 2026-12-23, and changed by the user 2026-12-30 (RFC 0007). Reasoning: precedent-6vi.1, precedent-8a1, precedent-wkm, RFC 0007.

- **Entries:** This format suits rewriting in place (§1), and the user's repos already cite decisions as `§N`. An entry needs a number, title, choice and date. The choice is the bold text in the heading after the colon or em dash. The date is any `YYYY-MM-DD` in the entry, because one of the user's repos never writes "Decided". Reason, refused options and bead link are optional.
- **Permanent numbers (2026-12-30, RFC 0007):** A number is the decision's address and is never reused, even after its entry is removed. Cost: nothing checks this, because `check` reads one version of the file and can't see a removed number.
- **RFCs:** An RFC is a file named `NNNN-title.md` directly in the `rfcs` folder, starting with a bullet-list header. The RFC index is the table in `rfcs/README.md`, and the number in a row's first cell may be a link.

**Refused:** `D-007` entries with status fields; supporting two formats; requiring the word "Decided"; counting any bold text in the heading as the choice; treating every file that starts with four digits as an RFC, because one repo keeps demo files that share RFC numbers.

## 7. CLI and skill: **facts in the CLI, judgement in the skill**

Decided 2026-12-23, and changed by the user 2026-12-26, 2026-12-28 and 2026-12-30. Reasoning: precedent-6vi.2, precedent-p8c, RFC 0007, RFC 0008, RFC 0009.

- **Repeatable checks:** The same files always give the same result from every command except `impact`, `init` and setup, so CI can block a merge on `check`. A pass means the links and records hold up, not that the code follows the decision. An agent added the detail: `init` and setup are excepted because they also look at what else is on the machine, such as whether `bd` is installed.
- **No editing commands (settled 2026-12-28):** There is no command to add a decision and no `show`. The CLI never adds, changes or removes a decision, and never edits a rule, because it can't tell who was allowed to decide; that stays with the skill and people. Under RFC 0007 (2026-12-30), `entries --json` includes each entry's text for other programs (cost: an agent can use it as the refused `show`, though opening the file is shorter).
- **Safe git reads (approved with the plan 2026-12-27):** precedent runs git so a repo's own git settings can't run a program or fetch anything, because reading a repo shouldn't run what it holds.
- **Local beads in `impact` (RFC 0008, 2026-12-30):** `impact` also lists open work from beads on this machine (§14). Cost: its output can differ between machines or between a laptop and CI because beads often aren't in git; `check`, the only gate, never reads them. Because a repo's beads settings can send `bd` to a server or another project's beads, `impact` hides those settings from `bd` and refuses a beads folder that is a link or has a link anywhere in its database, so reading a repo opens no connection and shows no other project's work. What counts as keeping beads elsewhere (settled 2026-12-30): a `redirect` file, or settings or `.env` naming a database path, another beads folder, another backend, a shared server, or a server mode that `bd` follows from that file; a host, port or data folder alone doesn't count because `bd` ignores them without a server mode. An agent added the detail: in `.env` only another beads folder, a shared server or a server mode counts, because `bd` doesn't follow a database path or a backend named there.
- **Homebrew install exception (RFC 0009, 2026-12-30):** precedent itself opens no connection, except in guided setup by plain `precedent` in a terminal, which runs `brew install beads` after a yes to its own question showing that command (§14), defaulting to yes (settled by the user). What brew fetches and reports is brew's. Nothing else can start it: not `init`, not a flag, not a run without a terminal. Cost: a first exception to never using the network, because one yes starts a program that does.

**Refused:** model calls; network access by precedent itself; telemetry; any installer but Homebrew; a script from the internet; printing the brew command without ever running it, which leaves a newcomer two more commands to run; a command that adds a decision; a `show` command; editing or removing entries or rules from the CLI.

## 8. Repo layout: **declared in `precedent.toml`, written by `init`**

Decided 2026-12-23, and changed by the user 2026-12-30. Reasoning: precedent-6vi.3, precedent-l94, precedent-le8, precedent-lph, precedent-xrz, precedent-tke.

- **Explicit paths:** Nothing is guessed at check time, so a wrong guess can't skip a folder and still pass. Keys are `rules`, `decisions` and `rfcs` (one path each), and `code`, `tests` and `ignore` (lists, where `tests` items may be file name patterns, §12), all relative to the repo root. The rules file is scanned for citations too, because a rule can cite a removed decision just as code can. Any missing listed path (`ignore` included) is an error, and `check` prints what it scanned and what it left out.
- **Invalid config:** Missing `precedent.toml`, broken TOML, an unknown key, no `decisions` key, or a path that is absolute or has `..` stops `check` with exit code 2 and says why (a path leaving the repo root would be read by nothing and still pass). Other keys may be omitted, and the summary says which.
- **`.gitignore`, overlap, encoding and `.beads`:** Files matched by the repo's `.gitignore` files aren't read, because a build folder present locally but not in CI would otherwise need an `ignore` entry and a missing `ignore` path is an error (cost: a tracked file matching `.gitignore` isn't read, so `check` counts those). Each file is read once, and a record file never counts as code or tests (cost: a script in `rfcs` isn't checked, so `check` counts those in its summary). An agent added the detail: records under `rules`, `decisions` and `rfcs` are read even when an `ignore` path covers them. Non-UTF-8 files are skipped and counted with non-text files (settled 2026-12-25, because a PDF or key in a test folder isn't a mistake; cost: citations in a source file in an old encoding aren't read or reported), while invalid UTF-8 in `rules`, `decisions`, RFCs and the RFC index stays an error because those are always meant to be read. `.beads` is never read as code or tests, like `.git` (settled 2026-12-30, because with `code = ["."]` a text file in `.beads` would otherwise be checked and let a bead block a commit, §14). [Reading files](docs/reading-files.md) has the rest.

**Refused:** detection on every run; unwritten defaults; leaving the rules file out; listing only `ignore` paths in `precedent.toml`; reading files loosely; carrying on after a bad config, because a typo would quietly skip a folder; stopping when a listed folder holds a record file; leaving that overlap as a known limit; an error for every file that isn't UTF-8; patterns in the other keys, because listing a folder covers them.

## 9. Citations: **any `§N` or list of them in code, tests, the rules file, decisions or accepted RFCs counts, no reason required**

Decided 2026-12-24. Reasoning: precedent-6vi.4, precedent-l94, precedent-50f, precedent-3en, precedent-b73, precedent-5zs.

- **Where citations count:** Existing code already cites this way, nearly always with a reason beside it. In code and tests, `§N` in backticks counts because scripts hold real citations in template strings. In `rules`, `decisions` and RFCs, code spans and code blocks are examples and never count. Among records, `decisions` and accepted RFCs with their index rows are checked, because draft or refused RFCs may name unwritten decisions (cost: removing a decision means fixing every accepted RFC that cites it).
- **Lists and ranges:** Every number in a list counts, ranges included (settled by the user), because reading only the number right after `§` let missing decisions pass; `§§1, 2 and 9` and `§4-6` are read whole. After a single `§`, a bare number can be a count or a date (`§3, 5 minutes` would otherwise cite decision 5), so `§1, 2 and 9 say` cites only decision 1 (confirmed 2026-12-25): a bare number there counts only in a tight range or in a list that ends the line or is closed by punctuation. An agent added the detail, kept by the user 2026-12-26: the agents who planned the work chose the rest of how to tell a list from a count or a date. [Reading files](docs/reading-files.md) has the detail.
- **Dotted numbers (settled 2026-12-25):** A number followed by a dot and a digit (such as `§3.5`) cites that decision when it exists and is ignored when it doesn't, because standards number sections that way and some repos cite parts of their own decisions so. A plain `§36` with no decision 36 stays an error. Costs: a mistyped `§36.2` isn't reported, and a standard's `§3.5` counts as decision 3 where one exists. When a branch removes a decision, `impact` still lists places citing it with a dot because `check` doesn't. An accepted RFC naming only such a missing decision counts as naming none.
- **RFC numbers:** An RFC number with a leading zero (`RFC 0012`) is the repo's own; any other RFC number is ignored. A list right after any RFC number belongs to that RFC (settled by the user), so its later sections aren't read as this repo's decisions.

**Refused:** a strict marker such as `@ref`; reporting a citation that has no reason; counting backticks everywhere or nowhere; checking draft and refused RFCs; checking no records; reading only the number right after `§`; warning that only the first number was read; reading every bare number after a single `§`; ignoring every number with a dot; reporting every one. An agent added the detail: the agents who planned the work also refused reading a spaced dash or an em dash as a range.

## 10. Findings: **errors block, warnings don't**

Decided 2026-12-23. Reasoning: precedent-6vi.5, precedent-can, precedent-qes, precedent-3en, precedent-m1c, precedent-le8, precedent-lph, precedent-1wc.

- **Errors:** broken references, duplicate decision or RFC numbers, missing listed paths, unreadable files, a `tests` pattern matching no file (its tests would count as code), and an unfinished merge in `rules`, `decisions`, an RFC or the RFC index (one error, because half of what the file says would be wrong). A decisions file with no readable entry is one error when something cites a decision and says how to write an entry (settled 2026-12-26, because one error per citation hides the single cause); with nothing cited it passes, so a new project passes after `init`.
- **Warnings:** missing details (a choice, a date, an RFC index row, a status that isn't Draft, Accepted or Refused, or the decision an accepted RFC became). Citations in an RFC with an unknown status aren't checked, because its warning comes first.
- **Strict mode:** `check --strict` makes warnings block too; this repo runs it from the start.

**Refused:** a baseline file of old findings; a full clean-up before a repo can start; letting two RFCs share a number; skipping a broken link without a finding.

## 11. What to reread: **what cites a changed decision, and what changed code cites, never blocking**

Decided 2026-12-23, 2026-12-25 for what changed code cites, and 2026-12-30 for open work. Reasoning: RFC 0008, precedent-6vi.6, RFC 0001 (accepted overnight by an agent for the user, kept by the user 2026-12-26), RFC 0004 (accepted by the user).

- **Never blocking:** The CLI can't tell a wording fix from a real change, and one decision can be cited in 50 places. CI prints the list in the job log and on its summary page (which the PR links to) and never fails the job. The skill has the builder and reviewer go through it.
- **Base and working tree:** `impact` compares the working tree with the commit where the branch left main, so uncommitted work counts. It takes no base flag (§21); when main can't be found, the error says what to do.
- **Code, tests and records:** `impact` lists every place citing a changed decision (code, tests, and records §9 checks), then lists the decisions cited by changed code, tests and record lines, because most drift leaves the decision unchanged (of 28 mistakes planted in two projects, the first list pointed at 4 and the second at 16 more). Code and test files count whole; records count by changed lines. An agent added the detail: the decisions file isn't read for this second list, as RFC 0004 says. A changed file citing nothing is normal and never named.
- **Summary lines (approved with the plan 2026-12-28):** `impact` names its decision numbers at the start and again just before the final decision-count line, with one labelled line for changed decisions and one for decisions to reread. An agent added the reason: a reader who takes only the first or last lines of a long list still sees every number. An agent added the detail: the words of the two lines, where they sit when there is only one list, and that the first reads `Added:` when every decision in it is new.
- **Open beads (RFC 0008, 2026-12-30):** Under each changed decision, `impact` also lists open beads that cite it, of every type `bd list` shows, because open work goes stale when a decision changes and the other lists cover only code, tests and records. Types `bd list` hides unless asked (such as gates and templates) don't count (settled 2026-12-30). A bead cites a decision with `§N`, read as in code (§9), in its title, description, design or acceptance criteria; notes and comments don't count because they tell what happened. This list is never a finding. Costs: the bead that asked for the change is usually listed too, and work that doesn't cite the decision isn't seen.

**Refused:** warning until each place is edited or acknowledged; blocking until every citing file is edited; comparing only commits; a `--base` flag; a comment on the PR, which needs a token that can write to it; counting only citations near the changed lines, which misses 5 of those 16; a separate command, which people forget.

## 12. Decisions with no test: **a `**No test:**` line, shown only by `coverage`**

Decided 2026-12-23. Reasoning: precedent-6vi.7, precedent-z0u, and RFC 0001 (accepted overnight by an agent for the user, kept by the user 2026-12-26).

- **Reported only by `coverage`:** A missing test is normal between deciding and building, and a `check` warning would push people to write throwaway reasons. `coverage` lists a decision with `**No test:**` and a reason as deliberate, any other untested decision as a gap, a line with no reason as a gap, and a line on a tested decision as out of date. The skill runs it during review.
- **What counts as a test:** A file under a `tests` path, or a file in a code folder matching a `tests` pattern such as `*_test.go`. Patterns (settled 2026-12-26) cover Go and JavaScript projects that keep tests beside code without hand-listed files missing new ones. A pattern is a file name with no folder and only `*` is special, so there is little to learn (§21). Cost: a test written inside a code file doesn't count, so its decision shows as a gap.

**Refused:** a `check` warning when both the line and a test are missing; a list of exceptions in `precedent.toml`; finding test code inside source files, which differs for each language; patterns with folders in them.

## 13. RFC states: **Draft, Accepted or Refused, with an optional `Built:` line**

Decided 2026-12-23, and 2026-12-27 for taking a name out. Reasoning: precedent-6vi.8, precedent-m1c, precedent-7xe.

- **`Built:` line:** Approval and progress are separate facts, and RFCs are often built in parts. `Built:` says what shipped and when, such as `Built: 2026-12-03, slices 1-4`. The builder adds or updates it in the change that finishes the work or part of it, and the review confirms it (agreed 2026-12-26, because agents may merge without them). `status` lists accepted RFCs without `Built:` as not marked built, and `check` says nothing.
- **Accepted RFC text:** Below its header, an accepted RFC keeps its text as the record of what was proposed. Only two edits are allowed: fixing a citation of a removed decision (§9), and taking out a name the user wants gone along with clauses that depend on it (settled 2026-12-27, because the repo is public and such a name means nothing to a reader). Rules and decisions say what is true now and win where the two disagree.
- **Parsing status and decision:** Status is the `Status` item in the RFC's first list, where the first of `draft`, `accepted` or `refused` (in any case) wins: "Part A accepted 2025-05-01" is Accepted, and a status holding both draft and accepted counts as Draft when draft comes first. A status with none of the three is a warning (§10). The decision an RFC became is any `§N` in its header or in the index's Decision column.

**Refused:** Built as a third status; leaving progress to beads; exact words only, which would turn "Part A accepted" into an unknown status; silence on a status it doesn't know, which would hide an accepted RFC.

## 14. Beads: **optional, picked by default at setup, and `impact` lists open work**

Decided 2026-12-23, and changed by the user 2026-12-30 (RFC 0008, RFC 0009). Reasoning: RFC 0008, RFC 0009, precedent-6vi.9, and RFC 0002 (accepted overnight by an agent for the user, kept by the user 2026-12-26).

- **Role and `check`:** Beads holds the working record behind an RFC (tasks, design notes, evidence, reasoning), while the repo holds what a reader needs because beads may not be in git. The CLI reads bead ids in files as plain text and never looks them up, so a clone and CI get the same `check` result. When `init` sets beads up, its files stay out of git and no agent files are written; a repo that wants beads in git sets it up itself. `init` never installs `bd`: when missing, it says how to get it and the skill offers the install command, because precedent itself doesn't use the network (§7).
- **Default at setup (RFC 0009, 2026-12-30):** Beads is picked by default on a repo's first setup, because otherwise `impact`'s open-work list is empty and most people never learn why. `--tracker none` leaves it out, `--tracker beads` asks for it, and `--beads` keeps working as the second. The choice is called `tracker` so another one is a new value rather than a new flag, though none is built. With no flag, the `init` run that writes `precedent.toml` sets beads up when `bd` is installed, and a failure there doesn't fail `init`. When `bd` is missing, setup by plain `precedent` in a terminal can have Homebrew install it after a question of its own that defaults to yes (§7): beads stays picked by default, the yes is to that command alone, and the Enter that starts setup never downloads anything. `precedent.toml` doesn't record the choice because beads is on one machine and found by its folder, and an unknown key stops every older version. `bd` is stopped here after 30 seconds. Cost: having `bd` installed doesn't mean wanting it in every repo, so the report says how to remove it.
- **Open work in `impact` (RFC 0008, 2026-12-30):** Only `impact` reads this project's local beads, to list open work to reread when a decision changes (§11) so nobody has to remember to search. It runs `bd` once, only when there is a decision to list beads for and a beads database. When it can't read them, one line says why, the rest prints and the exit code stays 0, because the list never fails anything. `bd` is stopped after 10 seconds (approved with the build plan, because it can wait with no end in sight while another process holds the database). Costs: `impact` takes about half a second longer when a decision changed (longer when beads are busy); `bd` writes to its own files even when reading, so `impact` is no longer quite read-only; the list rests on where `bd` keeps its database and on a few output fields, so a `bd` update can stop it working; and (accepted by the user 2026-12-30) in a repo with more than one `precedent.toml` and one beads folder, a bead citing another folder's decision with the same number is listed too.

**Refused:** requiring beads; a flag that installs `bd`; one Enter that also downloads it, because people press Enter on a short screen without reading and expect files in the repo, not a program for the whole machine; asking about the download only when the person chooses, which would leave beads off by default for nearly every newcomer; checking bead ids when beads is present; reporting work that cites nothing; reading beads in `check` or the hook or warning about one; reading the file `bd` can export, because it is off by default and goes out of date; following a repo's settings to beads kept on a server.

## 15. GitHub remote: **private until the first release, then public**

Decided 2026-12-23. Reasoning: precedent-6vi.10.

- The repo stayed private until 0.1.0 because draft PRs and CI need a remote while nobody else needs to see an unfinished tool.
- It went public with 0.1.0 on 2026-12-26 as a new repo taking the original name, with every commit in a cleaned copy, while the first repo was renamed and kept private (settled 2026-12-26), because old commits held a personal email address and private project names.
- Commits here use a GitHub no-reply address, because a public repo shows the author's email in every commit.

**Refused:** public from the start; staying local; opening the first repo as it is; starting the public one from a single commit, which would lose the trail (§20).

## 16. Where it fits: **it checks a product constitution**

Decided 2026-12-23. Reasoning: precedent-6vi.11. A product constitution is the rules, decisions and RFCs a repo already keeps in markdown. statute does the same job for how agents behave, and LLP is a fuller way of writing linked docs. Neither reads the user's files as they are, shows what a changed decision touches, or lists decisions no test cites. The README says so plainly.
**Refused:** adding `impact` and `coverage` to LLP instead, and supporting LLP's format as well.

## 17. Sharing: **MIT or Apache-2.0, released with `dist`**

Decided 2026-12-23, and changed by the user 2026-12-27 (who wants only precedent's own name here). Reasoning: precedent-6vi.12, precedent-7xe.

- **Releases and installs:** `dist` covers easy installs with the least to maintain: it builds Mac and Linux binaries, the install script and the Homebrew formula (with the Homebrew tap created for the first public release), and mise installs from the same GitHub release. Each release also goes to crates.io for Rust users. The skill is called `precedent`, with no short aliases.
- **Naming exception:** The install address and links to precedent's own pages are the only places precedent names a user, because an install address must hold the GitHub owner's name and is hard to change once people install from it. An agent wrote down the install-address exception on 2026-12-26 after the user merged the addresses, and the user kept it the same day. On 2026-12-28 the user approved the plan for 0.1.5 where `init` prints full addresses of precedent's own pages; An agent added the detail: the exception was widened to cover those links to fit the plan. An agent added the reason: the links lead to the same repo as the install address, which already holds the name.

**Refused:** a release workflow written by hand; crates.io as the only way to install; short aliases for the skill. An agent added the detail: the agent also passed over moving the repo to an organisation to keep the name out.

## 18. Finding text: **says where it is and how to fix it**

Decided 2026-12-23. Reasoning: precedent-094. Whoever reads a finding, person or agent, can act on it without looking up the rule. It names a file, and a line where there is one.

## 19. Problem and product: **a framework for many agents building one product**

Decided 2026-12-23. Reasoning: precedent-mup. The problem is the one big organisations have: decisions and taste don't reach whoever is doing the work. The answer is a way of writing down the product constitution, a command-line tool that checks it, and a skill for the judgement calls. It doesn't promise alignment, because a pass can't prove it (§7).
**Refused:** describing it as only a command-line tool.

## 20. Goal: **easy to live with every day, and a trail of how we got here**

Decided 2026-12-23, and the current goal chosen by the user 2026-12-28. Reasoning: precedent-mup, precedent-atf.

- **Current goal:** precedent is easy to live with every day: agents record decisions as they work, and real use shows it. The `Done when:` line in `PRODUCT.md` says what shows the goal is reached. CI is in neither the goal nor `Done when:` (approved 2026-12-28), because it is optional and some projects run only locally. (The first goal was 0.1, a first public release a stranger can trust, shipped 2026-12-26.)
- **Decision trail and examples:** How we got here matters as much as getting here, so every decision records what was chosen, why and what was refused. The skill asks for the trail, and `check` stays quiet when it's missing (§6). Every rule `check` enforces has an example that fails without its check (agreed 2026-12-26: required only for rules `check` enforces, because human-process rules have no command to check them).

**Refused:** a `check` warning for a decision with no reason.

## 21. Developer experience: **plain, simple and human**

Decided 2026-12-23 by the user: "the devx needs to be plain, simple and human." It covers the commands, flags, output, errors, `precedent.toml`, the README and the skill. That means few flags, defaults that work, output a person understands on first read, and errors that say what to do next.

## 22. `status`, `impact`, `coverage` and `entries`: **they report, and `check` stays the only gate**

Decided 2026-12-23 by an agent the user asked to decide overnight, kept by the user 2026-12-26, and changed by the user 2026-12-30 (RFC 0007). Reasoning: RFC 0001, RFC 0007.

- **Reporting without gating:** Failing on `check`'s errors in another command would create a second gate, so `status`, `impact` and `coverage` only report how many errors exist and note that their list may be incomplete. They stop when the decisions file can't be read or has an unfinished merge, because an empty list would read as nothing to do.
- **`entries` (RFC 0007, 2026-12-30):** Lists the decisions by reading only `precedent.toml` and the decisions file, so it stays fast in big repos. It neither looks for nor counts `check`'s errors, and stops only when the decisions file can't be read or has an unfinished merge.
- **JSON output:** `status --json` serves the skill (§21). `entries --json` serves external tools so they don't have to parse markdown themselves. Fields are only added to `entries --json`. Its `date` field is the first date in the entry, as `check` reads it (approved with the plan 2026-12-30: many entries hold several dates, and tools wanting the last change have the text and git).
- **`check` path counts:** `check` counts citations under each path so an existing wrong folder doesn't pass with no sign that nothing was read.

**Refused:** failing on `check`'s errors, which would make a second gate; `--json` on `impact` and `coverage`; a version number in the JSON; the decisions inside `status --json`, because `status` reads every file and the skill would read every entry at each job; a warning for a folder with no citations, which would fail a new repo under `--strict`.

## 23. What `init` writes: **only what is missing, from a guess it prints**

Decided 2026-12-23 by an agent the user asked to decide overnight, kept by the user 2026-12-26, and changed by the user 2026-12-27, 2026-12-28 and 2026-12-30. Reasoning: RFC 0002, RFC 0009, precedent-z0u, precedent-7xe.

**What `init` writes**
- `init` asks no questions (§21). Its only flags are `--tracker` (§14) and `--ci` (settled 2026-12-28).
- It guesses the repo layout, writes `precedent.toml`, and prints what it wrote, what it left alone and what to do next. The file is meant to be read and corrected (§8).
- It never replaces or deletes a file.
- With no decisions file, it writes an empty one with no entry, which is not writing a decision (§7).
- It edits no agent file. Instead, it ends with the addresses of the two lines for the agent file and of how to write a decision. An agent added the reason: most sessions never load the skill.
- An agent added the detail: after the first run, those two addresses are printed only while the decisions file holds no entry.

**Test patterns beside code**
- When `init` finds test files beside code, it lists a pattern for their names using the usual names in Go, JavaScript, TypeScript and Python.
- Cost: a file such as `api.spec.yaml` can be taken for a test, which is why the guess is printed.

**Folders it leaves out**
- `init` leaves the skill's `precedent` folder out of `code`, because it holds notes.
- Settled 2026-12-27: it leaves out no other folder for being the skill's, because in someone else's repo that folder may be their code.

**A repo with no code folder**
- Settled 2026-12-27: when files sit at the top with no code folder, `init` says they aren't listed and that `code = ["."]` checks them and the README too. Otherwise a flat repo would pass `check` with its code unread. Cost: a file at the top beside a code folder still goes unsaid.
- Settled 2026-12-28: in that advice, `init` also suggests ignoring whichever of `docs`, `examples` and `precedent` are present. An agent added the reason: `init` already leaves them out when listing code folders, so the advice matches. Cost, shown to the user: real citations in those folders aren't checked.
- Settled 2026-12-28: it also suggests ignoring the skill's folder when present. An agent added the reason: with `code = ["."]`, `check` reads the skill's own examples and fails.
- An agent added the detail:
  - The skill folder is found by what it is rather than by one agent's path: `skills/precedent` holding a `SKILL.md` git doesn't ignore, not reached through a link. That changes only the suggested `ignore` list, not `code`.
  - When giving the `code = ["."]` advice, `init` doesn't offer to add any left-out folder. The advice either ignores that folder or `.` reads it, and the note on hidden folders already tells the reader `.` reads them.
  - Cost: a copy hidden only by `.git/info/exclude` or the user's global ignore file, or that is its own git repo, isn't named and `check` fails. Another skill named `precedent` looks the same, so it is named too and its citations aren't checked.

**The git hook**
- The only file precedent itself edits is an existing git hook, by adding a marked block. With no hook, it writes one. Outside a git repo, it writes none and says so.
- A hook it can't change safely is left alone with instructions, because a broken hook stops every commit.
- An agent added the detail: when `init` sets beads up, `bd` also adds lines to `.git/info/exclude` (keeping its files out of git) and to `.git/config`.
- Settled 2026-12-28 (reason approved with the plan): the hook lets a commit through when `precedent` isn't installed and says nothing was checked. A missing tool shouldn't stop every commit. Cost: with no CI, such a commit is never checked.
- Settled 2026-12-26: the hook checks files on disk and says when changes aren't staged, because local checks and CI catch what a commit leaves out. An agent added the detail: with no CI, only that note points at what a commit leaves out.

**Optional CI workflow (`--ci`)**
- Settled 2026-12-28: CI is optional because some projects are local only, and only `init --ci` writes `.github/workflows/precedent.yml`.
- Approved with the plan 2026-12-28:
  - `--ci` works on the first run or later, in any git repo with or without a remote, for GitHub Actions only.
  - It never writes over a file or through a link, and decides everything before its first write.
  - It writes nothing when a workflow already runs `precedent check` (in a folder inside or outside a repo), seen as a non-comment line holding `precedent check` as whole words. Cost: a check run through a script isn't seen, so a second workflow can be written.
  - The job is called `precedent`, not `check`. An agent added the reason: other workflows use `check` too, and branch rules will hold the name.
  - The workflow uses read-only access and full history, installs the version that wrote it, and runs `check` without `--strict`.
  - It targets the branch `origin/HEAD` names, else `main` or `master`, else the current branch.
- An agent added the detail:
  - `origin/HEAD` counts only when that branch exists, and `init` prints the chosen branch and how to change it.
  - With an unusable branch name, or no branch from git, it writes nothing. An agent added the reason: a guessed branch would leave pushes unchecked with nothing said.
  - A trailing `#` comment doesn't count, and a `#` inside quotes doesn't start a comment. Not every kind of quote is recognised, so a quoted `#` after a space can still hide a check later on the same line. Cost: a second workflow.
  - A line that only mentions `precedent check`, such as a step name, also counts.
  - An unreadable workflow stops `--ci` too, and each refusal says what to do.
  - `init` says CI is optional only where `--ci` would write a workflow.
  - A build made from source before its release writes a workflow for a version nobody can download yet, so the job fails until that release is out.

**Guided setup by plain `precedent`**
- Accepted in RFC 0009 (2026-12-30): plain `precedent` offers setup in a repo that has none. Otherwise a newcomer sees only a command list and has to discover `init`, `skill install` and beads.
- In a terminal, it shows `init`'s own plan so the screen can't promise what `init` won't do, and asks before writing anything (§27).
- It runs and names `init` and `skill install` (§24), so the person learns both commands.
- Approved 2026-12-30: its short ending keeps the commands run, what was written, left alone and noted (including when no code folder was found), whether commits are checked yet, and a link to `docs/setup.md`.
- Without a terminal, it prints the same rows without offering `c` and writes nothing. Every choice has a command, so an agent without a terminal is never asked.

**Refused**
- Questions in `init`, or in any command but plain `precedent`, because they stop agents and scripts.
- Printing the plan and asking nothing, which leaves a newcomer two commands to copy.
- A new line on what is set up each time plain `precedent` runs, which `status` already says and which would nag those who chose not to have beads.
- Stopping when there is no decisions file.
- Replacing a hook.
- Editing an existing workflow file.
- Writing a workflow without `--ci`.
- Reading the end of a folder's name, which takes `latest` for tests.
- Writing `code = ["."]` for the user.
- A list of file endings to find code at the top, which needs one for every language.
- Checking a copy of what is staged. It was built and dropped because it was slow and could stop good commits, such as with Git LFS or mise.
- An agent also refused holding 0.1 back until the CI job is built, because a job that installs precedent can't be tried until there is a release to install.

## 24. The skill: **nine jobs, with one place for `skill install` and `npx skills add` for every other agent**

Decided 2026-12-24 by an agent the user asked to decide overnight, kept by the user 2026-12-26, widened 2026-12-25 by the user (who accepted RFC 0005, §26, and left version control to each project), and changed by the user 2026-12-27, 2026-12-28 and 2026-12-30. Reasoning: RFC 0003, RFC 0006, RFC 0008, RFC 0009, precedent-7xe.

**Installing the skill**
- `skill install` takes no flags and writes to one place (§21), where Claude Code looks.
- Settled 2026-12-26: precedent isn't for one agent: "we support all agents including Claude Code". `npx skills add dariye/precedent` is the way for every other agent, and for anyone who prefers it. An agent added the reason: it is one skill in one format, and that installer already knows where each agent looks.
- `skill install` never overwrites a file someone edited, because that can't be undone. It stops at an edited file, a user file where a new one belongs, or a link where a skill file or folder goes, because writing there could change something outside the skill. An unrelated link is left alone.
- Approved with the plan 2026-12-27: `skill install` names files in the skill's folder that aren't part of the skill and leaves them alone. Otherwise a file added beside the skill goes unseen.
- `skill install` exits with 0 or 2 only, since it either installed the skill or it didn't.

**Skill versioning**
- The skill's version is written in its own files, and the binary bundles the files as they are in the repo.
- `npx skills add` takes them from main, so the version rises only in the change that is released next. Otherwise the skill would ask for a command nobody can install yet.
- Between that change and the release, a newer skill says no newer precedent is out yet and goes on, because there is nothing to update to.

**Guided setup and `init` (2026-12-30, RFC 0009)**
- Plain `precedent` in a terminal runs `skill install` too when the person accepts (§23), so they don't have to find out the skill is a second command. It offers it only where Claude Code's folder exists with no precedent skill in it, and never touches an existing one.
- For other agents, setup links to `docs/setup.md`, which gives `npx skills add dariye/precedent`, instead of printing it as a next step, to keep the ending short. precedent never runs it.
- The skill tells agents to run `precedent init`, never plain `precedent`. An agent with a terminal counts as a person and would wait at the question.
- Its text on `init` names beads and `--tracker none`, because it tells the person what `init` writes before asking.

**Structure and the nine jobs**
- Settled 2026-12-28: the skill's main file holds the routing and the rules that always apply, and the jobs live in its references. An agent added the reason: an agent misses more the more it is told at once.
- Settled 2026-12-27: this entry names the jobs itself. An agent added the reason: a reader can't follow a comparison with something they can't look up.
- The nine jobs are: interviewing for a new product, settling one decision (`decide`), writing an RFC and classifying it, accepting one, a fresh reader's review of the rules against each other, comparing code with the rules, handing over to a builder (`handoff`), the loop that repeats until the product is ready to build, and `adopt`.
- Routing puts `adopt`, `decide` and answering whether something is allowed first. A choice nothing covers goes to `decide`. One that contradicts a decision goes to `decide`, or to an RFC when it changes more than one decision or the user wants it written up first.
- The skill leaves out what a decision refused or the CLI now does: the second format (§6), superseded marks and amendment notes (§1), the Withdrawn status (§13), short forms such as `/decide` (§17), the scripts, and the one-time shortening command.
- An agent added the detail: every job that creates a rules file or an RFC folder adds it to `precedent.toml`.

**`adopt` (RFC 0006)**
- Accepted 2026-12-26 for existing projects. The user's reason: "greenfield is easy but existing projects could use precedent especially for larger migrations that need decisions visible".
- It finds likely decisions and writes only the ones the user keeps. It shows ten at most at a time, because a long list gets a yes without being read.
- It doesn't write rules from the code, because that records what the code does and not what anyone decided (§25). No CLI command searches for decisions, because that needs a model (§7).
- Settled 2026-12-26: dropped items go into `precedent/dropped.md` so later rounds leave them out and the user doesn't have to remember them. An item is raised again only if its source changed or a new goal touches it. The list holds no decisions, and a drop doesn't mean the thing may be removed.
- Approved 2026-12-28: `adopt` creates a rules file once it has something to put in it.
- An agent added the detail: `adopt` adds no marked reason either. An agent added the reason: old reasons are history an agent can't know.

**Writing decisions and proposing citations**
- A decision is written only on the user's yes, or when they asked someone to decide in their place, once or as a guide (§26). The entry says who decided so the user can find and overturn it.
- Settled 2026-12-28: a decision the user states and asks to have written down counts as a yes, except in `adopt`, where each entry still gets its own yes to a restated line. The skill writes it in their words, asks only for what is missing, and never fills in a reason as theirs or adds to one they gave.
- It still restates the decision in one line and waits when the choice was its own and nobody asked it to decide, when it had to guess what the user meant, or when it changes or contradicts an earlier decision. An agent added the reason: the old rule asked for a yes the user had just given.
- Approved with the plan 2026-12-28: a choice doesn't wait only because it was the agent's own when the agent was asked to make it. An agent added the reason: an agent asked to decide always makes its own choice, so it would always wait.
- Settled 2026-12-27: after writing an entry, `decide` proposes where to cite it and an existing test that would fail if undone, and adds only what the user accepts. Otherwise a new decision is linked to no code.

**Reasons, marks and refused options (2026-12-28)**
- Settled by the user: a reason the agent suggested goes in the user's entry when they saw it and said yes to it. One they haven't seen never goes in as theirs. An agent added the reason: they read it and agreed.
- Settled by the user: an agent's own reason may stand in an entry the user decided when marked `An agent added the reason:` and covered by the user's look (§26). Approved with the plan: it is never in place of asking, the user's own reason stays missing until they give one, and details an agent adds are marked the same way. An agent added the detail: a detail uses `An agent added the detail:`.
- Settled by the user: a user entry with no reason comes up when no job is named, asked once in a session, with no file remembering a no. One saying the reason wasn't recorded counts as answered, and the skill writes that line when the user says nobody remembers why. An agent added the reason: that is how an entry comes to count as answered.
- An agent added the detail:
  - No answer adds nothing as theirs.
  - Missing reasons come after a draft RFC, the review and the hand-over page, so they never hold them up.
  - With no guide line and a goal reached or near, the look at an asked agent's entries and at every marked reason or detail is named there too.
- Settled by the user: an option is recorded as refused only when the user said so, or when it was in the line they said yes to, as with an RFC. An agent asked to decide in their place, and the guide, may record what they refused themselves; otherwise it is left out. An agent added the reason: a later agent takes a refused option as closed.

**Bug fixes, agent file rule and `ignore` (2026-12-28)**
- Settled by the user: the skill covers bug fixes too, with no ceremony. An agent added the reason: a fix is when someone corrects an odd limit that was deliberate.
- Settled by the user: the tests it reads are those that cover the file, run or not. An agent added the reason: in trials a small model ran none of them.
- `adopt` and `handoff` offer the same rule for the project's own agent file. An agent added the reason: some agents never load a skill.
- Settled by the user: that offer is made once in a session, with no file remembering a no. An agent added the reason: it needs no new file, and the question comes last. Cost, shown to the user: the offer can come back each time `adopt` or `handoff` runs.
- An agent added the detail: the skill is often installed after `init`, which then can't name it (§23). When `check` finds errors in the skill's own folder, the skill suggests adding that folder to `ignore`, and adds it only on a yes.
- Approved with the plan: when a job creates the `precedent` folder and `code` lists `"."`, the skill suggests adding `precedent` to `ignore`, and adds it only on a yes. An agent added the reason: otherwise the review log and the hand-over page count as code from then on.

**RFCs, reviews and version control**
- An RFC is never accepted in the session that drafted it.
- A review counts only while the text it read is unchanged, because a fresh reader's word is about that text. The number of reviews is agreed first so the loop always ends, and reaching it is never called ready.
- A job that changes files commits only those, and never skips a git hook. An agent added the reason: a hook may run `precedent check`.
- precedent doesn't say how a project uses version control or releases; the project's own docs (`AGENTS.md`, `CLAUDE.md`, etc.) do. The user's words: "we let the project's agents.md or claude.md or other docs steer things like working with version control, releases, etc". Projects differ: some have no remote, and some let agents push and merge without asking.

**Beads in the skill (2026-12-30, RFC 0008)**
- Approved with the plan: where a repo uses beads, a bead for work that rests on a decision cites it. When a decision changes, the skill has the agent read the open beads `impact` lists (§11), say which open beads no longer hold, and ask before changing or closing one.
- Reason: in a trial with a big backlog, agents missed an out-of-date bead in 4 of 8 sessions without a line in the skill to search for them, and in 0 of 12 with it. Whoever runs `impact` sees them without having to remember, and only those that cite what changed.
- Cost, shown to the user: nothing checks that it was done, and a bead that cites nothing isn't found.
- When `impact` says open work wasn't read:
  - Approved with the build plan: if `bd` was busy, failed or printed something else, the agent searches for them itself, ranges included.
  - Settled by the user: if beads are kept somewhere else, there is a link in the beads folder, or the folder can't be read safely, the agent tells the user why and asks first. An agent added the reason: plain `bd list` follows the repo's settings and links, which `impact` just refused.
  - Settled by the user: if `bd` isn't installed or can't be run, the agent tells the user that open work wasn't read, and offers the install command only when `bd` is missing.

**Refused**
- A second yes to a decision the user has just stated.
- Staying out of bug fixes.
- Offering an RFC for every feature.
- Keeping no list of what `adopt` was told to drop.
- `--project`, `--dir` and `--force` flags.
- Writing over edited files.
- A rule of precedent's own on asking first on main or never pushing.
- Letting only the user's own confirmation count, which would forbid a decision the user handed over.
- The agent also refused teaching `skill install` each agent's folder.

## 25. Code and decisions: **the code says how things work now, a decision says what was chosen and why**

Decided 2026-12-25 by the user: "it is important that we let the code carry current implementation. and code doesn't document every decision with the annotations and neither should the decisions". A decision doesn't say how something is built. Code cites a decision only where someone might otherwise undo it by mistake, and code that cites nothing is normal. An agent added the reason: a description of the code goes out of date when the code changes. An agent added the detail: the cost is that `impact` can't list code that relies on a changed decision without citing it.
**Refused:** citing a decision everywhere it shaped the code, and describing in a decision how the code works.
**No test:** it is about what people write, and the CLI never judges that.

## 26. Guide and goal: **the user may name a guide for one goal, and four things always go to the user**

Decided 2026-12-25 by the user (RFC 0005, leaving releases to each project's own docs, §24), and changed by the user 2026-12-28.

- **Guide and goal:** The rules file names the goal and the guide, so agents can build a system towards a goal (such as v0) without waiting for the user at every question or losing what was decided. A guide's entry says `by the guide`, written only for a choice someone could reasonably have made the other way. A guide may hand over to a builder while the only open questions wait for the user, provided the hand-over page lists them and says the product isn't fully ready (agreed 2026-12-26, because otherwise work stops whenever the user is away).
- **Four things always for the user:** Changing the goal, reversing a decision the user made, changing who may decide, and anything public, costly or hard to undo. Exception: something public, such as a release, that the project's own docs let agents do (§24). A builder stops for these four things and asks the user (approved with the plan 2026-12-28; An agent added the reason: they always go to the user, whoever finds them). A builder also stops for an uncovered choice the user would want a say in, asking the guide or the user when there is none.
- **Agents asked to decide (settled 2026-12-28):** Being asked to decide isn't being the guide: the agent settles open questions and marks each entry `by an agent the user asked to decide`. When the user's words cover a whole goal, it offers the guide line once and writes it only on a yes (An agent added the reason: the old wording, never name yourself, forbade what the user may ask for, since they may name the agent). An asked agent may also accept an RFC it didn't draft, unless it touches one of the four things that always go to the user, recording who accepted it in the RFC's Status (An agent added the reason: these agents already settle single decisions on the same terms, and such an RFC wasn't shown to the user).
- **User look before the goal counts as reached:** A guide's or asked agent's decision holds as soon as it is written (cost: work may be built on a decision the user then changes), and the user looks through all of them before the goal counts as reached. That look covers (settled and approved with the plan 2026-12-28): every unkept entry saying `by the guide` or `by an agent the user asked to decide` (An agent added the reason: otherwise decisions made in the user's place go unseen when they pass on the guide line); every unkept RFC accepted by the guide or an asked agent (An agent added the reason: the look needs to know what was kept); and every unkept `An agent added the reason:` (§24) or `An agent added the detail:` (An agent added the detail). Once kept, an entry or RFC says `kept by the user` and the date and counts as the user's; a kept reason reads `An agent added the reason, kept by the user <date>:` and a kept detail reads `An agent added the detail, kept by the user <date>:` (An agent added the detail).

**Refused:** an agent recording itself as guide without a yes; a guide with no limits or no end; holding work until the user confirms each decision; a roadmap file; a check in the CLI for who decided.
**No test:** it is about who may decide, and the CLI can't tell. `tests/skill_files.rs` keeps the skill's sentences on it.

## 27. How the CLI looks: **one layout, colour only in a terminal, and questions only in plain `precedent`**

Decided 2026-12-26 by the user, who asked for "a nice dx like homebrew or claude or antigravity" and chose this from three options, and changed by the user 2026-12-30. Reasoning: RFC 0007, RFC 0008, RFC 0009.

- **Layout and colour:** Sits under §21 and adds no flags. Output has short headings, one thing per line, and what to do next at the end. Words and layout are the same in a terminal, a pipe and CI (except where plain `precedent` offers setup), so a person and an agent read the same thing. Colour is used only in a terminal and never carries meaning on its own, because it is gone in a pipe and some people can't tell colours apart. `status --json` and `entries --json` (RFC 0007, 2026-12-30) are never coloured.
- **Safe text display:** Text from the repo (approved with the plan 2026-12-27) and from beads and `bd` (RFC 0008, 2026-12-30) is shown as text, with control characters escaped and no CI workflow commands, while JSON stays unchanged, because a name or title could otherwise drive a terminal or a build log.
- **Terminal questions (RFC 0009, 2026-12-30):** Plain `precedent` asks questions, and only in a terminal (§23). There, the question replaces the command list, and output and exit code follow the answer; the rest is the same everywhere. Cost: an agent with a terminal counts as a person and waits at the question until its own time limit.

**Refused:** colour on the old text, which stays dense; a separate layout for terminals, which is two versions to keep right; questions in any other command; an arrow-key menu, which needs a library and a special terminal mode for three questions.

## 28. Examples: **the skill asks for them and points builders at them, and a person compares**

Decided 2026-12-26 by the user. A decision says what was chosen and why, but not how the product looks, sounds or feels, so a builder needs to see examples too. The skill asks once what a builder should look at, such as screens, copy, a design file or another product. The page a builder starts from lists them. When the work is done, the skill asks the user to compare the result with them, because no command can judge that.
**Refused:** storing or judging examples in precedent, which would make it a design tool.
**No test:** it is about what people look at. `tests/skill_files.rs` keeps the skill's sentences on it.
