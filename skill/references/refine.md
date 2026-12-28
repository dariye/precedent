# refine: repeat until ready

Repeat until the product is ready to build.

Before the first review, agree with the user how many reviews to run this session. Offer five.

Each round:

1. Run `precedent status --json`. Fix what `precedent check` finds. `references/next.md` step 1 says what to do about the skill's own folder.
2. With no rules file, do `product`. Otherwise `decide` the open questions, about six a round. Don't ask a question the user put off again in this session. Don't run `rfc accept` or `continuity` here.
3. Commit what you wrote, if anything.
4. When no question is open, or the round changed several parts of the rules, do `review` and commit its log, unless a review that found nothing serious still counts.
5. Ready is all three: `precedent check` passes, no question is open, and a review that still counts found nothing serious. Then do `handoff`, commit it, say it is ready to build and stop.
6. At the agreed number of reviews, stop. Say it isn't ready and offer to hand over with the open questions listed. Reaching the number is never ready.
7. Otherwise ask one thing: continue, pause, or build now with what is open.

When every open question is one the user put off, say so and offer pause or build now.
