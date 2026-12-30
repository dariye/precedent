# setup: the command, the files and beads

## The command

If precedent isn't installed, stop and tell the user how to get it: `cargo install precedent --locked`, `brew install dariye/tap/precedent`, or another way at https://github.com/dariye/precedent#install. The packages named `precedent` on npm and PyPI are something else.

If the version isn't the one `SKILL.md` names, tell the user to update the older one: precedent itself, or the skill, with `precedent skill install` or the way they installed it. If the skill is the newer one and no newer precedent is out yet, say so and go on.

Don't install or update precedent or its skill yourself. Tell the user the command.

## No `precedent.toml`

If neither this folder nor one above it has a `precedent.toml`, offer to run `precedent init` at the top of the repo, after `git init` if there is no repo. Never run plain `precedent` with no command: in a terminal it asks a person questions and waits. `precedent init` writes `precedent.toml`, a `DECISIONS.md` holding only a header if there is none, and a pre-commit hook that runs `precedent check`, and when `bd` is installed it also sets up beads in `.beads` (kept out of git); `precedent init --tracker none` leaves beads out. With `precedent init --ci` it also writes a GitHub Actions workflow that runs the check, and without `--ci` it writes none. It never replaces a file. Tell the user what it will write, beads and the hook included. Say that the hook runs on every commit, and that deleting the block marked `precedent` in it undoes it. Run `precedent init` only on a yes. Use `precedent init --tracker none` when they don't want beads. Read what it prints.

If `check` finds errors in the skill's own folder, suggest adding that folder to `ignore`, and add it only on a yes. They come from the skill's examples, so don't edit its files.

## What the other commands give

`precedent status --json` gives the facts.

Fields used from it: `paths.rules`, `paths.decisions`, `paths.rfcs`, `paths.code`, `paths.tests`, `decisions`, `rfcs[].number`, `rfcs[].title`, `rfcs[].status`, `rfcs[].decisions`, `rfcs[].built`, `accepted_not_built`, `check.errors`, `check.warnings`.

`precedent check --strict` fails on warnings too.

Beads is optional, used where there is a `.beads` folder. On a first setup `precedent init` adds it when `bd` is installed, and `precedent init --tracker beads` adds it later. If `bd` is missing, that prints how to get it: offer to run the install command, then run `precedent init --tracker beads`.

When work rests on a decision, its bead says `§7`. Work that rests on none says nothing.

When a decision changes, `precedent impact` lists the open beads that cite it under `open work`. When `impact` says open work wasn't read because `the beads are kept somewhere else`, `there is a link in the beads folder` or `the beads folder can't be read safely`, tell the user that reason and ask before running `bd list`. When it says `bd isn't installed` or `bd couldn't be run`, tell the user that open work wasn't read, and offer to run `brew install beads` (see https://github.com/gastownhall/beads) only when `bd` isn't installed. When `bd` was busy, failed or printed something else than a list, search without asking: `bd list --limit 0 --json | grep -E '"(id|title)"|§' | grep -B2 §` prints the id, the title and each field that has a `§` in it, for every open bead. `§§2-4` cites 3 too. A bead that cites nothing isn't found, so look for the subject as well. For those that no longer hold, propose new words or closing them, and wait for a yes.
