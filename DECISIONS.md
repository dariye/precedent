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

Decided 2026-12-23. Reasoning: precedent-996. The whole first plan gets built. An agent removed the plan from the repo on 2026-12-26, from an outline the user had been shown, and git keeps it as `docs/build-plan.md`. The user kept that the same day. What comes next follows the goal in `PRODUCT.md` (§20). The user settles each open decision in order, and the work runs through Paseo.

## 5. Name: **precedent**

Decided 2026-12-23 as a working name, and made final by the user on 2026-12-26, because publishing to crates.io can't be taken back. Reasoning: precedent-wlf. A precedent is a past decision that binds later ones until it is overruled.

## 6. File format: **numbered entries, cited as §N**

Decided 2026-12-23. Reasoning: precedent-6vi.1, precedent-8a1, precedent-wkm. It suits rewriting in place (§1), and the user's repos already cite decisions this way. An entry needs a number, a title, a choice and a date. The choice is the bold text in the heading after the colon or em dash. The date is any `YYYY-MM-DD` in the entry, because one of the user's repos never writes "Decided". The reason, refused options and bead link are optional. An RFC is a file named `NNNN-title.md` directly in the `rfcs` folder, and it starts with a bullet-list header. The RFC index is the table in `README.md` there, and the number in a row's first cell may be a link.
**Refused:** `D-007` entries with status fields, supporting two formats, requiring the word "Decided", counting any bold text in the heading as the choice, and treating every file that starts with four digits as an RFC, because one repo keeps demo files that share RFC numbers.

## 7. CLI and skill: **facts in the CLI, judgement in the skill**

Decided 2026-12-23, and changed by the user 2026-12-26. Reasoning: precedent-6vi.2, precedent-p8c. The same files always give the same result, so CI can block a merge on it. A pass means the links and records hold up, not that the code follows the decision.

From 0.2, the CLI may add a new decision, but never changes or removes one, and never edits a rule. Agents building a product need one reliable way to record a decision as they go. It can't tell who was allowed to decide, so that stays with the skill and the people using it.
**Refused:** model calls, network access, telemetry, editing or removing entries or rules from the CLI, and leaving all writing to the skill.

## 8. Repo layout: **declared in `precedent.toml`, written by `init`**

Decided 2026-12-23. Reasoning: precedent-6vi.3, precedent-l94, precedent-le8, precedent-lph, precedent-xrz, precedent-tke. Nothing is guessed at check time, so a wrong guess can't skip a folder and still pass. The keys are `rules`, `decisions`, `rfcs`, `code`, `tests` and `ignore`, with paths relative to the repo root: one path for `rules`, `decisions` and `rfcs`, and a list for `code`, `tests` and `ignore`, where an item in `tests` may be a file name pattern (§12). The rules file is scanned for citations too, because a rule can cite a decision that's gone, just as code can. A listed path that doesn't exist is an error, `ignore` paths included, and `check` prints what it scanned and what it left out.
In the listed folders, files named by the repo's own `.gitignore` files aren't read, because a build folder that exists on a laptop and not in CI would otherwise need an `ignore` entry, and a missing `ignore` path is an error. The cost: a file in git that matches a `.gitignore` pattern isn't read, which is why `check` counts those. Each file is read once, and a record file never counts as code or tests. The cost: a script kept in the `rfcs` folder isn't checked, so `check` counts those files in its summary. A file that isn't valid UTF-8 is skipped and counted with the other files that aren't text. The user settled that on 2026-12-25, because a PDF or a key in a test folder isn't a mistake. In the rules file, the decisions file, RFCs and the RFC index it stays an error, because those are always meant to be read. The cost: citations in a source file saved in an old encoding aren't read, so a wrong one isn't reported. [Reading files](docs/reading-files.md) has the rest.
With no `precedent.toml`, broken TOML, an unknown key, no `decisions` key, or a listed path that is absolute or has a `..` part, `check` stops with exit code 2 and says why. Paths are relative to the repo root, so a path that leaves it would be read by nothing and still pass. The other keys may be left out, and the summary says which.
**Refused:** detection on every run, unwritten defaults, leaving the rules file out, listing only `ignore` paths in `precedent.toml`, reading files loosely, carrying on after a bad config, because a typo would quietly skip a folder, stopping when a listed folder holds a record file, leaving that overlap as a known limit, an error for every file that isn't UTF-8, and patterns in the other keys, because listing a folder covers them.

## 9. Citations: **any `§N` or list of them in code, tests, the rules file, decisions or accepted RFCs counts, no reason required**

Decided 2026-12-24. Reasoning: precedent-6vi.4, precedent-l94, precedent-50f, precedent-3en, precedent-b73, precedent-5zs. Existing code already cites this way, nearly always with a reason beside it. In code and tests a `§N` in backticks is a citation, because scripts hold real ones in template strings. In the rules file, the decisions file and RFCs, code spans and code blocks are examples and never count. Of the records, the decisions file and accepted RFCs with their index rows are checked, because a draft or refused RFC may name decisions never written. The cost: removing a decision means fixing every accepted RFC that cites it.

The user settled that every number in a list counts, ranges included, and that a list right after an RFC number belongs to that RFC. On 2026-12-25 the user also confirmed the exception for a single `§`: `§1, 2 and 9 say` cites only decision 1, because reading every number there would make `§3, 5 minutes` cite decision 5. The agents who planned the work chose the rest of how to tell a list from a count or a date, kept by the user 2026-12-26.

Reading only a number with `§` right before it let a citation of a missing decision pass, so `§§1, 2 and 9` and `§4-6` are read whole. After a single `§` a bare number can just as well be a count or a date, so there it counts only in a tight range, or in a list that ends the line or is closed by punctuation. [Reading files](docs/reading-files.md) has the detail.

The user settled on 2026-12-25 that a number followed by a dot and a digit, as in `§3.5`, cites that decision when it exists and is ignored when it doesn't. Standards number their sections that way, and some repos cite parts of their own decisions so. A plain `§36` with no decision 36 stays an error. The costs: a mistyped `§36.2` isn't reported, and a standard's `§3.5` counts as decision 3 where there is one. When a branch removes a decision, `impact` still lists the places that cite it with a dot, because `check` doesn't. An accepted RFC that names only such a missing decision counts as naming none.

An RFC number with a leading zero, like `RFC 0012`, is the repo's own, and any other RFC number is ignored. A list right after any RFC number belongs to that RFC, so its later sections aren't read as this repo's decisions.
**Refused:** a strict marker such as `@ref`, reporting a citation that has no reason, counting backticks everywhere or nowhere, checking draft and refused RFCs, checking no records, reading only the number right after `§`, warning that only the first number was read, reading every bare number after a single `§`, ignoring every number with a dot, and reporting every one. The agents who planned the work also refused reading a spaced dash or an em dash as a range.

## 10. Findings: **errors block, warnings don't**

Decided 2026-12-23. Reasoning: precedent-6vi.5, precedent-can, precedent-qes, precedent-3en, precedent-m1c, precedent-le8, precedent-lph, precedent-1wc. Errors are broken references, duplicate numbers for decisions and for RFCs, a listed path that doesn't exist, and files that can't be read. A decisions file with no entry precedent can read is one error when something cites a decision, and says how to write an entry. The user settled this on 2026-12-26, because one error for each citation hides the one cause. With nothing cited it passes, so a new project passes after `init`. An unfinished merge in the rules file, the decisions file, an RFC or the RFC index is one error too, because half of what the file says would be wrong. A pattern in `tests` that matches no file is an error like a missing path, because its tests would count as code. Warnings are missing details: a choice, a date, an RFC index row, a status that is none of Draft, Accepted or Refused, or the decision an accepted RFC became. `check --strict` makes warnings block too, and this repo runs it from the start.
Citations in an RFC with an unknown status aren't checked, because its warning comes first.
**Refused:** a baseline file of old findings, a full clean-up before a repo can start, letting two RFCs share a number, and skipping a broken link without a finding.

## 11. What to reread: **what cites a changed decision, and what changed code cites, never blocking**

Decided 2026-12-23, and 2026-12-25 for what changed code cites. Reasoning: precedent-6vi.6, RFC 0001, which an agent accepted for the user overnight, kept by the user 2026-12-26, and RFC 0004, which the user accepted. The CLI can't tell a wording fix from a real change, and one decision can be cited in 50 places. `impact` compares the working tree with the commit where the branch left main, so work not committed yet counts. It lists every place citing a decision that changed: code, tests and the records §9 checks. Then it lists the decisions that changed code, tests and record lines cite, because most drift leaves the decision as it was: of 28 mistakes planted in two projects, the first list points at 4 and the second at 16 more. A code or test file counts whole, and a record by its changed lines. A changed file that cites nothing is normal, so it is never named. It takes no flag for the base (§21), so when main can't be found the error says what to fetch. CI prints the list in the job's log and on its summary page, which the PR links to, and that step never fails the job. The skill has the builder and reviewer go through it.
**Refused:** warning until each place is edited or acknowledged, blocking until every citing file is edited, comparing only commits, a `--base` flag, a comment on the PR, which needs a token that can write to it, counting only citations near the changed lines, which misses 5 of those 16, and a separate command, which people forget.

## 12. Decisions with no test: **a `**No test:**` line, shown only by `coverage`**

Decided 2026-12-23. Reasoning: precedent-6vi.7, precedent-z0u, and RFC 0001, which an agent accepted for the user overnight, kept by the user 2026-12-26. A missing test is normal between deciding and building, and a warning there would push people to write a throwaway reason. `coverage` lists a decision with the line as deliberate, with its reason, and any other decision no test cites as a gap. A test is a file under a `tests` path, or a file in a code folder whose name matches a pattern in `tests`, such as `*_test.go`. The user settled patterns on 2026-12-26, because Go and JavaScript projects keep tests beside the code, and a list of files written by hand misses the next one. A pattern is a file name with no folder, and only `*` is special, so there is little to learn (§21). The cost: a test written inside a code file doesn't count, so its decision shows as a gap. A line with no reason is still a gap, and a line on a decision that a test cites is listed as out of date. The skill runs it during review.
**Refused:** a `check` warning when both the line and a test are missing, a list of exceptions in `precedent.toml`, finding test code inside source files, which differs for each language, and patterns with folders in them.

## 13. RFC states: **Draft, Accepted or Refused, with an optional `Built:` line**

Decided 2026-12-23. Reasoning: precedent-6vi.8, precedent-m1c. Approval and progress are separate facts, and RFCs are often built in parts. The line says what shipped and when, such as `Built: 2026-12-03, slices 1-4`. The builder adds or updates it in the change that finishes the work or a part of it, and the review of that change confirms it, which the user agreed to on 2026-12-26, because agents may merge without them. Below its header, an accepted RFC keeps its text, because it is the record of what was proposed. The one edit is to fix a citation of a decision that is gone (§9). The rules and decisions say what is true now, and they win where the two disagree. `status` lists accepted RFCs without a `Built:` line as not marked built, and `check` says nothing.
The status is the Status item in the RFC's first list, and the first of the words draft, accepted or refused in it, in any case, wins. So "Part A accepted 2025-05-01" is Accepted, and a status holding both draft and accepted counts as Draft when that comes first. A status with none of the three is a warning (§10). The decision an RFC became is any `§N` in its header or in the index's Decision column.
**Refused:** Built as a third status, leaving progress to beads, exact words only, which would turn "Part A accepted" into an unknown status, and silence on a status it doesn't know, which would hide an accepted RFC.

## 14. Beads: **optional, and `init` offers to set it up**

Decided 2026-12-23. Reasoning: precedent-6vi.9, and RFC 0002, which an agent accepted for the user overnight, kept by the user 2026-12-26. Beads holds the working record behind an RFC: its tasks, design notes, evidence and reasoning. The repo holds what a reader needs, because beads may not be in git. The CLI reads a bead id as plain text and never looks it up, so a clone and CI get the same result. `init --beads` sets beads up in the repo, with its files kept out of git and no agent files written. A repo that wants beads in git sets it up itself. If `bd` isn't installed, it prints the install command, and the skill offers to run it, because the CLI doesn't use the network (§7).
**Refused:** requiring beads, and checking bead ids when beads is present.

## 15. GitHub remote: **private until the first release, then public**

Decided 2026-12-23. Reasoning: precedent-6vi.10. Draft PRs and CI both need a remote, and nobody else needs to see an unfinished tool. precedent goes public once it passes on the user's own repos, and the user does that. On 2026-12-26 the user settled that the public repo is a new one that takes this one's name, with every commit in a cleaned copy, and that the first repo is renamed and kept private. Old commits held a personal email address and the names of private projects. Commits here use a GitHub no-reply address, because a public repo shows the author's email in every commit.
**Refused:** public from the start, staying local, opening the first repo as it is, and starting the public one from a single commit, which would lose the trail (§20).

## 16. Where it fits: **it checks a product constitution**

Decided 2026-12-23. Reasoning: precedent-6vi.11. A product constitution is the rules, decisions and RFCs a repo already keeps in markdown. statute does the same job for how agents behave, and LLP is a fuller way of writing linked docs. Neither reads the user's files as they are, shows what a changed decision touches, or lists decisions no test cites. The README says so plainly.
**Refused:** adding `impact` and `coverage` to LLP instead, and supporting LLP's format as well.

## 17. Sharing: **MIT or Apache-2.0, released with `dist`**

Decided 2026-12-23. Reasoning: precedent-6vi.12. It covers easy installs with the least to maintain. `dist` builds the Mac and Linux binaries, the install script and the Homebrew formula, and mise installs from the same GitHub release. Each release also goes to crates.io, for people who already use Rust. The install address holds the GitHub owner's name, because an address has to, and it is the one place precedent names a user. An agent wrote that exception down on 2026-12-26, after the user had merged the addresses, and the user kept it the same day. The address is hard to change once people have installed from it. The Homebrew tap is created when the first public release is ready. The skill is called `precedent` and replaces `storyboard`, with no alias.
**Refused:** a release workflow written by hand, crates.io as the only way to install, and keeping `/storyboard` as an alias. The agent also passed over moving the repo to an organisation to keep the name out.

## 18. Finding text: **says where it is and how to fix it**

Decided 2026-12-23. Reasoning: precedent-094. Whoever reads a finding, person or agent, can act on it without looking up the rule. It names a file, and a line where there is one.

## 19. Problem and product: **a framework for many agents building one product**

Decided 2026-12-23. Reasoning: precedent-mup. The problem is the one big organisations have: decisions and taste don't reach whoever is doing the work. The answer is a way of writing down the product constitution, a command-line tool that checks it, and a skill for the judgement calls. It doesn't promise alignment, because a pass can't prove it (§7).
**Refused:** describing it as only a command-line tool.

## 20. Goal: **0.1, a first public release a stranger can trust, and a trail of how we got here**

Decided 2026-12-23, and the goal 2026-12-25, when the user said yes to it. Reasoning: precedent-mup. A stranger can install it, run it on a normal repo without false alarms, and trust what it reports. How we got here matters as much as getting here, so every decision leaves a trail: what was chosen, why, and what was refused. The `Done when:` line in `PRODUCT.md` says what shows the goal is reached. On 2026-12-26 the user agreed that it asks for a failing example only for the rules `check` enforces, because some rules are about what people do and no command can check those. The skill asks for the trail, and `check` stays quiet when it's missing (§6).
**Refused:** a `check` warning for a decision with no reason.

## 21. Developer experience: **plain, simple and human**

Decided 2026-12-23 by the user: "the devx needs to be plain, simple and human." It covers the commands, flags, output, errors, `precedent.toml`, the README and the skill. That means few flags, defaults that work, output a person understands on first read, and errors that say what to do next.

## 22. `status`, `impact` and `coverage`: **they report, and `check` stays the only gate**

Decided 2026-12-23 by an agent the user asked to decide overnight, kept by the user 2026-12-26. Reasoning: RFC 0001. A second command that fails on `check`'s errors would be a second gate, so the three only say how many there are and that their list may be incomplete. They do stop when the decisions file can't be read or has an unfinished merge, because an empty list would read as nothing to do. Only `status` takes `--json`, because the skill is its one reader (§21). `check` counts the citations under each path, because a wrong folder that exists would otherwise pass with no sign that nothing was read.
**Refused:** failing on `check`'s errors, which would make a second gate, `--json` on `impact` and `coverage`, a version number in the JSON, and a warning for a folder with no citations, which would fail a new repo under `--strict`.

## 23. What `init` writes: **only what is missing, from a guess it prints**

Decided 2026-12-23 by an agent the user asked to decide overnight, kept by the user 2026-12-26. Reasoning: RFC 0002, precedent-z0u. `init` asks no questions and takes no flag but `--beads` (§14, §21). It guesses the layout, writes `precedent.toml`, and prints what it wrote, what it left alone and what to do next, because the file is meant to be read and corrected (§8). When it finds test files beside the code, it lists a pattern for their names. It knows the usual names in Go, JavaScript, TypeScript and Python. The cost: a file such as `api.spec.yaml` can be taken for a test, which is why the guess is printed. It never replaces or deletes a file. The one file it adds to is a git hook that is already there, as a marked block. With no hook there it writes one, and outside a git repo it adds none and says so. A hook it can't change safely is left alone and `init` says what to do, because a broken hook stops every commit. The skill's `precedent` and `storyboard` folders aren't listed as code, because they hold notes. With no decisions file it writes one with no entry, which is not writing a decision (§7). The hook lets a commit through when `precedent` isn't installed and says so, because CI still checks. It checks the files on disk, and says when some changes aren't staged. The user settled this on 2026-12-26: local checks and CI catch what a commit leaves out. The CI job is its own file and waits for a release after 0.1, because a job that installs precedent can't be tried until there is a release to install. An agent moved it there on 2026-12-26, when the user asked for 0.1 to be made ready overnight, and the user kept that the same day. Until then `init` prints the commands.
**Refused:** asking questions, which stops agents and scripts, stopping when there is no decisions file, replacing a hook, editing an existing workflow file, reading the end of a folder's name, which takes `latest` for tests, and checking a copy of what is staged. That was built and dropped, because it was slow and could stop good commits, such as with Git LFS or mise. The agent also refused holding 0.1 back until the CI job is built.

## 24. The skill: **the old skill's jobs and one for existing projects, with one place for `skill install` and `npx skills add` for every other agent**

Decided 2026-12-24 by an agent the user asked to decide overnight, kept by the user 2026-12-26, and widened 2026-12-25 by the user, who accepted RFC 0005 (§26) and left version control to each project. Reasoning: RFC 0003. `skill install` takes no flags and has one place to write (§21), where Claude Code looks. On 2026-12-26 the user settled that precedent isn't for one agent: "we support all agents including Claude Code". So `npx skills add dariye/precedent` is the way for every other agent, and for anyone who prefers it. An agent added the reason: it is one skill in one format, and that installer already knows where each agent looks. The skill's version is written in its own files. The binary bundles the files as they are in the repo. `npx skills add` takes them from main, so the version there goes up only in the change that is released next. Otherwise the skill would ask for a command nobody can install yet. Between that change and the release, a newer skill says that no newer precedent is out yet and goes on, because there is nothing to update to. `skill install` never removes `storyboard` and never writes over a file someone edited, because neither can be undone. The skill does the eight jobs `storyboard` did. On 2026-12-26 the user accepted RFC 0006, for 0.1, which adds a ninth, `adopt`, for a project that already exists. It finds likely decisions and writes only the ones the user keeps. The user's reason: "greenfield is easy but existing projects could use precedent especially for larger migrations that need decisions visible". It shows ten at most at a time, because a long list gets a yes without being read. It doesn't write rules from the code, because that records what the code does and not what anyone decided (§25), and no command searches for decisions, because that needs a model (§7). On 2026-12-26 the user also settled that what they drop goes on a short list in `precedent/dropped.md`, which later rounds leave out, because otherwise the user would have to remember it. One is raised again only if its source changed or a new goal touches it. The list holds no decisions, and a drop doesn't mean the thing may be removed. The skill drops what a decision refused or the CLI now does: the second format (§6), superseded marks and amendment notes (§1), the Withdrawn status (§13), the short forms such as `/decide` (§17), the scripts and the one-time shortening command. A decision is written only when the user confirmed it in one restated line, or asked someone to decide in their place, once or as a guide (§26). Then the entry says who decided, so the user can find it and overturn it. An RFC is never accepted in the session that drafted it. `skill install` stops at an edited file, at a file of the user's own where a new one belongs, and at a link where one of the skill's files or folders goes, because writing there could change something that isn't the skill's. An unrelated link is left alone. It exits with 0 or 2 only, since it either installed the skill or it didn't. A review counts only while the text it read is unchanged, because a fresh reader's word is about that text. The number of reviews is agreed first, so the loop always ends, and reaching it is never called ready. A job that changes files commits only those, and never skips a git hook, because a hook may run `precedent check` (an agent added that reason). precedent doesn't say how a project uses version control or releases. The project's own docs do, such as `AGENTS.md` or `CLAUDE.md`. The user's words: "we let the project's agents.md or claude.md or other docs steer things like working with version control, releases, etc". Projects differ: some have no remote, and some let agents push and merge without asking.
**Refused:** keeping no list of what `adopt` was told to drop, `--project`, `--dir` and `--force` flags, removing the old skill for the user, writing over edited files, a rule of precedent's own on asking first on main or never pushing, and letting only the user's own confirmation count, which would forbid a decision the user handed over. The agent also refused teaching `skill install` each agent's folder.

## 25. Code and decisions: **the code says how things work now, a decision says what was chosen and why**

Decided 2026-12-25 by the user: "it is important that we let the code carry current implementation. and code doesn't document every decision with the annotations and neither should the decisions". A decision doesn't say how something is built. Code cites a decision only where someone might otherwise undo it by mistake, and code that cites nothing is normal. The agent who wrote this entry added the reason and the cost. The reason: a description of the code goes out of date when the code changes. The cost: `impact` can't list code that relies on a changed decision without citing it.
**Refused:** citing a decision everywhere it shaped the code, and describing in a decision how the code works.
**No test:** it is about what people write, and the CLI never judges that.

## 26. Guide and goal: **the user may name a guide for one goal, and four things always go to the user**

Decided 2026-12-25 by the user, who accepted RFC 0005 and then left releases to each project's own docs (§24). Agents can then build a whole system towards a goal, such as v0, without waiting for the user at each question and without losing what was decided. The rules file names the goal and the guide. Always the user's: changing the goal, reversing a decision the user made, changing who may decide, and anything public, costly or hard to undo. The exception is something public, such as a release, that the project's own docs let agents do (§24). A guide's decision holds as soon as it's written, and the user looks through all of them before the goal counts as reached. The user also said yes, on 2026-12-26, to a guide handing over to a builder while the only open questions wait for the user, as long as the page lists them and says the product isn't fully ready, because otherwise work stops whenever the user is away. A guide's entry says `by the guide`, and it writes one only for a choice someone could reasonably have made the other way. A builder stops only for a choice the user would want a say in that nothing covers, and asks the guide. The cost: work may be built on a decision the user then changes.
**Refused:** a guide with no limits or no end, holding work until the user confirms each decision, a roadmap file, and a check in the CLI for who decided.
**No test:** it is about who may decide, and the CLI can't tell. `tests/skill_files.rs` keeps the skill's sentences on it.

## 27. How the CLI looks: **one layout everywhere, colour only in a terminal**

Decided 2026-12-26 by the user, who asked for "a nice dx like homebrew or claude or antigravity" and chose this from three options. Output has short headings, one thing per line, and what to do next at the end. The words and layout are the same in a terminal, a pipe and CI, so a person and an agent read the same thing. Colour never carries meaning on its own, because it is gone in a pipe and some people can't tell the colours apart. This sits under §21: no questions, and no new flags.
**Refused:** colour on the old text, which stays dense, and a separate layout for terminals, which is two versions to keep right.

## 28. Examples: **the skill asks for them and points builders at them, and a person compares**

Decided 2026-12-26 by the user. A decision says what was chosen and why, but not how the product looks, sounds or feels, so a builder needs to see examples too. The skill asks once what a builder should look at, such as screens, copy, a design file or another product. The page a builder starts from lists them. When the work is done, the skill asks the user to compare the result with them, because no command can judge that.
**Refused:** storing or judging examples in precedent, which would make it a design tool.
**No test:** it is about what people look at. `tests/skill_files.rs` keeps the skill's sentences on it.
