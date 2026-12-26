# Changelog

## 0.1.0

Released 2026-12-27.

- `check` fails when something cites a decision or RFC that doesn't exist, or a record is broken. `check --strict` fails on warnings too.
- `impact` lists what to reread when a branch changes a decision, or changes code that cites one.
- `status` shows what is in the repo, as text or JSON.
- `coverage` lists the decisions no test cites.
- Tests beside the code count: `tests` takes file name patterns such as `*_test.go`, and `init` writes them.
- `init` sets up a repo and adds `check` to its pre-commit hook. `init --beads` also sets up beads, a task tracker.
- `skill install` installs a skill for writing rules, getting decisions out of an existing project, settling decisions and reviewing RFCs, for Claude Code. `npx skills add dariye/precedent` adds it for other agents.
