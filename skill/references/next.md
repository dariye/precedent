# next: no job named

Say in a few lines where things stand: decisions, RFCs, open questions, what `precedent check` finds, and the last review and comparison (the last line of `precedent/review.log` and `precedent/continuity.log`). Write nothing. Suggest one next job, the first that applies:

1. `precedent check` finds errors: fix them. If the only errors are citations with no entry behind them, ask what they refer to first.
2. Code, no decisions and no `precedent/dropped.md`: `adopt`. Go by `decisions`, and `paths.code` or code you can see. If the user has nothing to keep, go on down.
3. No rules file: `product`.
4. Open questions: `decide`. A guide skips those marked `for the user`.
5. No review that found nothing serious and still counts (`references/review.md`): `review`.
6. No `precedent/README.md`: `handoff`.
7. A draft RFC: `rfc accept`, in a session that didn't draft it.
8. Otherwise: `continuity`.

An open question is a line of the rules file marked `**Proposed**` (the sentence that explains the mark isn't one) or, with beads, an open decision bead: `bd list --type decision --limit 0`.
