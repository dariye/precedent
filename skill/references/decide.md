# decide: settle one decision

Write the entry as `references/formats.md` shows. With beads means the repo has a `.beads` folder.

1. Ask what was chosen, what was refused and why, one question at a time. Skip what the user already said.
2. Restate it in one line, in the user's words. Write only on a yes.
3. Write the entry (`references/formats.md`). Cite it on each rule it supports and remove that rule's `**Proposed**`. If no test could show it, add a `**No test:**` line with the reason.
4. With beads: use the question's bead, or make one with `bd create "<question>" --type decision`. Put the options and reasons on it, close it once decided, and name its id in the entry.
5. If it changes an earlier decision, rewrite that entry instead of adding one (see "Always" in `SKILL.md`). If it contradicts a rule or decision, say which, once. Then do what the user says.
6. Where there is code, propose the one or two places in the code where someone might undo it, and a test that is already there if it would fail when they do. Add only what the user accepts, each with its reason, as "Cite" in `references/adopt.md` says. When the guide decided it, don't wait for that: go on, and propose the places when the user looks through the guide's entries.
7. Run `precedent check`.
