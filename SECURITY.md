# Security

## Report a problem

Report it privately: on the repo's Security tab, choose "Report a vulnerability". Please don't open a public issue for it.

Fixes go into the latest release.

## What precedent runs

The command reads your files and prints. `init` and `skill install` also write files. It doesn't use the network itself. It runs two other programs:

- `git`, set so that a repo's own git settings can't run a program or fetch anything.
- `bd`, only for `precedent init --beads`.

The skill holds no scripts and never tells an agent to fetch one and run it.
