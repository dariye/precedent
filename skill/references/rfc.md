# rfc: draft one, or accept one

Write the files as `references/formats.md` shows. The four things that always go to the user are listed in `SKILL.md`.

## rfc <idea>

1. Read the whole rules file and decisions file.
2. Write `NNNN-title.md` in the RFC folder, numbered one above the highest `rfcs[].number` (the first is 0001), with status Draft. Add its row to `README.md` there, and create that file with the first RFC (`references/formats.md`).
3. Under **How it fits**, say which: it fits the rules, it adds a rule, or it contradicts one. Name the rules and decisions. For a contradiction, say what would have to change and why the earlier decision no longer holds.
4. Stop. A draft isn't built, and you don't accept it in this session.

## rfc accept <number>

This gate keeps an RFC from overriding a decision without anyone noticing.

1. Stop if this session drafted the RFC. If you can't tell, ask.
2. Read it against today's rules and decisions, and classify it again.
3. If it contradicts a decision, that decision is rewritten in place in the same change, along with every rule that relied on it. If it adds a rule, the rule and its decision are written in the same change. If it fits the rules, name the existing decision it rests on. Each question the RFC leaves open becomes a `**Proposed**` line in the rules, or gets its own decision.
4. Each decision needs a yes to one restated line, from the user or someone they asked to decide. For an RFC that touches one of the four things that go to the user, neither a guide's yes nor an asked agent's is enough. If one is missing, stop and change nothing. Name the decision and the edit that would unblock it.
5. Set Status and Decision in the RFC and its index row. When the guide or an agent the user asked to decide accepted it, the Status says which: `Accepted 2026-03-12 by the guide`, or `Accepted 2026-03-12 by an agent the user asked to decide`. Run `precedent impact N` for each decision rewritten and read every place it lists, leaving the RFC's own text as it was. Then run `precedent check`.

The rules must make sense without the RFC, which stays as history. Refusing or withdrawing one needs the user's yes too: set it to Refused in the RFC and its index row, and say why.
