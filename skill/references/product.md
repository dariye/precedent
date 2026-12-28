# product: interview for the rules

For a project that already has code and few or no decisions, offer `adopt` first, once. If the user has done it or says no, go on here.

With a rules file, read it whole and start from its open questions. Without one, start from the problem. A design file isn't interviewed: `continuity` compares the code with it.

## How to ask

- One question at a time. Where the choices are known, offer two or three and "something else". Use a question tool if you have one.
- Ask what closes a choice: "one account for each person or each household?", not "tell me about users".
- About six questions a round, then write what you have.
- Restate each answer in one line, in the user's words. On a yes, write the decision and the rule that cites it (`references/formats.md`).
- A feature isn't a rule yet. Rewrite it as one and read it back: "So the rule is: a member may renew once. Right?"
- A vague answer: offer the two likeliest and ask for one for the first version. It can change later.
- "I don't know yet", or a guess: write the rule with `**Proposed**` and don't ask again this session. With beads, open a decision bead for it and add its id.
- An answer against an earlier rule: name the rule and its decision, and ask whether to keep it or change it. Once. Then do what the user says.
- Group by topic. Suggest headings only for a new rules file, and say any will do: the problem, how it works, what it keeps, what people do with it, how it is built.
- Ask once: "What should a builder look at to see what good looks like?" It could be screens, copy, a design file or another product. List what the user names under Examples (`references/formats.md`). Don't ask if the rules file already has that heading.
- If the user only wanted the problem sharpened, stop there. That is useful on its own.

## Questions

Pick what the product needs. These are not a form to fill in.

**The problem**

- Who is the first user, and what are they doing when they reach for this?
- What do they do today instead?
- What one thing must the first version do so well that nothing else matters?
- What is left out of the first version, though people will ask for it?
- What is the first goal called, such as v0, and what can you see that tells you it is reached?
- Who is it not for?

**How it works**

- What are the parts, and what does each own?
- Where is the data, and who can reach it?
- Which outside systems does it need, and what happens when each is down?
- How often does anything periodic run, and what waits on it?
- What is public, what needs sign-in, and what does knowing a link allow?
- Which choice can't be changed later?

**Each thing it keeps** (a loan, a member)

- What does it own that nothing else may change?
- What would it never do? Ask three times.
- How is it made, changed and removed?
- What does it point to, and does it own that?
- Two with the same name: one thing, or a clash?

**Each thing people do**

- Who starts it, and what did they just do?
- The steps when it works, five at most. Where does it end?
- What goes wrong first, and what does the person see?
- What if an outside system is down or slow?
- What can be checked to show it works?

**How it is built**

- Which languages and tools, and which versions?
- What must always have a test?
- What may an agent never add, such as a dependency or a service?
- What has caused trouble before and should be kept out?
- How are things named, and what does an error say?

## Ask these unprompted

Nobody raises them alone. Ask each once for every part and every thing people do.

- Does its own output come back as input, and what keeps it out?
- What happens the first time, with no data at all?
- What happens with two where you assumed one?
- Does each value exist yet at the moment it is written?
- Does it set off something that sets it off again?
