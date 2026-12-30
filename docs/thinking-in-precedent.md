# Thinking in precedent

Say your town library lends books for 21 days, and a borrower asks for four weeks, so you want to move the limit to 28 days. Here's how that change works when you use precedent.

- Your **decisions** live in `DECISIONS.md` as numbered entries that say what you chose and why.
- Your **rules** live in `PRODUCT.md` and say what the product does right now.
- You link both to your code with **citations**, writing `§1` beside a rule, code line or test that relies on decision 1.
- **The skill** walks your agent through these steps, and you can name a **guide** (a person or a model) to decide for you until a goal is reached. Changing the goal and reversing your own decisions still come to you.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/think-dark.svg">
  <img src="../assets/think-light.svg" alt="Decision loop: check if already decided, update the decision and run impact if it changed, or write a new decision if it matters, then build and cite it.">
</picture>

1. **Check what you decided before.** Look in `PRODUCT.md` and `DECISIONS.md`, or ask your agent about loan length, and you'll find `## 1. Loan length: **21 days**`, chosen because two weeks was too short.
2. **See if it still holds.** Read the reason and ask whether you'd choose the same today. If you would, stop there and keep 21 days. Here, 21 days is too short for longer books, so you decide to change it.
3. **Rewrite entry 1 in place.** Update `DECISIONS.md` to `**28 days**` with today's date and the new reason rather than adding a second entry. With the skill, your agent restates the change and writes it once you say yes; only you can reverse your own decision.
4. **Find what relies on it.** Run `precedent impact` and it'll show you `src/loans.py:1`, `tests/test_loans.py:5`, `PRODUCT.md:3` and any open beads citing `§1`.
5. **Update the code, tests and rules.** Change `LOAN_DAYS` to 28, update the test and update `PRODUCT.md`, keeping `§1` beside each.
6. **Check before you merge.** Run `precedent check` to catch broken citations, `precedent coverage` to see decisions with no test and `precedent impact` to check any other decisions your changed files cite.

When a new choice comes up, ask whether someone would care which way it goes: what people see or can do, what gets stored or a public interface. If they would, write a decision first, and if not, just build it. Where no decision applies, follow the examples in `PRODUCT.md`, though rules and decisions always win over examples.
