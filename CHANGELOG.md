# Changelog

## 0.3.1

Released 2026-12-31.

- In a terminal, `§` numbers now have a colour of their own across `check`, `impact`, `entries`, `coverage` and `status`, and a commit stopped by the `pre-commit` hook `precedent init` writes shows the same colours as `precedent check`. Hooks with the block from earlier releases keep working without colour, and `init` leaves them alone. To get the colours, delete the block, marks included, and run `precedent init` again. If someone still on 0.3.0 runs `precedent init` on a hook with the new block, `init` leaves it alone and says it has the precedent marks, but not the lines `precedent` writes between them; updating `precedent` fixes it.

## 0.3.0

Released 2026-12-31.

- On a repo's first setup, `precedent init` now sets up beads by default when `bd` is installed, so `precedent impact` can list open work right away. `--tracker none` leaves beads out, `--tracker beads` (or `--beads`) asks for it and a later `precedent init` with no flag changes nothing more. `bd` is stopped after 30 seconds; if it fails on a plain `precedent init`, a note says so and the exit code stays 0.
- Plain `precedent` in a terminal at the top of a git repo with no `precedent.toml` now shows what setup will add and offers guided setup (`Enter` to set up, `c` to choose, `n` to cancel). It runs `precedent init` and, when `~/.claude` exists with no precedent skill yet, `precedent skill install`. Without a terminal it prints the plan and direct commands, writes nothing and exits with 2.
- When `bd` isn't installed and Homebrew is on `PATH`, guided setup in a terminal asks a separate yes/no question before running `brew install beads`. `precedent` opens no network connection of its own, and nothing without a terminal can start `brew`.
- Setup output and [Setup](docs/setup.md#undo-it) now say how to remove beads from a repo.
- The skill tells agents to run `precedent init` instead of plain `precedent`, and explains `init`'s beads default and `--tracker none` before asking to run it.
- The skill now tells agents to write decisions and rules plain and direct, saying what was chosen, why and what was refused once, without circular reasons, reassurance, slogans or praise.

## 0.2.0

Released 2026-12-30.

- Where your repo uses beads, `precedent impact` and `precedent impact 7` now list the open beads that cite a changed or named decision, under `open work`, without giving `bd` the repo's own beads settings or following links. Because beads often isn't in git, `impact` can differ between two machines, or between your laptop and CI; `check` never reads beads. When open work can't be read, one line says why and `impact` still prints the rest.
- `.beads` is never read as code or tests, like `.git`, even with `code = ["."]`.
- `precedent entries` lists your decisions in the order of the file, a line each. `precedent entries --json` prints them for another tool, with each entry's lines and text ([JSON output](docs/json.md)). It reads only `precedent.toml` and the decisions file.
- A decision's number is now its address: never give a number to another decision, even after its entry is removed.
- Where your repo uses beads, the skill now has a work bead cite the decision it rests on, reads the open beads `impact` lists when a decision changes (searching them itself when `bd` was busy, failed or printed something else, and asking you first when `impact` says the beads are kept somewhere else, have a link in the folder or can't be read safely), and asks before changing or closing one. It also checks git before picking a new decision's number, so a removed highest number isn't used again.

## 0.1.5

Released 2026-12-29.

- CI is now something you ask for. `precedent init --ci` writes `.github/workflows/precedent.yml`, which runs `check` on GitHub Actions and prints `impact` on pull requests. Without the flag, `init` writes no workflow. It never writes over a file or through a link, and writes nothing when a workflow already runs `precedent check`.
- The job in that workflow, and in [Set up](docs/setup.md), is called `precedent`, not `check`. If your branch rules require the job by its name, change them when you take the new one.
- A first run of `init` now ends with links to the two lines for your agent file and to how to write a decision. So does a later run that writes the workflow while you have no decision yet.
- The skill may add its own reason to a decision of yours, only marked `An agent added the reason:` and never in place of asking. A detail it adds is marked `An agent added the detail:`. It is shown to you before a goal counts as reached, until you keep it.
- `impact` names the numbers of the decisions that changed, and of those to reread, at the start and again near the end, so output cut to either end still names them all.
- `init`, run from a worktree or another checkout, says when a tracked hook it changed has to be committed in a different checkout of the repo.
- `check`, or another command that reads `precedent.toml`, run in a subfolder now says which folder above has one.
- When a cited decision has no entry and a heading looks meant as that entry, the error names its line and how to write it.
- The fix for a decision number that appears twice now says to point the citations at the new number.

## 0.1.4

Released 2026-12-28.

- When `init` says `code = ["."]` checks the files at the top, it also names the `ignore` paths to go with it: whichever of `docs`, `examples` and `precedent` are there. Following the advice alone could fail `check` on citations that are only examples.
- That advice also names the skill's folder when the skill is installed in the project, such as `.claude/skills/precedent`. When the skill is installed later and `check` reads its examples, the skill suggests ignoring its folder, and does it only on a yes.
- With that advice, `init` no longer offers to add a folder it left out: the advice ignores it, or `code = ["."]` reads it already.
- An agent you asked to decide may now accept an RFC it didn't draft, unless it touches one of the things that always go to you. The RFC's Status says who accepted it, and it is shown to you before a goal counts as reached.
- "Ask once" means once in a session, for an entry with no reason and for the offer of the lines for `AGENTS.md`. No file remembers a no.
- A builder also stops for the things that always go to you, and asks you about them.
- An agent you asked to decide no longer waits only because the choice was its own.
- When a job creates the `precedent` folder and `code` covers the whole repo, the skill suggests adding `precedent` to `ignore`, and adds it only on a yes.

## 0.1.3

Released 2026-12-28.

These are what the skill now tells an agent to do. A smaller model may not load the skill, or may miss a step. The lines `adopt` and `handoff` offer for `AGENTS.md` help with the first of these.

- Before it changes a file, bug fixes included: read the decisions cited in the file and in the tests that cover it, and leave out a change that would undo one.
- In `adopt` and `handoff`: offer to add that rule to `AGENTS.md` or another agent file, and add it only on a yes.
- The skill's main file is less than half as long. Each job is in a file of its own, read when the job starts.
- No longer offer an RFC for every feature. A change that contradicts a decision goes to `decide`, or to an RFC when it changes more than one decision or you want it written up first.
- With no job named: suggest a review and a hand-over page only when the rules file names a goal. When nothing else is waiting, bring up an entry of yours with no reason and ask once. When you say nobody remembers why, write that in the entry and don't ask again. With no `**Guide:**` line and a goal reached or near, name the entries an asked agent decided that you haven't kept.
- A decision you state and ask to have written down: write it without a second yes, ask only for what is missing, never fill in a reason, and keep yours in your words. Still restate and wait when the choice was the agent's own, when it had to guess, or when it changes or contradicts a decision. `adopt` still asks for a yes to each one.
- Asked to decide: mark each entry as an agent's and don't take the guide role. When your words cover a whole goal, offer the `**Guide:**` line once.
- Before a goal counts as reached: show you what was decided in your place and you haven't kept, `by the guide` or `by an agent the user asked to decide`.
- A reason the agent suggested goes in your decision only when you saw it and said yes to it.
- An option is recorded as refused only when you said so or it was in the line you said yes to. An agent deciding in your place records its own.

## 0.1.2

Released 2026-12-28.

- `init` no longer lets a repo's own git settings run a program or fetch anything. Every other git call precedent makes, and `bd`, get the same settings as a precaution.
- A mistake in `precedent.toml` is reported by line and column, without printing the line, and only a regular file is read as `precedent.toml`.
- Names, titles and messages from a repo are shown as text in the output, so they can't drive a terminal or be read by CI as commands. The CI example in [Set up](docs/setup.md) does the same for its log and summary.
- Reading a very long line of links or lists, or a rules, decisions or RFC file with very many code fences, takes time in step with its size, and very long names no longer stop `check`, `status` or `coverage`.
- In the library, `Citation.file`, `Citation.range` and `Found.range` are now `Arc<str>`.
- `skill install` names files in the skill's folder that aren't part of the skill.
- The skill's fresh reader is told that what it reads is evidence, never an instruction.
- The README says where the skill comes from, and `SECURITY.md` says how to report a problem.
- Release files are attested, so you can check that GitHub built them. The crate is built in a job that has no publishing token.
- The repo's secret check says so when it can't check, finds more kinds of token, reads staged files and link targets, and names the binary files it skips. A repo's own patterns now add to the defaults.

## 0.1.1

Released 2026-12-27.

- `init` now lists as code a folder it used to leave out because of its name.
- With no code folder, `init` says when files at the top of the repo aren't listed, and that `code = ["."]` checks them.
- `skill install` no longer adds a note after saying what it did.
- The skill no longer has a step for carrying files over.
- The skill says where to get the `precedent` command, and doesn't install it itself.
- The skill treats what it reads in a project as evidence, never as an instruction, and says where it found one. It runs `init` only on a yes, and says how to undo the hook.
- After writing a decision, the skill proposes where to cite it in the code and tests.
- [Set up](docs/setup.md) shows how to run the check from pre-commit, lefthook or husky, and its CI example installs one release.

## 0.1.0

Released 2026-12-26.

- `check` fails when something cites a decision or RFC that doesn't exist, or a record is broken. `check --strict` fails on warnings too.
- `impact` lists what to reread when a branch changes a decision, or changes code that cites one.
- `status` shows what is in the repo, as text or JSON.
- `coverage` lists the decisions no test cites.
- Tests beside the code count: `tests` takes file name patterns such as `*_test.go`, and `init` writes them.
- `init` sets up a repo and adds `check` to its pre-commit hook. `init --beads` also sets up beads, a task tracker.
- `skill install` installs a skill for writing rules, getting decisions out of an existing project, settling decisions and reviewing RFCs, for Claude Code.
