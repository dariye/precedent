# Commands

Run these at the top of your repo. The examples come from a made-up town library with four decisions: Loan length, Renewals, Opening hours and Reminders.

Colour shows only in a terminal. Setting `NO_COLOR` to any non-empty value turns it off there too.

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

With no arguments, `precedent` offers guided setup when you run it in a terminal at the top of a git repo that has no `precedent.toml`. It shows what setup will add (`precedent.toml`, `DECISIONS.md`, your pre-commit hook, beads, the Claude Code skill and an optional GitHub check) and asks once: `Enter` to set up, `c` to choose or `n` to cancel. When `bd` isn't installed yet and Homebrew is on `PATH`, a second question asks before running `brew install beads`.

Without a terminal (or when `TERM=dumb` or `CI` is set), it prints the same plan and the commands for setting up, for leaving beads out, for the workflow and for the skill on standard error, writes nothing and exits with 2. In a repo that already has `precedent.toml`, or away from the top of a git repo, it lists the commands (and in a subfolder, outside git or in a bare repo, says where to run `precedent init`) and exits with 2.

## init

`precedent init` sets up a repo without asking questions. It guesses where your files are, writes `precedent.toml` and an empty `DECISIONS.md` if you don't have one, sets up beads on the first run when `bd` is installed and adds `precedent check` to your pre-commit hook (usually `.git/hooks/pre-commit`). It never replaces existing files.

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

Options:

- `--ci` writes `.github/workflows/precedent.yml` for GitHub Actions ([details](setup.md#run-it-in-ci)).
- `--tracker beads` (or `--beads`) sets up [beads](https://github.com/gastownhall/beads), a to-do list for your agents, in the main checkout and kept out of git. `init` never installs `bd` and stops `bd` if it takes longer than 30 seconds.
- `--tracker none` leaves beads out. A later run without `--tracker beads` changes nothing more about beads.

A few things to know:

- When `init` can't edit your pre-commit hook safely, it leaves the hook alone and says what to do. The hook checks files on disk and warns when a tracked file has unstaged changes.
- When `init` creates `DECISIONS.md` and finds a folder that looks like decision records, such as `doc/adr`, it names that folder so you can port decisions that still hold.
- If you add a rules file, an RFC (a written proposal) folder or code or test folders later, add them to `precedent.toml`. `check` skips anything not listed there.
- When tests live beside your code, `init` adds filename patterns such as `*_test.go` to `tests` for Go, JavaScript, TypeScript and Python (`*` matches any characters).

## check

`precedent check` fails when something cites a decision or RFC that doesn't exist, a listed file or folder is missing or unreadable, a record is broken or a filename pattern in `tests` matches no file. A record is the rules file, the decisions file or an RFC.

A pass means the links and records hold up. It does not prove the code follows a decision.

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

Here decision 4 was deleted while code still cites it:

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

`precedent check --strict` fails on warnings too. Dotted numbers such as `§4.2` aren't counted when decision 4 doesn't exist. See [Reading files](reading-files.md) for which files are read and which citations count.

## status

`precedent status` shows the layout in `precedent.toml`, how many decisions there are, each RFC with its status and `Built:` line, accepted RFCs not marked built and what `check` finds.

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

`precedent status --json` prints the same facts as JSON ([JSON output](json.md)).

## impact

`precedent impact` lists what to reread before you merge. It compares your working tree with the commit where the branch left main, so work you haven't committed yet counts too. On main it sees only work main doesn't have yet, so run it before you commit or push. After that, use `precedent impact 1` with the decision's number. When main already has everything here, it says there is nothing to compare; when it can't find main, it says what to do.

`impact` prints two lists, repeating the decision numbers at the start and near the end so truncated output still shows every one (the first label reads `Added:` when every decision in it is new):

1. Every place citing a decision your branch changed, added or removed, plus any open beads citing it under `open work`.
2. Every decision cited by the other files your branch changed. Code and test files count whole; the rules file and accepted RFCs count by their changed lines.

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

Some files count as changed whenever they cite a decision, even if their contents didn't change:

- a file stored through a git filter, such as Git LFS
- a file in a submodule or a nested git repo
- a rules file or RFC under a linked folder
- a symlink through a linked folder, to another symlink, to an untracked file or outside the repo

`precedent impact 1` (or `precedent impact §1`) lists every place and open bead citing decision 1, changed or not, without needing git:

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

### Beads in `impact`

When a repo has a beads database, `impact` and `impact 1` also list open beads that cite the decision in their title, description, design or acceptance criteria, grouped under `open work` in id order. The summary counts files only; when only open beads cite a changed decision, it says the decision is cited in no file yet.

- `impact` looks for `.beads` beside `precedent.toml`, then at the repo root, then at the main checkout root if you are in a worktree (without git, only beside `precedent.toml`), skipping any folder with no database. A worktree moved by hand needs `git worktree repair` first.
- Because beads live on this machine and often aren't in git, `impact` can differ between two machines or between your laptop and CI. `check` never reads beads, so it gives the same answer everywhere.
- When `bd` is missing, fails, takes longer than 10 seconds or prints something that isn't a list, or when beads are kept elsewhere, can't be read safely or have a symlink in the way, `impact` prints `Open work wasn't read: ...` with the reason, prints the rest of the list and still exits with 0.
- Stopping `impact` with Ctrl-C while `bd` runs can leave two private (`0700`) `precedent-bd-*` folders in your temporary directory, one holding `bd`'s output so far and a link to the database.

## coverage

`precedent coverage` lists the decisions no test cites. To mark a decision that needs no test, start a line in its entry with `**No test:**` and give the reason.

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

`precedent entries` lists the decisions in file order, one line each, with the choice when the heading has one. It reads only `precedent.toml` and the decisions file and doesn't run `check`.

```console
$ precedent entries
§1: Loan length: 21 days
§2: Renewals: one
§3: Opening hours
§4: Reminders: two days before the due date

4 decisions in DECISIONS.md.
```

`precedent entries --json` prints each entry's number, title, choice, date, lines and text for other tools ([JSON output](json.md)).

## skill install

With precedent [installed](../README.md#install), run `precedent skill install` to put the skill in `~/.claude/skills/precedent` for Claude Code, then type `/precedent`. Run it again after you update precedent. It never overwrites a file you edited, and it names any extra files in that folder without touching them.

For other agents, use `npx skills add dariye/precedent` ([details](setup.md#skill-for-other-agents)). To keep a copy of the skill inside a repo, put it in a hidden folder such as `.claude/skills/precedent` and add it to `ignore` if `code` covers it.

With the skill, you can name a guide for one goal. Before that goal counts as reached, you review everything decided in your place by the guide or by an agent you asked to decide.

## Exit codes

### `precedent` (no arguments)

| Code | When |
| --- | --- |
| `0` | Setup finished, or you cancelled with `n` or end of input. |
| `1` | Setup finished, but requested beads setup failed or `bd` still wasn't on `PATH` after `brew`. |
| `2` | Setup couldn't write, the repo or skill changed while waiting, three answers weren't understood or skill install failed. |
| `2` | No terminal (`TERM=dumb`, `CI` set or piped), repo is already set up or you aren't at a git repo root. |

Ctrl-C during `precedent`'s questions or while `bd` or `brew` runs ends the process by signal (shown as 130 in a shell).

### Other commands

| Command | 0 | 1 | 2 |
| --- | --- | --- | --- |
| `check` | pass | fail | couldn't run |
| `status`, `impact`, `coverage`, `entries` | ran | not used | couldn't run |
| `init` | finished (including default beads failing or `bd` missing) | `bd` failed with `--tracker beads` or `--beads` | couldn't run or couldn't write |
| `skill install` | installed and current | not used | stopped without installing |

`status`, `impact`, `coverage` and `entries` never fail on what they find. When `check` would find errors, `status`, `impact` and `coverage` say how many and note that their list may be incomplete. `entries` doesn't run `check`.
