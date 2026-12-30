# Thinking in precedent

Say your town library lends books for 21 days. A borrower asks for four weeks, and you want to change the limit to 28 days. Here is how that change works with precedent.

- **Decisions** live in `DECISIONS.md`: numbered entries saying what you chose and why.
- **Rules** live in `PRODUCT.md`: what the product does now.
- **Citations** link both to your code: write `§1` beside the rule, code or test that relies on decision 1.
- **The skill** walks your agent through these steps. You can also name a **guide** (a person or a model) to settle smaller choices until a goal is reached.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/think-dark.svg">
  <img src="../assets/think-light.svg" alt="Decision loop: check if already decided, update the decision and run impact if it changed, or write a new decision if it matters, then build and cite it.">
</picture>

1. **Check what was decided.** Look in `PRODUCT.md` and `DECISIONS.md`, or ask your agent about loan length. You find `## 1. Loan length: **21 days**`, chosen because two weeks was too short.
2. **See if the reason still holds.** If it does, keep 21 days. Here, longer books need four weeks, so you decide to change it.
3. **Rewrite entry 1 in place.** Change `DECISIONS.md` to `**28 days**` with today's date and the new reason. Don't add a second entry. With the skill, the agent restates the change and writes it once you say yes. Only you can reverse a decision you made.
4. **Find what relies on it.** Run `precedent impact`. It lists `src/loans.py:1`, `tests/test_loans.py:5`, `PRODUCT.md:3` and any open beads citing `§1`.
5. **Update the code, tests and rules.** Change `LOAN_DAYS` to 28, update the test and update `PRODUCT.md`, keeping `§1` beside each.
6. **Check before you merge.** Run `precedent check` for broken citations, `precedent coverage` for untested decisions and `precedent impact` for other decisions your changed files cite.

When a new choice comes up, ask whether someone would care which way it goes: what people see or can do, what gets stored or a public interface. If yes, decide first; if no, just build. Where no decision applies, follow the examples in `PRODUCT.md`; rules and decisions always win over examples.
