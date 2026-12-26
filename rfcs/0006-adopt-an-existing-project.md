# RFC 0006: precedent in a project that already exists

- **Status**: Accepted 2026-12-26, by the user
- **Decision**: §24
- **Built**: 2026-12-26, the skill's `adopt` job. It was tried once, on a copy of a large, old project, before it kept a list of dropped ones.

**How it fits:** it adds a rule. §24 says the skill does the eight jobs the old skill did, and this is a ninth, so accepting it rewrites §24 and the rules that rely on it. The earlier choice still holds for the eight: this one is new, for projects the old skill never served. Nothing changes in the command-line tool. It keeps to §25: the code says how things work now, and a decision says what was chosen and why.

## Why

The user, 2026-12-26: "greenfield is easy but existing projects could use precedent especially for larger migrations that need decisions visible".

A new project starts with an interview. An existing one already holds its decisions, in docs, decision records, commit messages and people's heads, and nothing in the skill says how to get them out. `init` sets up the files and leaves an empty `DECISIONS.md`. In a migration this costs the most: what was decided years ago looks like clutter, and an agent moving the code tidies it away.

## Proposal

1. **A job called `adopt`.** It runs in a project with code and few or no decisions. `init` stays as it is.
2. **It looks before it asks.** It reads the README, the docs, any decision records, `AGENTS.md` or `CLAUDE.md`, the tests and the commit messages. It lists what looks like a decision, with where it found each.
3. **The ones that hurt most come first.** It ranks by what someone could undo by mistake and what is hard to put back, and shows ten at most. More can wait for another round. It never tries to write down the whole codebase.
4. **The user keeps, changes or drops each.** Only a kept one is written. If nobody remembers why, the entry says "The reason wasn't recorded." It never makes one up.
5. **Decision records stay where they are.** One that still holds becomes an entry that links to it.
6. **Citations come last and few.** For each entry it proposes the one or two places in the code where someone might undo it.
7. **For a migration, it sorts them into three.**
   - **Must stay the same:** each gets an entry, and a test before the code moves. `precedent coverage` lists the ones without.
   - **Changes on purpose:** the entry is rewritten when it changes, and `precedent impact` then lists every place that cites it, to reread. It can't find code that does it the old way without citing it.
   - **Not decided yet:** a `**Proposed**` line in the rules, so nobody builds on a guess.
   The goal and `Done when:` say when the migration is over.

## What it costs

- One more job for people and agents to know about.
- The list is only as good as what was written down. The user may have to fill gaps from memory.
- Ten at a time is slow in a big old system. That is on purpose: a long list gets a yes without being read.

## Not in this RFC

- Writing rules from the code. That records what the code does, not what anyone decided.
- A command that searches for decisions. That needs a model (§7).
- Several repos sharing one set of decisions.
