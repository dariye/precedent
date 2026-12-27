# Changelog

## 0.1.1

Released 2026-12-27.

- `init` no longer takes a folder for a skill's notes because of its name, unless the name is `precedent`.
- With no code folder, `init` says when files at the top of the repo aren't listed, and that `code = ["."]` checks them.
- `skill install` no longer prints a note about other skills.
- The skill no longer looks for another skill's files to carry over.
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
