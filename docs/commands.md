# Commands

Run these at the top of your repo. To start from nothing, see [Set up](setup.md). The examples are from a made-up town library. Its four decisions are Loan length, Renewals, Opening hours and Reminders.

Colour shows only in a terminal. Setting `NO_COLOR` to any value that isn't empty turns it off there too.

- [precedent](#precedent)
- [init](#init)
- [check](#check)
- [status](#status)
- [impact](#impact)
- [coverage](#coverage)
- [entries](#entries)
- [skill install](#skill-install)
- [Exit codes](#exit-codes)

## precedent

With no command, `precedent` offers guided setup when run in a terminal at the top of a git repo that has no `precedent.toml`. It shows the rows `init` and `skill install` would write and asks once (`Enter` sets up, `c` chooses among beads, CI and the Claude Code skill, `n` leaves). When `bd` isn't installed and Homebrew is on `PATH`, a separate question asks before running `brew install beads`.

Without a terminal (or when `TERM` is `dumb` or `CI` is set), it prints the same rows and the commands for each choice on standard error, writes nothing and exits with 2. In a repo that already has `precedent.toml`, or away from the top of a git repo, it lists the commands (and in a subfolder, outside git or in a bare repo, says where to run `precedent init`) and exits with 2.

## init

`precedent init` guesses where things are, writes `precedent.toml`, sets up beads on the first run when `bd` is installed, and adds `precedent check` to your pre-commit hook. It asks no questions and never replaces a file.

```console
$ precedent init
Wrote
  ✓ precedent.toml         says what gets checked
      rules      PRODUCT.md
      decisions  DECISIONS.md
      rfcs       rfcs
      code       scripts, src
      tests      tests
  ✓ .git/hooks/pre-commit  runs precedent check before each commit

Note
  - Left out docs and examples, because their text often shows citations as examples.
  - Left out .github, because hidden folders usually hold settings.
  - Add any of these to precedent.toml if you want them checked.
  - Beads isn't installed. Install it from https://github.com/gastownhall/beads, then run precedent init --tracker beads.

Next
  1. Read precedent.toml and correct anything it got wrong.
  2. Run precedent check.
  3. CI is optional. precedent init --ci adds a GitHub Actions workflow, which checks what the hook can't: other clones, pull requests and cloud sessions.
  4. Add the two lines at https://github.com/dariye/precedent/blob/main/skill/references/formats.md#a-line-for-the-projects-agent-file to your agent file, such as AGENTS.md, so an agent that never loads the skill still reads a decision before it changes the code.
  5. Write a decision and cite it where the code relies on it: https://github.com/dariye/precedent/blob/main/docs/setup.md#write-a-decision-and-cite-it
```

When it can't safely change your hook, for example one written in another language, it leaves the hook alone and says what to do. The hook checks your files as they are on disk, not what you staged, and says so when a tracked file has changes that aren't staged.

`precedent init --ci` also writes `.github/workflows/precedent.yml`, which runs the check on GitHub Actions and so checks what was committed. CI is optional, and without `--ci` no workflow is written. [Set up](setup.md#run-it-in-ci) says what it holds and when `init` leaves it unwritten.

precedent reads decisions from one file. When `init` writes a new one and finds what looks like a folder of decision records, such as `doc/adr`, it names the folder, so you can add the ones that still hold.

On a first run in the main checkout of a git repo, `init` sets up [beads](https://github.com/gastownhall/beads), a task tracker, when `bd` is installed, keeping its files out of git. `precedent init --tracker none` leaves beads out, and `precedent init --tracker beads` sets it up explicitly (`--beads` still works as an alias). `init` never installs `bd`, stops `bd` if it takes longer than 30 seconds, and changes nothing more on a later run without `--tracker beads`.

If you add a rules file, an RFC folder, or a code or test folder later, add its line to `precedent.toml`. `check` doesn't read what isn't listed. An RFC is a written proposal to change the product.

When tests sit beside the code, add a pattern for their names to `tests`, as in `tests = ["*_test.go"]`, even when you have only just written the first one. `*` stands for any characters. `init` does this for the usual names in Go, JavaScript, TypeScript and Python.

## check

`precedent check` fails when something cites a decision or RFC that doesn't exist, a record is broken, or a file name pattern in `tests` matches no file. A record is the rules file, the decisions file or an RFC. A pass means the links and records hold up, not that the code follows a decision. Each count of citations is how many that path or pattern holds. A number with a dot, such as `§4.2`, isn't counted when there is no decision 4.

```console
$ precedent check
Scanned
  PRODUCT.md      3 citations
  DECISIONS.md    0 citations   4 decisions
  rfcs            3 citations   3 RFCs
  src             3 citations   2 files
  tests           1 citation    1 file
Ignored src/vendor.
Left out nothing.

✓ The links and records hold up. 0 errors, 0 warnings.
```

It also fails when a listed file is missing or can't be read. Here decision 4 is gone, and the code still cites it:

```console
$ precedent check
src/reminders.py:1: error: §4 is cited but DECISIONS.md has no entry 4.
  fix  Cite an existing decision, or add entry 4 to DECISIONS.md.

Scanned
  DECISIONS.md    0 citations   2 decisions
  src             1 citation    1 file
Ignored nothing.
Left out nothing.
Not listed in precedent.toml: rules, rfcs, tests, ignore.

✗ 1 error, 0 warnings.
```

`precedent check --strict` fails on warnings too. [Reading files](reading-files.md) says which files are read and what counts as a citation.

## status

`precedent status` shows what is in the repo.

```console
$ precedent status
Layout
  Rules      PRODUCT.md
  Decisions  DECISIONS.md, 4 decisions
  RFCs       rfcs, 3 RFCs
  Code       src
  Tests      tests
  Ignored    src/vendor

RFCs
  RFC 0001  Accepted  §4  Reminders        not marked built
  RFC 0002  Draft     -   Renewing online
  RFC 0003  Refused   -   Late fees

Accepted, not marked built: RFC 0001.
Check: 0 errors, 0 warnings.
```

`precedent status --json` prints the same facts for a program. [Its page](json.md) has an example from another made-up repo.

## impact

`precedent impact` lists what to reread before you merge. It compares your files with the commit where the branch left main, so work you haven't committed counts too. On main it sees only work that main doesn't have yet, so run it before you commit or push there. After that, use `precedent impact 1` with the decision's number. When main already has everything here, it says there is nothing to compare. If it can't find main, it says what to do.

- First, it lists every place citing a decision your branch changed, so you can check that each still holds, and with [beads](#init) it lists the open beads that cite it too, under `open work`.
- Then it lists the decisions cited by what else your branch changed, so you can check that each change still does what they say.
- A code or test file counts whole. The rules file and accepted RFCs count by their changed lines.
- It names the numbers of both at the start and again just before the last line that counts them, so output cut to its first or last lines still names every one. The first label reads `Added:` when every decision in it is new.

In this example a branch changed decision 1, one rule and `src/reminders.py`:

```console
$ precedent impact
Compared with d3d3a23, where this branch left main.
Changed: §1
To reread: §4

§1 changed: Loan length
  code
    src/loans.py:3
  tests
    tests/test_loans.py:5
  records
    PRODUCT.md:7

1 decision changed, cited in 3 places. Check that each place still holds.

This branch changed places that cite this decision, and the decision stayed as it was:

§4: Reminders: two days before the due date
  code
    src/reminders.py
  records
    PRODUCT.md:9

Changed: §1
To reread: §4
1 decision to reread. Check that each change still does what it says.
```

These count as changed even when they may not be, so they are listed whenever they cite a decision:

- a file that a filter stores in another form, such as with Git LFS
- a file in a submodule or a nested repository
- a rules file or RFC under a linked folder
- a link that goes through a linked folder, to another link, to a file git doesn't track, or out of the repository

`precedent impact 1` lists the places citing decision 1, changed or not, and needs no git.

```console
$ precedent impact 1
§1: Loan length
  code
    src/loans.py:3
  tests
    tests/test_loans.py:5
  records
    PRODUCT.md:7
```

Where the repo uses beads, `impact` and `impact 1` also list open beads that cite the decision in their title, description, design or acceptance criteria, as a group called `open work` after the files, in id order. The counts at the end still count places in files only; when only open beads cite what changed, the line says the decisions are cited in no file yet. It looks for `.beads` beside `precedent.toml`, then at the top of the repo, then at the top of the main checkout when you are in a worktree (without git, only in the first place), passing over a folder that holds no database. A worktree moved by hand needs `git worktree repair` before `impact` can find its main checkout. Because beads comes from this machine and often isn't in git, `impact` can differ between two machines, or between your laptop and CI. `check` never reads beads, so it gives the same answer everywhere. When `bd` is missing, fails, takes longer than 10 seconds or prints something that isn't a list, or the beads are kept somewhere else, can't be read safely or have a link in the way, one line says `Open work wasn't read: ...` with the reason, the rest of the list is still printed, and the exit code stays 0. Stopping `impact` with Ctrl-C while `bd` is running can leave two private (`0700`) `precedent-bd-*` folders in your temporary directory, one holding `bd`'s output so far and a link to the database.

## coverage

`precedent coverage` lists the decisions no test cites. A decision that needs no test says why in its entry, on a line starting `**No test:**`.

```console
$ precedent coverage
Gaps: no test cites these.
  §2  Renewals
  §4  Reminders

No test, on purpose:
  §3  Opening hours: it is a notice on the door, so there is nothing to run.

1 of 4 decisions is cited by a test.
```

## entries

`precedent entries` lists the decisions in the order of the file, one line each, with the choice when the heading has one. It reads only `precedent.toml` and the decisions file, and doesn't run `check`.

```console
$ precedent entries
§1: Loan length: 21 days
§2: Renewals: one
§3: Opening hours
§4: Reminders: two days before the due date

4 decisions in DECISIONS.md.
```

`precedent entries --json` prints them for another tool, with each entry's lines and text. [JSON output](json.md) lists its fields and shows how to link to a decision.

## skill install

The command-line tool checks facts. The skill is for the judgement calls, such as writing rules, getting decisions out of an existing project, settling decisions and reviewing RFCs.

With precedent [installed](../README.md#install), run `precedent skill install` to put it in `~/.claude/skills/precedent`. Claude Code looks there, so type `/precedent` to start. Run it again after you update precedent. It never writes over a file you edited. It names any file in that folder that isn't part of the skill, and leaves it alone.

For any other agent, or if you would rather, run `npx skills add dariye/precedent`. This adds it to the current project. Use `-g` for all your projects. It is a separate tool that needs Node.js 22.20 or newer and sends its own usage data, which `DISABLE_TELEMETRY=1` turns off. Run it again after you update precedent. It replaces the skill's folder, so your edits and any files you added there are lost.

With the skill, you can name a guide for one goal. Before the goal counts as reached, you look through what was decided in your place, by the guide or by an agent you asked to decide.

The skill comes only from `precedent skill install` or `npx skills add dariye/precedent`. A skill named precedent under another owner isn't this one. The skill holds no scripts and never tells an agent to fetch one and run it.

To keep a copy in a repo, use a hidden folder such as `.claude/skills/precedent`, which `precedent init` doesn't list as code. If `code` covers it all the same, as `code = ["."]` does, add it to `ignore`, because the skill's examples cite decisions your repo doesn't have.

## Exit codes

| Command | 0 | 1 | 2 |
| --- | --- | --- | --- |
| `precedent` | setup finished, or you left with `n` or end of input | setup finished, and requested beads failed or `bd` still wasn't on `PATH` after `brew` | couldn't write, repo or skill changed while waiting, three answers weren't understood, skill install failed, or no terminal / already set up / not at repo top |
| `check` | pass | fail | couldn't run |
| `status`, `impact`, `coverage`, `entries` | ran | not used | couldn't run |
| `init` | finished (including default beads failing or `bd` missing) | `bd` failed with `--tracker beads` or `--beads` | couldn't run or couldn't write |
| `skill install` | installed and current | not used | stopped without installing |

Ctrl-C during `precedent`'s questions or while `brew` runs ends the process by the signal (shown as 130 in a shell).

`status`, `impact`, `coverage` and `entries` never fail on what they find. When `check` would find errors, `status`, `impact` and `coverage` say so, because their list may be incomplete. `entries` reads only `precedent.toml` and the decisions file, so it doesn't count `check`'s errors.
