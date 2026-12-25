# RFC 0004: impact, starting from the code

- **Status**: Accepted 2026-12-25, by the user
- **Decision**: §11
- **Built**: 2026-12-25, all of it

**How it fits:** it adds to §11 and contradicts nothing. §11 starts from a decision that changed and lists what cites it. This starts from the code that changed and lists what it cites. It still never blocks.

## Why

Most drift goes one way: the code changes and the decision doesn't. `check` can't see that, because every citation still points somewhere, and `impact` can't either, because no decision changed.

We tested it. An agent that had never seen precedent made 28 realistic mistakes in copies of two real projects:

| | Mistakes |
| --- | --- |
| `check` failed | 2 |
| `impact` listed the decision that was broken | 4 |
| neither, but a changed file or a changed rule cites that decision | 16 |
| neither, and nothing that changed cites it | 6 |

So this would point at 22 of the 28 instead of 6. The 16 are counted by a script, not by a built version.

## Proposal

1. **What it adds.** With no number, `impact` prints a second part after the first: each decision cited by what the branch changed, with where. It compares the same two things as today, the working tree and the commit where the branch left main, so work not committed yet and new files count.
2. **Code and tests go by file.** When a code or test file changed, every decision cited anywhere in it is listed. Refused: only citations near the changed lines. That makes the list about half as long, and misses 5 of the 16.
3. **Records go by line.** The rules file, accepted RFCs and their index rows cite too many decisions for the whole file to help, so only their changed lines count. The decisions file isn't read for this part, because the first part covers it.
4. **No decision twice.** One listed in the first part, as changed, added or gone, isn't listed again. Its places are already there.
5. **What it prints.** The decision's number, title and choice, so a reader can often judge without opening the file, then the files or lines. A file has no line number, because the whole file is meant:

   ```
   This branch changed places that cite these decisions, and the decisions stayed as they were:

   §1: Loan length: 21 days
     code
       src/loans.py
     tests
       tests/test_loans.py
   §4: Reminders: two days before the due date
     records
       PRODUCT.md:9

   2 decisions to reread. Check that each change still does what they say.
   ```

6. **It never says something is wrong.** It says what to reread. It gives no finding, and `impact` still exits with 0 when it ran.
7. **When there is nothing.** One line: `Nothing this branch changed cites a decision.` It doesn't mean nothing drifted, because a changed file may cite nothing.
8. **The skill.** A builder rereads the listed decisions before handing over, and a reviewer compares each with the change. That comparison is where a mistake is caught, so without it the list does nothing.

No new flag, no new command, and `impact 7` stays as it is.

## What it costs

A longer list. In the last 47 merged branches of one project, the middle branch would list 4 decisions, and the longest 12. In a project with much bigger branches (6 of them, the middle one changing 28 code files), the middle branch would list 18 and the longest 33. These count the decisions from point 4 too, so the real lists are somewhat shorter.

## What it can't see

- A changed file that cites no decision, or the wrong one: 6 of the 28 mistakes. The skill already asks for a citation where a decision shapes the code.
- A deleted file, or a citation the branch removed. When the last test citing a decision goes, `coverage` lists the decision as a gap.
- Text in a folder `precedent.toml` doesn't list.

## What stays refused

- Failing or warning. A changed file that cites a decision is normal, so it would stop nearly every branch.
- Listing changed files that cite nothing. Most of them rightly don't.
- A separate command or a flag. Both lists answer one question, what to reread before merging, and people forget a second command.
- Judging whether the code still follows the decision. That needs a model (§7).

## Tests that lock it

- A code file changed away from a cited line, with no decision changed: the decision is listed with that file.
- The same for a test file, a new file git doesn't track yet, and a change that isn't committed.
- A changed line in the rules file lists what that line cites, and nothing cited elsewhere in the file.
- The same for an accepted RFC. A draft RFC lists nothing.
- A decision that changed, in a file that also changed, is listed once, in the first part.
- An unchanged file that cites a decision isn't listed, nor is an ignored one.
- A branch that changes only files that cite nothing prints the one line, and exits with 0.
