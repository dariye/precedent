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

Decided 2026-12-23. Reasoning: precedent-996. The whole plan in `docs/build-plan.md` gets built. The user settles each open decision in order, and the work runs through Paseo.

## 5. Name: **precedent, as a working name**

Decided 2026-12-23. Reasoning: precedent-wlf. A precedent is a past decision that binds later ones until it is overruled. No package name is reserved yet.

## 6. File format: **numbered entries, cited as §N**

Decided 2026-12-23. Reasoning: precedent-6vi.1. It suits rewriting in place (§1), and the user's repos already cite decisions this way. An entry needs a number, a title, a choice and a date. The reason, refused options and bead link are optional. RFCs start with a bullet-list header.
**Refused:** `D-007` entries with status fields, and supporting two formats.

## 7. CLI and skill: **facts in the CLI, judgement in the skill**

Decided 2026-12-23. Reasoning: precedent-6vi.2. The same files always give the same result, so CI can block a merge on it. A pass means the links and records hold up, not that the code follows the decision.
**Refused:** model calls, network access, telemetry, and editing rules or decisions from the CLI.

## 8. Repo layout: **declared in `precedent.toml`, written by `init`**

Decided 2026-12-23. Reasoning: precedent-6vi.3, precedent-l94. Nothing is guessed at check time, so a wrong guess can't skip a folder and still pass. The keys are `rules`, `decisions`, `rfcs`, `code`, `tests` and `ignore`, with paths relative to the repo root: one path for `rules`, `decisions` and `rfcs`, and a list for `code`, `tests` and `ignore`. The rules file is scanned for citations too, because a rule can cite a decision that's gone, just as code can. A listed path that doesn't exist is an error, and `check` prints what it scanned.
**Refused:** detection on every run, unwritten defaults, and leaving the rules file out.

## 9. Citations: **any `§N` in code, tests or the rules file counts, no reason required**

Decided 2026-12-23. Reasoning: precedent-6vi.4, precedent-l94. Existing code already cites this way, nearly always with a reason beside it. An RFC number with a leading zero, like `RFC 0012`, is the repo's own, and any other RFC number is ignored. `RFC 0012 §4` cites the RFC, not decision 4.
**Refused:** a strict marker such as `@ref`, and reporting a citation that has no reason.

## 10. Findings: **errors block, warnings don't**

Decided 2026-12-23. Reasoning: precedent-6vi.5, precedent-can, precedent-qes. Errors are broken references, duplicate numbers for decisions and for RFCs, a listed path that doesn't exist, and files that can't be read. A broken link in a listed folder counts as a file that can't be read, and is reported at the link. Warnings are missing details: a choice, a date, an RFC index row, or the decision an accepted RFC became. `check --strict` makes warnings block too, and this repo runs it from the start.
**Refused:** a baseline file of old findings, a full clean-up before a repo can start, letting two RFCs share a number, and skipping a broken link without a finding.

## 11. Changed decisions: **list the code citing them, never block**

Decided 2026-12-23. Reasoning: precedent-6vi.6. The CLI can't tell a wording fix from a real change, and one decision can be cited in 50 places. `impact` compares the branch with main and lists every place citing a decision that changed. CI prints the list on the PR, and the skill has the builder and reviewer go through it.
**Refused:** warning until each place is edited or acknowledged, and blocking until every citing file is edited.

## 12. Decisions with no test: **a `**No test:**` line, shown only by `coverage`**

Decided 2026-12-23. Reasoning: precedent-6vi.7. A missing test is normal between deciding and building, and a warning there would push people to write a throwaway reason. `coverage` lists a decision with the line as deliberate, with its reason, and any other decision no test cites as a gap. The skill runs it during review.
**Refused:** a `check` warning when both the line and a test are missing, and a list of exceptions in `precedent.toml`.

## 13. RFC states: **Draft, Accepted or Refused, with an optional `Built:` line**

Decided 2026-12-23. Reasoning: precedent-6vi.8. Approval and progress are separate facts, and RFCs are often built in parts. The line says what shipped and when, such as `Built: 2026-12-03, slices 1-4`. The builder adds it in the PR that finishes the work, so the user's merge confirms it. `status` lists accepted RFCs without it as not marked built, and `check` says nothing.
**Refused:** Built as a third status, and leaving progress to beads.

## 14. Beads: **optional, and `init` offers to set it up**

Decided 2026-12-23. Reasoning: precedent-6vi.9. Beads holds the working record behind an RFC: its tasks, design notes, evidence and reasoning. The repo holds what a reader needs, because beads may not be in git. The CLI reads a bead id as plain text and never looks it up, so a clone and CI get the same result. `init --beads` sets beads up in the repo. If `bd` isn't installed, it prints the install command, and the skill offers to run it, because the CLI doesn't use the network (§7).
**Refused:** requiring beads, and checking bead ids when beads is present.

## 15. GitHub remote: **private now, public later**

Decided 2026-12-23. Reasoning: precedent-6vi.10. Draft PRs and CI both need a remote, and nobody else needs to see an unfinished tool. The user makes it public once it passes on their own repos. Commits here use a GitHub no-reply address, because a public repo shows the author's email in every commit.
**Refused:** public from the start, and staying local.

## 16. Where it fits: **it checks a product constitution**

Decided 2026-12-23. Reasoning: precedent-6vi.11. A product constitution is the rules, decisions and RFCs a repo already keeps in markdown. statute does the same job for how agents behave, and LLP is a fuller way of writing linked docs. Neither reads the user's files as they are, shows what a changed decision touches, or lists decisions no test cites. The README says so plainly.
**Refused:** adding `impact` and `coverage` to LLP instead, and supporting LLP's format as well.

## 17. Sharing: **MIT or Apache-2.0, released with `dist`**

Decided 2026-12-23. Reasoning: precedent-6vi.12. It covers easy installs with the least to maintain. `dist` builds the Mac and Linux binaries, the install script and the Homebrew formula, and mise installs from the same GitHub release. Each release also goes to crates.io, for people who already use Rust. The Homebrew tap is created when the first public release is ready. The skill is called `precedent` and replaces `storyboard`, with no alias.
**Refused:** a release workflow written by hand, crates.io as the only way to install, and keeping `/storyboard` as an alias.

## 18. Finding text: **says where it is and how to fix it**

Decided 2026-12-23. Reasoning: precedent-094. Whoever reads a finding, person or agent, can act on it without looking up the rule. It names a file, and a line where there is one.

## 19. Problem and product: **a framework for many agents building one product**

Decided 2026-12-23. Reasoning: precedent-mup. The problem is the one big organisations have: decisions and taste don't reach whoever is doing the work. The answer is a way of writing down the product constitution, a command-line tool that checks it, and a skill for the judgement calls. It doesn't promise alignment, because a pass can't prove it (§7).
**Refused:** describing it as only a command-line tool.

## 20. Done: **four checks, and a trail of how we got here**

Decided 2026-12-23. Reasoning: precedent-mup. How we got here matters as much as getting here, so every decision leaves a trail: what was chosen, why, and what was refused. The four checks in `PRODUCT.md` say when precedent itself is finished. The skill asks for the trail, and `check` stays quiet when it's missing (§6).
**Refused:** a `check` warning for a decision with no reason.
