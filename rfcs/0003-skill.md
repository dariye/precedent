# RFC 0003: The skill and skill install

- **Status**: Draft
- **Decision**: extends §7 and §17

The skill holds the judgement and the CLI holds the facts (§7). It replaces the `storyboard` skill, so it has to cover what that one does. The rules don't yet say where it is installed or what it drops.

## Proposal

1. **Where it goes.** `skill install` writes to `.claude/skills/precedent` in the user's home folder. `--project` writes to the same path in the repo instead, and `--dir <folder>` to any other place, for agents that look elsewhere.
2. **Updating.** The files are bundled in the binary and carry its version. Installing again replaces files that are unchanged since an earlier install. If someone edited one, it stops, names the file and changes nothing, unless `--force` is given.
3. **What it covers.** Interviewing for a new product, settling one decision, writing an RFC, accepting one, reviewing the rules against each other with a fresh reader, comparing code with the rules, handing over to a builder, and the loop that repeats until the product is ready to build.
4. **What it drops.** The second file format, because §6 refused supporting two. The scripts, because the CLI gives the facts. The command that shortens old decision files, because it was a one-time change of format.
5. **How it reads the repo.** It starts from `precedent status --json`, runs `coverage` and `impact` in reviews, and never counts anything the CLI already reports.
6. **Who settles.** The skill never writes a decision the user hasn't confirmed in one restated line, and never accepts an RFC in the same session that drafted it.

## Tests that lock it

- Installing twice changes nothing the second time, an edited file is kept, and `--force` replaces it.
- Every command and JSON field the skill names exists in the CLI.
