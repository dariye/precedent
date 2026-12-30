# Security

## Report a problem

Report it privately: on the repo's Security tab, choose "Report a vulnerability". Please don't open a public issue for it.

Fixes go into the latest release.

## What precedent runs

The command reads your files and prints. `init`, guided setup and `skill install` also write files. It doesn't use the network itself. It runs four other programs:

- `git`, set so that a repo's own git settings can't run a program or fetch anything.
- `bd`, for `precedent init`, guided setup and `precedent impact`.
- `/bin/kill`, to stop `bd` when it takes too long or after Ctrl-C.
- `brew`, as `brew install beads`, only in guided setup in a terminal, after a yes to its own question.

The skill holds no scripts and never tells an agent to fetch one and run it.
