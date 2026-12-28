# handoff: the page a builder starts from

Write it when the product is ready to build: `precedent check` passes, no question is open, and a review that still counts found nothing serious. If it isn't, say what is missing and stop, unless the user says to build anyway or `refine` reached its number of reviews. With a guide, a question marked `for the user` doesn't stop you either, but the rest still does. When anything is missing or a question is open, the page says the product isn't fully ready and what is missing, and lists any open questions.

The page lists what is under Examples in the rules file, and the design file if there is one. `- None, the user said.` is no example. With neither, leave out the part about examples and the rule about comparing.

Write `precedent/README.md` like this, with the repo's own paths. If that creates the `precedent` folder, read "Logs" in `references/formats.md` first.

```markdown
# Building from this repo

Read these in order, then build.

1. `PRODUCT.md`: the rules. Don't build from a line marked **Proposed**.
2. `DECISIONS.md`: why. Where anything disagrees, this file wins.
3. `rfcs/`: only those marked Accepted. Stop at any other. Where one disagrees with the rules or decisions, they win.

Look at these before you build, to see how it should look and sound:

- `design/desk.png`: how the desk screen looks.

Rules and decisions say what is true, and examples show how it looks and sounds. Where an example disagrees with them, follow them. An example from someone else's product shows what the user likes. Don't copy it.

Rules for the builder:

- Build only what the rules and accepted RFCs say.
- Settle how the code does something in the code. Stop for the four things that always go to the user: changing the goal, reversing a decision the user made, changing who may decide, and anything public, costly or hard to undo. Ask the user about those. A public step the project's own docs let agents do, such as a release, needn't stop you.
- Stop too for a choice the user would want a say in that nothing covers: what people see or can do, what is stored, or a public interface. Ask the guide the rules file names about that, or the user when there is none. Don't guess. The exact words of a message, and how the code is split into files, are details unless a rule names them or another program reads them. Go on with the work that doesn't depend on the answer.
- Add no decision without a yes from the user, that guide or someone the user asked to decide.
- The goal isn't reached until the user has looked at what was decided in their place: by the guide, or by an agent the user asked to decide. That takes in each line marked `An agent added the reason:` or `An agent added the detail:`.
- Cite a decision in the code only where someone might otherwise undo it by mistake, with the reason beside it. Code that cites nothing is normal.
- A test that shows a decision cites it, so `precedent coverage` can count it.
- Before you hand over, run `precedent impact`. Check every place in the first list, and compare your change with every decision in the second. The reviewer does the same.
- The change that finishes an RFC's work, or a part of it, adds or updates its `Built:` line. The reviewer checks that it is true.
- When the work is done, ask the user to compare the result with the examples. Don't say yourself that it feels right.
- Run `precedent check` before you commit.
- If the code and the rules disagree, say so and ask. Don't quietly change either.

Open questions: none.
```

Then commit the page.

Then offer, once in a session, to add the two lines under "A line for the project's agent file", in `references/formats.md`, to the project's own agent file, such as `AGENTS.md`. Add them only on a yes. Don't offer if the file already has them.
