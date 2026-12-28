# decide: settle one decision

Write the entry as `references/formats.md` shows. With beads means the repo has a `.beads` folder (`references/setup.md` says how to add beads).

1. An entry holds what was chosen, what was refused and why. Skip what the user already said. Step 2 says whether you write before you ask for the rest, one question at a time.
2. When the user states a decision and asks for it to be written down, that is the yes: write it in their words, show the entry, then ask only for what is missing, such as the reason. Never fill in a reason. `references/formats.md` says how one the user gave is written. When the choice was your idea, you had to guess what they meant, or it changes or contradicts an earlier decision, or they didn't ask for it to be written, restate it in one line, name any decision it changes or contradicts, and write only on a yes. When asked to decide in their place, settle it, with your own reason, and mark the entry `by an agent the user asked to decide`. Before a goal counts as reached, show the user these (`references/guide.md`).
3. Write the entry (`references/formats.md`). Cite it on each rule it supports and remove that rule's `**Proposed**`. If no test could show it, add a `**No test:**` line with the reason.
4. With beads: use the question's bead, or make one with `bd create "<question>" --type decision`. Put the options and reasons on it, close it once decided, and name its id in the entry.
5. If it changes an earlier decision, rewrite that entry instead of adding one (see "Always" in `SKILL.md`). If it contradicts a rule or decision, say which before you write, once. Then do what the user says.
6. Where there is code, propose the one or two places in the code where someone might undo it, and a test that is already there if it would fail when they do. Add only what the user accepts, each with its reason, as "Cite" in `references/adopt.md` says. When the guide decided it, don't wait for that: go on, and propose the places when the user looks through the guide's entries.
7. Run `precedent check`.
