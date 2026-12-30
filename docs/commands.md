# Commands

Run these at the top of your repo. Examples use a made-up town library with four decisions: Loan length, Renewals, Opening hours, and Reminders.

Colour shows in a terminal unless `NO_COLOR` is set and non-empty.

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

With no arguments, `precedent` offers guided setup when run in a terminal at the top of a git repo with no `precedent.toml`. It shows what setup will add (`precedent.toml`, `DECISIONS.md`, pre-commit hook, beads, Claude Code skill, and optional GitHub check) and asks once: `Enter` to set up, `c` to choose, `n` to cancel. If `bd` is missing and Homebrew is on `PATH`, a second prompt asks before running `brew install beads`.

Without a terminal (or with `TERM=dumb` or `CI` set), it prints the same plan and the direct commands to `stderr`, writes nothing, and exits with 2. In a repo that already has `precedent.toml`, or away from a git repo root, it lists the commands and exits with 2.

## init

`precedent init` sets up a repo without prompts. It detects paths, writes `precedent.toml` and an empty `DECISIONS.md` if missing, sets up beads on the first run when `bd` is installed, and adds `precedent check` to `.git/hooks/pre-commit`. It never replaces existing files.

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

Flags:

- `--ci`: write `.github/workflows/precedent.yml` for GitHub Actions ([details](setup.md#run-it-in-ci)).
- `--tracker beads` (or `--beads`): set up [beads](https://github.com/gastownhall/beads) in the main checkout, kept out of git. `init` never installs `bd` and stops `bd` after 30 seconds.
- `--tracker none`: skip beads setup.

Notes:

- If the pre-commit hook cannot be edited safely, `init` leaves it alone and says what to do. The hook checks files on disk and warns about unstaged changes.
- When creating `DECISIONS.md`, if `init` finds an ADR folder such as `doc/adr`, it names it so you can port decisions that still hold.
- If you add a rules file, an RFC (written proposal) folder, or code/test folders later, add them to `precedent.toml`.
- For tests beside code, `init` adds filename patterns such as `*_test.go` to `tests` for Go, JavaScript, TypeScript, and Python (`*` matches any characters).

## check

`precedent check` verifies that every cited decision or RFC exists, all listed paths exist and are readable, records are valid, and every `tests` filename pattern matches at least one file. A record is the rules file, the decisions file, or an RFC.

A pass means links and records hold up. It does not prove code follows a decision.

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

Example failure when decision 4 was deleted:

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

`precedent check --strict` fails on warnings too. Dotted numbers like `§4.2` are skipped when decision 4 does not exist. See [Reading files](reading-files.md) for file discovery and citation rules.

## status

`precedent status` prints the configured layout, decision count, RFC states, accepted RFCs missing a `Built:` line, and check error/warning counts.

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

`precedent status --json` prints the same data as JSON ([schema](json.md)).

## impact

`precedent impact` compares your working tree with the commit where the branch left main (so uncommitted edits count). On main, run it before committing or pushing; after that, use `precedent impact <N>`.

It prints two lists, repeating the decision numbers at the top and bottom so truncated output still shows every number (the first label reads `Added:` when every decision in it is new):

1. Every place citing a decision your branch changed, added, or removed, plus any open beads citing it under `open work`.
2. Decisions cited by other files your branch changed (code and test files count whole; rules and accepted RFCs count by changed lines).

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

Files treated as changed whenever they cite a decision:

- files transformed by a git filter (such as Git LFS)
- files in a submodule or nested git repo
- a rules file or RFC under a symlinked folder
- a symlink through a linked folder, to another symlink, to an untracked file, or outside the repo

`precedent impact 1` (or `precedent impact §1`) lists every place and open bead citing decision 1, without needing git:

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

When a beads database is present, `impact` and `impact <N>` list open beads that cite the decision in their title, description, design, or acceptance criteria under `open work` (in id order). File counts exclude beads; when only beads cite a changed decision, the summary says it is cited in no file yet.

- Lookup order: `.beads` beside `precedent.toml`, then the repo root, then the main checkout root for a worktree (without git, only beside `precedent.toml`). Folders without a database are skipped. A manually moved worktree needs `git worktree repair` first.
- Because beads are local and often untracked, `impact` can differ between machines or CI. `check` never reads beads.
- If `bd` is missing, fails, times out after 10 seconds, returns invalid output, or the beads folder is redirected, linked, or unsafe to read, `impact` prints `Open work wasn't read: <reason>`, prints the rest, and exits with 0.
- Pressing Ctrl-C while `bd` runs can leave two `0700` `precedent-bd-*` folders in your temp directory.

## coverage

`precedent coverage` lists decisions with no citing test. To mark a decision as deliberately untested, start a line in its entry with `**No test:** <reason>`.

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

`precedent entries` lists decisions in file order with their bold choice, if present. It reads only `precedent.toml` and the decisions file, without running `check`.

```console
$ precedent entries
§1: Loan length: 21 days
§2: Renewals: one
§3: Opening hours
§4: Reminders: two days before the due date

4 decisions in DECISIONS.md.
```

`precedent entries --json` outputs each entry's metadata, line range, and text ([schema](json.md)).

## skill install

`precedent skill install` copies the bundled skill to `~/.claude/skills/precedent` for Claude Code (then type `/precedent`). Re-run it after upgrading `precedent`. It never overwrites edited files and names any extra files in that folder without touching them.

For other agents, use `npx skills add dariye/precedent` ([details](setup.md#skill-for-other-agents)). To commit a copy inside a repo, put it in a hidden folder such as `.claude/skills/precedent` and add it to `ignore` if `code` covers it.

## Exit codes

| Command | 0 | 1 | 2 |
| --- | --- | --- | --- |
| `precedent` | setup finished, or cancelled (`n` / EOF) | setup finished, and requested beads failed or `bd` not on `PATH` after `brew` | write error, repo/skill changed while waiting, three invalid answers, skill install failed, or no terminal / already set up / not at repo root |
| `check` | pass | fail | couldn't run |
| `status`, `impact`, `coverage`, `entries` | ran | unused | couldn't run |
| `init` | finished (including default beads failing or `bd` missing) | `bd` failed with `--tracker beads` or `--beads` | couldn't run or couldn't write |
| `skill install` | installed and current | unused | stopped without installing |

Ctrl-C during `precedent` prompts or `brew` terminates by signal (130 in a shell).

`status`, `impact`, `coverage`, and `entries` never fail on findings. When `check` would report errors, `status`, `impact`, and `coverage` say how many and warn that their output may be incomplete. `entries` does not run `check`.
