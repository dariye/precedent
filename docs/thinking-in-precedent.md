# Thinking in precedent

Work follows past decisions until you change them and write down why.

- **Decisions** (`DECISIONS.md`): numbered entries stating what was chosen and why.
- **Rules** (`PRODUCT.md`): what the product does.
- **Cite**: write `§1` beside a rule, code line, or test that relies on decision 1.
- **The skill**: teaches your agent these steps. A **guide** is a person or model you authorize to decide until a goal is reached.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/think-dark.svg">
  <img src="../assets/think-light.svg" alt="Decision loop: check if already decided; if yes and it holds, build; if not, update the decision, run impact, then build. If undecided and it matters, decide and write why, then build. Cite decisions in code where needed.">
</picture>

| Step | Action |
| --- | --- |
| Already decided? | Check `PRODUCT.md` and `DECISIONS.md`, or ask your agent what was decided about X. |
| Does it still hold? | Judge using the reason in the entry. |
| Does it matter? | Ask whether someone would want a say: what people see or can do, what is stored, or a public interface. |
| Decide | State the decision and ask the skill to record it. The skill restates guesses, agent picks, or changes before writing on your yes (or a guide's). Changed decisions are rewritten in place. Only you can reverse a decision you made. |
| Reread what cites it | Run `precedent impact` after changing a decision. New decisions have no citations yet. |
| Build | Cite a decision where someone might undo it by mistake. Run `precedent check` for broken citations, `precedent coverage` for untested decisions, and `precedent impact` before handing over to check decisions cited by your changed files. |

Unrecorded choices cannot be tracked:

- Check existing rules and decisions before choosing.
- Record the reason alongside the choice.
- Update the decision before changing the code.

Where no decision applies, follow the examples listed under `Examples` in `PRODUCT.md`. Rules and decisions override examples.
