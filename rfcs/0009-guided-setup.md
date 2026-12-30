# RFC 0009: guided setup, with beads picked by default

- **Status**: Accepted 2026-12-30, by the user
- **Decision**: §7, §14, §23, §24, §27
- **Built**: 2026-12-30, all of it

**How it fits:** it changes five decisions. RFC 0002 keeps its text, as an accepted RFC does.

| Decision | Today | With this RFC |
| --- | --- | --- |
| §7 | The CLI never uses the network | Still true of precedent itself. In one place, setup in a terminal, it runs `brew install beads` after a yes to a question that shows that command. What brew fetches and reports is brew's |
| §14 | Beads is set up only with `init --beads` | It is picked by default on a repo's first setup, and `--tracker none` leaves it out. Beads stays optional |
| §23 | `init` takes `--beads` and `--ci`. Plain `precedent` only lists commands | `init` takes `--tracker` and `--ci`, and still asks nothing. Plain `precedent` offers setup in a repo that has none |
| §24 | The skill is installed only by running `skill install` | Setup in a terminal runs it too, when the person accepts |
| §27 | No questions, and the same words everywhere | Questions only in plain `precedent`, and only in a terminal. There the question takes the place of a list of commands, and the output and exit code follow the answer. The rest is the same everywhere |

## Why

Someone who installs precedent and types `precedent` gets a list of commands and exit code 2. They have to find out that `init` comes first, that the skill is a second command, and that beads exists at all: `init` doesn't mention it without its flag.

Beads now does something for precedent's own job. When a decision changes, `impact` lists the open work that cites it (RFC 0008). Without beads that list is empty, and most people would never learn why.

§23 refused questions because they stop agents and scripts. That stays true, so an agent is never asked anything, and everything a person can choose has a command.

## Proposal

1. **Plain `precedent` in a repo that isn't set up.** Not set up means there is no `precedent.toml` here. In a terminal, at the top of a git repo, it shows what setup would do and asks once:

   ```
   precedent 0.3.0
   Keeps your code and the decisions behind it in step.

   This repo isn't set up. Setup would do this, and replace nothing:

     + precedent.toml         checks src, with tests in tests
     + DECISIONS.md           empty, for your decisions
     + .git/hooks/pre-commit  runs precedent check before each commit
     + beads                  a task list for your agents, in .beads, kept out of git
     + the skill              for Claude Code, in ~/.claude/skills/precedent
     - CI                     left out, it is optional

   Beads is optional. With it, agents keep open work in one place on this
   machine, and precedent impact lists the work a changed decision affects.

   Nothing is written until you answer.
   Press Enter to set up, c to choose, n to leave:
   ```

   The rows come from `init`'s own plan, so the screen can't promise what `init` won't do. Enter accepts every row with a `+`. What is already there, or can't be changed safely, has a `-` and says why, and a hook that is there says the check is added to it.
2. **Choosing.** `c` asks at most three yes or no questions, each on its own line, and only those that apply: beads (yes), a GitHub Actions workflow (no), and the skill for Claude Code (yes). When none applies, `c` isn't offered. Folders, the hook and how to install beads are shown and never asked, because they can be worked out.
3. **What it runs.** The same as `precedent init` with the flags chosen, then `precedent skill install`. It names both, so the person learns them, and ends with `init`'s report, without the lines on what was just chosen.
4. **When `bd` isn't installed.** Its row says so, and Enter alone never downloads anything. With Homebrew there, and when beads can be set up here (the main checkout, with no `.beads` yet), one more question follows, after Enter or as the beads question under `c`:

   ```
     ? beads                  a task list for your agents. Not installed yet: brew install beads
   ```

   ```
   Install beads too? It runs brew install beads, which installs it for all your repos. [Y/n]
   ```

   So beads is still picked by default, and the yes is to that command alone. It is asked before anything is written, and run last: the repo is set up and reported first, then one line says that the repo is set up and how to add beads later, should this stop. After that brew runs with its own output, and then beads is set up. If brew fails or is stopped with Ctrl-C, that line has already said what to do. Without Homebrew nothing is asked or installed: the row has a `-` and gives the address to install it from. precedent runs no other installer, and never a script from the internet.
5. **No terminal.** Plain `precedent` prints the same rows and writes nothing. In place of the question it lists a command for each choice, and says that `init` neither installs `bd` nor the skill. A terminal means that standard input and output are both one, `TERM` isn't `dumb` and `CI` isn't set.
6. **Already set up, or not at the top of a git repo.** Plain `precedent` stays as it is today. In a subfolder, with no git or in a bare repo, it also says where to run `precedent init`. In a worktree the beads row says that beads lives in the main checkout.
7. **`init`.** It asks nothing. `--tracker beads` sets beads up, `--tracker none` leaves it out, and `--beads` keeps working as the first. With no flag, on the run that writes `precedent.toml`, it sets beads up when `bd` is installed, and otherwise says in one line how to get it. It never installs `bd`. A later run without the flag changes nothing more, as today. `bd` is stopped when it takes longer than 30 seconds.
8. **Stopping.** `n`, Ctrl-C and the end of input leave without writing anything, because every question comes before the first write. When the repo changed between the screen and the answer, setup says so and writes nothing.
9. **Exit codes.**

   | What happened | Code | Printed on |
   | --- | --- | --- |
   | Setup finished, or the person left with `n` or the end of input | 0 | standard output |
   | Setup finished, and beads was asked for and failed. Enter, a yes and `--tracker beads` all ask for it | 1 | the reason on standard error |
   | `init` with no flag, and beads failed | 0, with a note | standard output |
   | `--tracker beads` with no `bd` | 0, with how to install it, as today | standard output |
   | Setup finished, and `bd` still isn't found after brew | 1, with a hint to open a new terminal | standard error |
   | Ctrl-C, at a question or while brew runs | ended by the signal, which a shell shows as 130 | nothing more |
   | Couldn't write, the repo changed, or three answers it didn't understand | 2, and nothing after it runs | standard error |
   | The skill couldn't be installed after the repo was set up | 2, and it says the repo is set up. brew isn't run | standard error |
   | No terminal, already set up, or not at the top of a git repo | 2, as today | standard error |

10. **The skill.** Its row is there when `~/.claude` is there and holds no precedent skill, and setup never touches one that is. For other agents a next step gives `npx skills add dariye/precedent`, which precedent never runs. The skill's own text on `init` names beads and `--tracker none`, because it tells the person what `init` writes before it asks.
11. **Other trackers.** The choice is called the tracker, so a second one, such as Linear, is a new value and not a new flag. None is built here. `precedent.toml` doesn't record the choice: beads is on one machine and found by its folder, and an unknown key stops every older version.

## What it costs

- **A first exception to "never uses the network".** precedent still opens no connection itself, but a yes to one question starts a program that does. Nothing else can start it: not `init`, not a flag, not a run without a terminal.
- **Beads where it wasn't asked for.** Having `bd` installed doesn't mean wanting it in every repo. It stays on that machine and out of git, and the report says how to remove it.
- **An agent with a terminal counts as a person.** It waits at the question until its own time limit. The skill and the docs tell agents to run `precedent init`, never plain `precedent`.
- **A screen a person sees once per repo.** Agents never see it. The part that lasts is `init`'s default and its flags.

## Weighed

- **One Enter for everything, the download included.** It is one key less. People press Enter on a short screen without reading, and expect files in the repo, not a program for the whole machine.
- **Leaving the download to `c`.** Most newcomers don't have `bd`, so beads would be off by default for nearly all of them.
- **Not running brew at all,** and printing the command. It keeps §7 whole, and leaves the newcomer to run two more commands.
- **A new line on what is set up,** each time plain `precedent` runs. `status` already says it, and naming missing beads each time would nag those who chose not to have it.
- **Printing the plan and asking nothing.** It gives most of the gain with no new rule. It leaves a newcomer two commands to copy, which is what this is meant to end.
- **An arrow-key menu.** Three questions don't need one, and it needs a library and a special terminal mode.

## What stays refused

- Questions in `init`, or in any command but plain `precedent`.
- Requiring beads, checking bead ids (§14), and any installer but Homebrew.
- Editing an agent file, and writing a workflow that nobody asked for (§23).
- A flag that installs `bd`.

## Tests that lock it

- With no terminal, on either side, with `CI` set or a dumb terminal, plain `precedent` writes nothing, never waits and exits with 2, with `bd` there and not.
- In a terminal: Enter, `c` with each answer, `n`, Ctrl-C and the end of input. After the last three no file has changed.
- What the screen says will be written is what is written, for each combination, and for a repo with its own hook, a husky repo, one with a decisions file and an empty one.
- `brew` is started only after a yes to its own question, only when `bd` is missing, only after the repo is set up, and with exactly `install beads`. Never by `init` with any flags.
- brew fails, is stopped with Ctrl-C, or leaves no `bd`: the repo is set up whole, `bd` isn't run, and the line on adding beads was printed before brew started.
- `init` with no flag: beads on the first run when `bd` is there, not on a later run, and exit code 0 when that default fails or takes too long. With the flag, 1.
- `--beads` and `--tracker beads` do the same. An unknown tracker is refused with the names it knows.
- Each line of the exit code table.
