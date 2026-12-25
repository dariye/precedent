# Build `precedent`, a CLI that keeps code true to its decisions

It checks that rules, decisions, RFCs, code and tests still agree. The CLI is in Rust, with a skill for the judgement calls. This file holds the order and the reasons. Live status is in beads: `bd ready`, `bd show precedent-6vi` (decisions), `precedent-to6` (build), `precedent-9tx` (real repos).

## Already decided by the user
- Decisions are rewritten in place. History lives in beads and git.
- Rust. For the user first, built to be shared.
- We build all of it, take one decision at a time, and run the work through Paseo.
- Working name `precedent`.

## Step 1: set up the repo
- Create `~/workspace/personal/precedent` and ignore it in the `personal` repo.
- Add local-only beads (kept out of git, because exports carry the author's email), `AGENTS.md`, the leak check and Paseo worktree setup. Confirm with `doctor`.
- Draft the product rules, and record only the decisions listed above.
- File each question below as a `decision` bead. Build tasks wait on the ones they need, so agents only pick up settled work.
- The first commit goes on main and asks for the user's approval. Nothing is pushed.

## Step 2: decisions, one at a time, in this order
1. **File format:** how rules, decisions and RFCs are written. My pick: `§N` entries, as in another of the user's repos. The current templates still say "never rewrite", so they can't be copied as they are.
2. **CLI and skill split:** my pick is facts in the CLI, judgement in the skill.
3. **Config:** declared in `precedent.toml`, or detected? My pick: `init` detects, then writes the file.
4. **Citations:** is a reason required after `§7`, and how do we tell our RFCs from internet ones?
5. **Failures:** what blocks a merge, what only warns, and how do existing repos start without a wall of errors?
6. **Changed decisions:** when `§7` changes, must the PR touch or acknowledge the code citing it?
7. **Tests:** how does a decision say "not tested, because..."?
8. **RFC states:** add "built" after "accepted"?
9. **Beads:** required or optional? My pick: optional.
10. **GitHub:** a private remote now? Draft PRs and CI both need one. My pick: yes, public later.
11. **Difference from `statute` and LLP:** `statute` is also Rust, but compiles agent rules into `AGENTS.md`. Study it before going public.
12. **Sharing:** licence, Homebrew, mise, release tooling, and what happens to `/storyboard`. Settled: `precedent` replaces it (§17).

## Step 3: build, one Paseo task and PR each
1. **Failing examples:** small made-up repos, each breaking one rule. Never copies of real projects. (needs 1, 4, 5)
2. **`check`:** then run it on its own repo in CI. (needs 1 to 5, 8, 10)
3. **`status --json`, `impact` and `coverage`.** (needs 6, 7, 9)
4. **`init`:** adds to the beads git hooks and never replaces them. (needs 3, 9)
5. **The skill,** plus `skill install`, reading the CLI's JSON. (needs 2, 12)
6. **Releases:** Homebrew, mise, an install script and crates.io. (needs 11, 12)

Each task: the lead plans, the user approves, one model family builds, another reviews, and it merges once the review is clean and CI passes.

## Step 4: use it on real repos
- Run it read-only on three of the user's own repos. Check every finding by hand and fix false alarms first.
- Then turn it on in each repo through its own PR. One of them needs an RFC, because its checks forbid rewriting a decision.
- Replace the storyboard skill with `precedent`, and update the workflow templates to match. Work repos stay out.

## Done when
- Every rule has an example that fails without its check.
- Its own repo passes in CI, and three of the user's own repos pass with no known false alarms.
- A fresh machine can install it and run `init` and `check` using only the README.

## Main risk
A checker can pass itself while being wrong. The failing examples and the three real repos are the proof, not its own green build.
