# next: no job named

Say in a few lines where things stand: decisions, RFCs, open questions, what `precedent check` finds, and the last review and comparison (the last line of `precedent/review.log` and `precedent/continuity.log`). Write nothing. Suggest one next job, the first that applies:

1. `precedent check` finds errors: fix them. Errors in the skill's own folder, such as `.claude/skills/precedent`, come from its examples: suggest adding that folder to `ignore` in `precedent.toml`, and add it only on a yes. If the only errors are citations with no entry behind them, ask what they refer to first.
2. Code, no decisions and no `precedent/dropped.md`: `adopt`. Go by `decisions`, and `paths.code` or code you can see. If the user has nothing to keep, go on down.
3. Open questions: `decide`. A guide skips those marked `for the user`.
4. No code and no rules file: `product`.
5. A draft RFC: `rfc accept`, in a session that didn't draft it.
6. The rules file names a goal: `review` if none that found nothing serious still counts (`references/review.md`), then `handoff` if there is no `precedent/README.md`.
7. The goal is reached or near, there is no `**Guide:**` line, and entries or accepted RFCs `by an agent the user asked to decide` aren't `kept by the user`, or an entry holds `An agent added the reason:` or `An agent added the detail:`: show the user those (`references/guide.md`).
8. An entry of the user's with no reason of theirs: `decide`. Ask once in a session, in one question, for what is missing. A reason marked `An agent added the reason:` isn't theirs. An entry that says "The reason wasn't recorded." counts as answered.
9. Otherwise say nothing is waiting, and that `continuity` compares the code with the rules.

An open question is a line of the rules file marked `**Proposed**` (the sentence that explains the mark isn't one) or, with beads, an open decision bead: `bd list --type decision --limit 0`.
