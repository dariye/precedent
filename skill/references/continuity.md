# continuity: compare the code with the rules

Change nothing in the rules, the decisions or the code. Every finding ends in a proposal.

## Steps

1. Run `precedent status --json` and `precedent coverage`.
2. On a branch, run `precedent impact`. On main, or when it finds no main, run `precedent impact N` for each decision changed since the last comparison. Read each place listed: does it still hold? Then compare each decision in the second list with what changed.
3. Read the code for what each rule names, then look for choices in the code that no rule or decision covers. Start with what changed since the last comparison (`git log --stat 1a2b3c4..HEAD`, with the commit from `precedent/continuity.log`). With no log yet, read it all, and there is no decision to run `precedent impact N` for.
4. With a design file (`DESIGN.md` in any case, at the root or in `docs`), compare it too. Report a difference a reader would notice, with the design's words and the file and line.
5. With examples listed in the rules file, ask the user to compare the result with them once the work is done. Never say yourself that it feels right. What they want changed is a finding, with a proposal like any other.

## What to report

Serious:

- code that does what a rule or decision rules out. The one exception is old code its decision says a migration still has to change, and only for the rule that changes. It still has to do what the entry says holds today. New code written the old way is serious, and so is old code left when `Done when:` is met.
- a choice the user would want a say in that no rule or decision covers, such as what people see or can do, what is stored, or a public interface. How the code does it isn't one: the code is the record of that.
- an accepted RFC whose changes never reached the rules and decisions. A point that a later decision or rule changed isn't a finding: they win, and the RFC keeps its text.

Not serious:

- a rule that nothing carries out yet, or that no test shows. If it is meant for later, propose saying so in the rule. List code a migration still has to change here, as not built yet.
- code that cites a decision with no reason beside it: ask for the reason
- a rule that cites no decision: ask what it rests on. Lines under Examples aren't rules.
- with beads, a closed decision bead recording a number the decisions file doesn't have

Point at a file and line. Each finding gets one proposal: change the code, change the rules, or settle it with `decide`. Apply nothing until the user picks. Say what you didn't read.

Report as `references/review.md` shows. Then add one line to `precedent/continuity.log` (`references/formats.md`). If that creates the `precedent` folder, read "Logs" in `references/formats.md` first.
