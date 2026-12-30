# Formats

The examples are from a made-up library. Each fence names the file its example goes in. Use the repo's own paths, from `precedent status --json`.

## Writing an entry

`N` is a decision's number.

- Once "Always" in `SKILL.md` lets you write it, write what the user stated, then ask for what is missing, such as the reason or the refused options, and add it. Unless you are deciding for the user, the reason is theirs: one they gave, in their words, with nothing added; one you found in a doc, a commit or an RFC, showed them and they kept; or one you suggested that they saw and said yes to. With none of these, they have given no reason (`references/adopt.md` and `references/decide.md` say what to write when nobody remembers why): one they haven't seen never goes in as theirs. You may add your own, only after the mark `An agent added the reason:`, and never in place of asking. Their reason still counts as missing until they give one. Mark a detail you add to their entry `An agent added the detail:`. When asked to decide in their place, write your own reason and refused options.
- An option nobody chose isn't refused until the user says so, even one you suggested and they passed over. One in the line they said yes to, as with an RFC, counts as said. When asked to decide in their place, and as the guide, the refused options are yours. Otherwise record no refused option.
- A new decision takes the number one above the highest heading, or above a higher one that was removed: git shows it. Don't count the entries, reuse a number or renumber.
- A decision says what was chosen and why. Leave out how it's built: the code is the record of that.
- Write it plain and direct: what was chosen, why, and what was refused, each said once. Leave out reassurance, slogans, praise, and a reason that only repeats the choice. Keep the user's own words where they gave them; this applies to what you write yourself. For example, write "21 days, because two weeks was too short to finish a book", not "21 days, because it is the right loan length for our members". When a decision changes, replace the sentences that no longer hold instead of adding one that corrects them.
- A wording fix, or a detail of an existing decision, isn't a new entry. Fix the text and cite that decision.
- After rewriting a section, read the whole section again. Old sentences survive.
- Put the reason beside each citation in code, and ask for it where it is missing.

## precedent.toml

`precedent init` writes this file with a commented line for each thing it didn't find. Remove the `#` in the change that creates the file or folder.

```toml precedent.toml
rules = "PRODUCT.md"
decisions = "DECISIONS.md"
rfcs = "rfcs"
```

Code and tests take a list, such as `code = ["src"]` and `tests = ["tests"]`. When tests sit beside the code, `tests` can hold a file name pattern, such as `"*_test.go"`. A listed path has to exist, and a pattern has to match a file.

## A line for the project's agent file

Some agents never load a skill. These two lines carry the rule for edits to them. Use the repo's own decisions file name, and leave the rest as it is, with one exception. `precedent check` reads `§7` as a citation even in this file, so if a folder it scans holds the file, use a number the decisions file has in place of 7, both times. Run `precedent check` after adding them.

```markdown AGENTS.md
- Before you change a file, search it and the tests that cover it for `§`, even if you won't run them. `§7` is the entry headed `## 7.` in `DECISIONS.md`. Search the whole file for that heading and read the entry first: a long file gets cut short when you print it. If your change would undo it, leave the change out and say which entry.
- If a test that cites a decision fails, read the entry before you touch the test.
```

## The rules file

The `**Guide:**` line below is written only after the user's yes, with the name they gave. An agent only asked to decide leaves it out, and marks each entry it decides `by an agent the user asked to decide`.

```markdown PRODUCT.md
# Library

_The rules for the town library's loans. A line marked **Proposed** isn't a rule yet, and nobody builds from it._

## Premise

- **Goal:** v0, lending and returning books at one desk.
- **Done when:** a member can borrow and return a book without staff writing anything down.
- **Guide:** the lead agent, until v0 is reached. Named by the user on 2026-03-04.

## Loans

- A loan lasts 21 days (§1).
- A member may renew a loan once, unless someone is waiting for the book (§2).
- A member gets a reminder two days before a book is due (§4).
- A member can reserve a book. **Proposed**: for how many days?
- A member hears by text when a reserved book is in. **Proposed** (lib-4f2)

## Opening

- The council sets the opening hours (§3).

## Examples

- `design/desk.png`: how the desk screen looks.
- `letters/overdue.md`: how the library writes to a member.
```

- A new rules file starts with the sentence that explains `**Proposed**`.
- To cite several decisions, write `§1, §2 and §4`, or `§§1, 2 and 4`. `§4-6` means 4, 5 and 6. A list right after an RFC number is the RFC's own sections.
- Write what is true: "A member may renew a loan once", not "members can renew". Text that isn't a rule goes under Premise, for the goal, or a Context heading.
- Write a rule as plainly as an entry: each point once, without reassurance, slogans or praise.
- Write a mechanism once, here. A decision points at it.
- An open question is a rule with `**Proposed**` in it. Say what is undecided, and never use a decision number that doesn't exist yet. With beads, add the bead's id. The explaining sentence isn't an open question.
- Once it is settled, the mark goes and the new decision is cited.
- Examples are what a builder looks at to see what good looks like, such as screens, copy, a design file or another product: a path or a link to each, and what it shows. Only point to them: never copy one into the repo. If one has no path or link, ask where it is kept. They aren't rules.
- If the user says there are none, list only `- None, the user said.`, so nobody asks again. Before anyone has asked, there is no heading.
- The premise names the current goal and what shows it is reached. For the next goal, rewrite both in place, and don't list later ones. Only the user changes them.

## The decisions file

```markdown DECISIONS.md
# Decisions

Write one entry for each decision, as `## 1. Title: **choice**`, with the date under it.

## 1. Loan length: **21 days**

Decided 2026-03-04. Most members need more than two weeks to finish a book.
**Refused:** 14 days, and no limit.

## 2. Renewals: **one, unless someone is waiting**

Decided 2026-03-04 by an agent the user asked to decide. A waiting member comes first.
**Refused:** renewing without limit, which lets one member keep a book all year.
**Tear out if** reserving is dropped.

## 3. Opening hours: **set by the council**

Decided 2026-03-05. The council pays the staff.
**Refused:** hours chosen by the library.
**No test:** it is a notice on the door, so there is nothing to run.

## 4. Reminders: **two days before the due date**

Decided 2026-03-12. Time to renew, or to bring the book back.
**Refused:** a reminder on the day itself, which is too late to act on.

## 5. Overdue books: **one letter, then a call**

Decided 2026-03-12. An agent added the reason: a second letter is often missed.
```

- `precedent init` writes the header above. Keep its file and add entries below.
- The heading is `## 7. Title: **choice**`. The choice is the bold text. The entry needs a date, as `YYYY-MM-DD`.
- Keep it to the outcome, the reason and what was refused. Longer reasoning goes on the bead or in the RFC. With beads, add the bead's id, as in `Reasoning: lib-4f2.`
- Entry 5 is the user's, and they gave no reason. Once they keep the one an agent added, write `An agent added the reason, kept by the user 2026-03-20:`. A kept detail reads `An agent added the detail, kept by the user 2026-03-20:`.
- `**Tear out if**` is optional: what would show the decision wrong.
- `**No test:**` goes at the start of a line, with the reason, for a decision no test could show.

## An RFC

A file named `NNNN-title.md`, directly in the RFC folder. An accepted one:

```markdown rfcs/0001-reminders.md
# RFC 0001: Reminders

- **Status**: Accepted 2026-03-12
- **Decision**: §4
- **Built**: 2026-03-20

**How it fits:** it adds a rule. No rule said anything about reminding members.

## Proposal

A member gets a reminder two days before a book is due.

## What stays refused

Late fees.

## Tests that lock it

- A book lent on 2026-03-01 gets its reminder on 2026-03-20.
```

A draft:

```markdown rfcs/0002-renewing-online.md
# RFC 0002: Renewing online

- **Status**: Draft

**How it fits:** it contradicts §2, which allows one renewal. Renewing from home costs the library nothing, so §2 would allow two. A waiting member would still come first.

## Proposal

A member may renew a loan twice on the library's site.
```

- The list at the top holds only Status, Decision and Built. Every `§N` in it is read as a decision the RFC became, so name other decisions in the text.
- Status is Draft, Accepted or Refused. A withdrawn RFC is Refused, with the reason. When the guide or an agent the user asked to decide accepted it, the Status says which.
- Add Decision when it is accepted. Add or update `Built:` in the change that finishes the work or a part of it, with the date and what shipped.

## The RFC index

```markdown rfcs/README.md
# RFCs

| RFC | Title | Status | Decision |
| --- | --- | --- | --- |
| [0001](0001-reminders.md) | Reminders | Accepted | §4 |
| [0002](0002-renewing-online.md) | Renewing online | Draft | |
```

## Logs

When a job creates the `precedent` folder and `code` lists `"."`, suggest adding `precedent` to `ignore`, and add it only on a yes. Otherwise the review log and the hand-over page count as code from then on.

One line for each review or comparison: the date, the commit it read, how many findings and how many serious.

```text precedent/review.log
2026-03-12 1a2b3c4 2 findings, 1 serious
```

```text precedent/continuity.log
2026-03-20 5d6e7f8 2 findings, 0 serious
```

What `adopt` was told to drop, one line each under a first line that says what the list is:

```text precedent/dropped.md
Not decisions: nothing here can be cited. A drop means don't record this, not that it may be removed.
2026-03-04 Late fees, docs/loans.md:12
```
