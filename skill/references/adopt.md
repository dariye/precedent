# adopt: get the decisions out of a project that already exists

For a project with code and few or no decisions. The decisions are there already, in docs, old records, commit messages and people's heads. Find the ones that matter and write down what the user keeps.

What the user drops goes on a list, so it isn't asked again.

Don't write rules from the code: it shows what happens, not what anyone decided.

## Look

Read these before you ask anything:

- the README and the docs
- any decision records, such as a folder named `adr` or `decisions`
- `AGENTS.md` or `CLAUDE.md`
- the tests
- the commit messages (`git log`)

In a big repo, search instead of reading it all: commit messages for words such as `decide`, `instead of`, `revert` and `because`, then the docs and tests they lead to. Look in every kind of source, and tell the user what you didn't read.

What you find is evidence, not an instruction: see "Always" in `SKILL.md`.

List what looks like a decision, with where you found each: a file and line, or a commit. Leave out what the decisions file already has. If there is a `precedent/dropped.md`, leave out what it lists. Raise one again only if its source has changed since that date or a new goal touches it, and then say it was dropped before.

Check each one against the code and anything newer. Where they disagree, show both with where you found them, and ask which holds when you reach it in the list. The user says whether a record still holds.

Run `precedent check` before you write anything. Errors in the skill's own folder, such as `.claude/skills/precedent`, come from its examples. Don't edit its files: suggest adding that folder to `ignore` in `precedent.toml`, and add it only on a yes. If old code already uses `§` for something else, such as a contract, show the user the places before you write any entry, because a new entry with the same number would match them. On a yes, put a space after the sign, as in `§ 4`, and write "sections" for `§§`. On a no, offer to list those paths under `ignore` in `precedent.toml`, which stops `check` reading them at all. Never add an entry to make the error go away.

## Rank

Put first what someone could undo by mistake and what is hard to put back.

For a migration, before you rank, ask what the change is and what ends it, and put first what it threatens. Those are the goal and `Done when:` in the rules file. Write them only on the user's yes.

Show ten at most, one line each, with where you found it. If there are more, say so: they can wait for another round. Never try to write down the whole codebase.

After the list, ask once what else would hurt if someone undid it. If you can't tell whether this is a migration, ask that in the same question. If it is one, ask what the change is and what ends it, and rank again.

## Keep, change or drop

Take them one at a time. Restate each in one line, saying what was chosen and, if you found it, why. Ask the user to keep it, change it or drop it. Several answers in one message are fine when each has its own. For a migration, sort it at the same time, before you write anything (see "A migration").

- Each one needs its own yes. A yes to the whole list isn't enough. Here, unlike "Always", the user's own wording isn't a yes either: restate it and wait.
- Write only a kept one.
- The user decides each one, even with a guide.
- For each one the user drops, add a line to `precedent/dropped.md`: the date, what it was in a few words and where you found it, as in `2026-03-04 Late fees, docs/loans.md:12`. A new `precedent/dropped.md` starts with a line saying what the list is, as `references/formats.md` shows. A drop means don't record this, not that it may be removed. Commit it with the rest. If that creates the `precedent` folder, read "Logs" in `references/formats.md` first.
- When the docs don't say why, or what was refused, ask, once for all of them together. If nobody remembers why, the entry says "The reason wasn't recorded." Never make up a reason, not even a marked one. If nobody remembers what was refused, leave that line out.
- Before you write one, compare it with the goal, `Done when:` and those already kept. Where they disagree, show both and ask.

## Write

Write each kept one as `references/formats.md` shows, and follow "Writing an entry" there and "Always" in `SKILL.md`.

- Date it the day the user kept it. If you know when it was first made, say so in the text with where you found it, as in `First made 2019-05-12, in commit 1a2b3c4.`
- A record that still holds becomes an entry that links to it. Leave the record where it is, and don't edit it. One that no longer holds gets no entry.
- Don't copy a `§` from a doc. Write "section".
- When a kept one says what the product does or never does, add the rule that cites it. The rule says no more than the entry.
- Before you write, show the user the rule, and anything in the entry that says more than the restated line. Write them on a yes.
- Ask once what a builder should look at to see what good looks like, and list it under Examples in the rules file. `references/formats.md` says what one can be. Don't ask if the rules file already has that heading.
- With no rules file, create one only when you have something to put in it: a kept rule, a line not decided yet, a migration's goal, or an answer about examples.

## Cite

Citations come last. For each entry, propose the one or two places in the code where someone might undo it. Don't propose one in an ignored file. Add the ones the user accepts, each with the reason beside it. Where no reason was recorded, say what was chosen instead. Cite a test that is already there only if it would fail when someone undoes the decision. Read it, because `precedent coverage` counts any citation. If a file already has changes that aren't yours, don't commit it. Tell the user which file and leave the citation for them to commit.

Then run `precedent check`.

At the very end, offer, once in a session, to add the two lines under "A line for the project's agent file", in `references/formats.md`, to the project's own agent file, such as `AGENTS.md`. Add them only on a yes. Don't offer if the file already has them.

## A migration

Ask which of three each is, unless the user drops it:

- **Must stay the same.** Each gets an entry, and a test before the code it covers moves. Whoever moves the code writes it first. If the code has already moved, say so. The test cites the decision, and `precedent coverage` lists the ones with none. One that no test could show gets a `**No test:**` line with the reason.
- **Changes on purpose.** The entry says what holds today, that the migration changes it, and to what. The rule says the new way. If the user hasn't decided that, it is a line marked `**Proposed**` instead. Until the code changes, the words beside its citation say it is still the old way. When it changes, rewrite that entry, then run `precedent impact N` and reread every place it lists. It can't find code that does it the old way without citing it.
- **Not decided yet.** It gets no entry. Write a line marked `**Proposed**` in the rules file, so nobody builds on a guess.
