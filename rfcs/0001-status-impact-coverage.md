# RFC 0001: status, impact and coverage

- **Status**: Draft
- **Decision**: extends §7, §11 and §12

The three commands are promised in `PRODUCT.md`, but some of what they do has no rule yet. Each point below is a proposal with the options that were weighed.

## Proposal

1. **What `impact` compares.** The working tree against the commit where the branch left main. `--base <ref>` names another base. Without it, the first of `origin/HEAD`, `origin/main` and `main` that exists is used. It reads git history through the `git` command and never fetches. If no base can be found, as in a shallow CI checkout, it stops with exit code 2 and says how to fix it. Weighed: comparing only commits, which would miss work not committed yet.
2. **What counts as changed.** An entry whose text differs once runs of white space are treated as one space, or an entry that was removed. An added entry is listed as added, with its citations. The base's own `precedent.toml` says where the decisions file was. Weighed: ignoring wording fixes, which a tool can't recognise (§11).
3. **What `impact` lists.** Every place citing the decision, grouped as code, tests, and records (the rules file, other decisions, accepted RFCs). §11 says every place and `PRODUCT.md` says code and tests, so one of them has to change. Weighed: code and tests only.
4. **Exit codes.** `status`, `impact` and `coverage` exit with 0 when they ran and 2 when they couldn't. When `check` would report errors, they say how many and that the list may be incomplete, and still exit with 0. Weighed: failing on those errors, which would make a second gate.
5. **JSON.** All three take `--json`, with a `version` number at the top that goes up when a field changes meaning or goes away. The shape is documented in `docs/json.md`. Without it they print text for people. Weighed: JSON from `status` only.
6. **CI.** The list goes in the job's log and its summary page, which the PR links to. Weighed: a PR comment, which needs a token that can write to the PR.
7. **What counts as a test.** A file under a path in `tests`. A file under both `code` and `tests` is a test. With no `tests` key, `coverage` says so and lists every decision without a `**No test:**` line as a gap. Weighed: finding test code inside source files, which differs for each language.
8. **The `**No test:**` line.** It needs a reason after it. Without one, the decision is still a gap. If a test does cite the decision, it counts as tested, and `coverage` says the line is out of date.
9. **Citation count.** `check` prints how many citations it checked, because a wrong but existing folder passes today without a sign that nothing was read.

## Tests that lock it

- A changed decision whose citing code is unchanged: `impact` lists the code and `check` reports nothing.
- A decision with a reasoned `**No test:**` line, one with an empty line, one with neither, and one a test cites.
- A repo with no base to compare with exits with 2.
