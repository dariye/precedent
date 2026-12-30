# RFC 0009: guided setup, with beads picked by default

- **Status**: Draft

**How it fits:** it changes five decisions. RFC 0002 keeps its text, as an accepted RFC does.

| Decision | Today | With this RFC |
| --- | --- | --- |
| §7 | The CLI never uses the network | Still true of precedent itself. In one place, setup in a terminal, it runs `brew install beads` after the person has seen that command and accepted it |
| §14 | Beads is set up only with `init --beads` | It is picked by default on a repo's first setup, and `--tracker none` leaves it out. Beads stays optional |
| §23 | `init` takes `--beads` and `--ci`. Plain `precedent` only lists commands | `init` takes `--tracker` and `--ci`, and still asks nothing. Plain `precedent` offers setup in a repo that has none |
| §24 | Only `skill install`, run by hand, puts the skill in place | Setup in a terminal runs it too, when the person accepts |
| §27 | No questions, the same layout everywhere | The same layout everywhere. Questions only in plain `precedent`, and only in a terminal |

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
     + beads                  a task list your agents share, kept in .beads
     + the skill              for Claude Code, in ~/.claude/skills/precedent
     - CI                     left out, it is optional

   Beads is optional. With it, agents keep open work in one place on this
   machine, and precedent impact lists the work a changed decision affects.

   Nothing is written until you answer. To skip the questions: precedent init
   Press Enter to set up, c to choose, n to leave:
   ```

   The rows come from `init`'s own plan, so the screen can't promise what `init` won't do. Enter accepts every row with a `+`.
2. **Choosing.** `c` asks at most three yes or no questions, each on its own line, and only those that apply: beads (yes), a GitHub Actions workflow (no), and the skill for Claude Code (yes). Folders, the hook and how to install beads are shown and never asked, because they can be worked out. All questions come before the first write.
3. **What it runs.** The equivalent of `precedent init` with the flags chosen, then `precedent skill install`. It names both, so the person learns them, and ends with `init`'s report and at most three next steps.
4. **When `bd` isn't installed.** With Homebrew there, the row says so, and Enter accepts it like the others:

   ```
     + beads                  a task list your agents share. Runs brew install beads, which downloads it
   ```

   precedent shows brew's own output. If it fails, setup goes on without beads, and the report says how to add it later. Without Homebrew nothing is installed: the row has a `-` and gives the address to install it from. precedent runs no other installer, and never a script from the internet.
5. **No terminal.** Plain `precedent` prints the same screen, writes nothing, and in place of the question lists a command for each choice. It exits with 2 and prints on standard error, as today. A terminal means that standard input and output are both one, and `TERM` isn't `dumb`.
6. **Already set up.** Plain `precedent` shows one line on what is here, such as `Set up here: 4 decisions in DECISIONS.md, open work in beads.`, then today's list of commands, with the setup ones last. If the hook or beads is missing, the line names the command that adds it. It asks nothing, prints on standard output and exits with 0. It exits with 2 today.
7. **`init`.** It asks nothing. `--tracker beads` sets beads up, `--tracker none` leaves it out, and `--beads` keeps working as the first. With no flag, on the run that writes `precedent.toml`, it sets beads up when `bd` is installed, and otherwise prints how to install it. It never installs `bd`. A later run without the flag changes nothing more, as today. When beads was asked for and failed, it exits with 1. When it was only the default, it says so and exits with 0.
8. **Stopping.** `n`, Ctrl-C and the end of input leave without writing anything. The last two are safe because nothing is written before the last answer.
9. **Outside the top of a git repo.** In a subfolder, or with no git, there is no guide: the list of commands, and where to run `precedent init`. In a worktree the beads row says that beads lives in the main checkout.
10. **The skill.** It is picked when `~/.claude` is there and holds no precedent skill. An older one is left alone, and a next step names the command. For other agents a next step gives `npx skills add dariye/precedent`, which precedent never runs. The skill's own text on `init` names beads and `--tracker none`, because it tells the person what `init` writes before it asks.
11. **Other trackers.** The choice is called the tracker, so a second one, such as Linear, is a new value and not a new flag. None is built here. `precedent.toml` doesn't record the choice: beads is on one machine and found by its folder, and an unknown key stops every older version.

## What it costs

- **A first exception to "never uses the network".** precedent still opens no connection itself, but Enter can start a program that does. The screen says so in the row, and nothing else can start it: not `init`, not a flag, not an agent without a terminal.
- **Beads where it wasn't asked for.** Having `bd` installed doesn't mean wanting it in every repo. It stays on that machine and out of git, and the report says how to remove it.
- **An agent with a terminal counts as a person** and would wait at the question. The line above it names `precedent init`.
- **A screen a person sees once per repo.** Agents never see it. The part that lasts is `init`'s default and its flags.

## Weighed

- **Never downloading on Enter.** The person would have to press `c` and say yes to the download. It is the more careful choice, and keeps the promise simpler. It was left out because the user wants beads picked by default, and the row names the command before anything runs.
- **Printing the plan and asking nothing.** It gives most of the gain with no new rule. It leaves a newcomer two commands to copy, which is what this is meant to end.
- **An arrow-key menu.** Three questions don't need one, and it needs a library and a special terminal mode.

## What stays refused

- Questions in `init`, or in any command but plain `precedent`.
- Requiring beads, checking bead ids (§14), and any installer but Homebrew.
- Editing an agent file, and writing a workflow that nobody asked for (§23).
- A flag that installs `bd`.

## Tests that lock it

- With no terminal, plain `precedent` writes nothing, never waits and exits with 2, in a repo with and without a setup, with `bd` there and not.
- In a terminal: Enter, `c` with each answer, `n`, Ctrl-C and the end of input. After the last three no file has changed.
- What the screen says will be written is what is written, for each combination.
- `brew` is started only after Enter or yes in a terminal, only when `bd` is missing, and with exactly `install beads`. Never by `init` with any flags.
- brew fails, brew is missing, and `bd` is still missing after brew: setup finishes, and one line says how to add beads.
- `init` with no flag: beads on the first run when `bd` is there, not on a later run, and exit code 0 when that default fails. With the flag, 1.
- `--beads` and `--tracker beads` do the same. An unknown tracker is refused with the names it knows.
- Set up already: the line, standard output and exit code 0.
