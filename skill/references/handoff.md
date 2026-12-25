# handoff: the page a builder starts from

Write it when the product is ready to build: `precedent check` passes, no question is open, and a review that still counts found nothing serious. If it isn't, say what is missing and stop, unless the user says to build anyway or `refine` reached its number of reviews. Then the page lists the open questions, and you say it isn't ready.

Write `precedent/README.md` like this, with the repo's own paths:

```markdown
# Building from this repo

Read these in order, then build.

1. `PRODUCT.md`: the rules. Don't build from a line marked **Proposed**.
2. `DECISIONS.md`: why. Where anything disagrees, this file wins.
3. `rfcs/`: only those marked Accepted. Stop at any other.

Rules for the builder:

- Build only what the rules and accepted RFCs say.
- If something you need isn't covered, write a draft RFC and stop. Don't guess.
- Add no decision without the user's yes.
- Cite a decision in the code only where someone might otherwise undo it by mistake, with the reason beside it. Code that cites nothing is normal.
- A test that shows a decision cites it, so `precedent coverage` can count it.
- Before you hand over, run `precedent impact`. Check every place in the first list, and compare your change with every decision in the second. The reviewer does the same.
- The change that finishes an RFC's work adds its `Built:` line.
- Run `precedent check` before you commit.
- If the code and the rules disagree, say so and ask. Don't quietly change either.

Open questions: none.
```

Then commit the page.
