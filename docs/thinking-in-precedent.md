# Thinking in precedent

A court follows what was decided before, or says why it changes it, and building with precedent works the same way, for people and agents.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/think-dark.svg">
  <img src="../assets/think-light.svg" alt="An idea or a choice. Is it decided already? If yes, does it still hold? If it holds, build. If not, decide again and write down why, reread what cites it, then build. If it isn't decided, does it matter? If yes, decide and write down why, then build. If no, just build. When you build, cite the decision where it matters. Building raises the next choice, and it starts again.">
</picture>

| Step | What answers it |
| --- | --- |
| Is it decided already? | Read `DECISIONS.md`, or ask your agent "what did we decide about X?" |
| Does it still hold? | You judge. The reason in the entry helps. |
| Does it matter? | Would someone want a say in it? Think of what people see or can do, what is stored, or a public interface. |
| Decide | The skill restates it in one line, and writes it on your yes, or a guide's. A changed decision is rewritten, not added again. Only you can reverse one you made. |
| Reread what cites it | `precedent impact` lists the places. Only a changed decision needs this: a new one isn't cited yet. |
| Build | Cite a decision where someone might undo it by mistake. `precedent check` finds broken citations. `precedent coverage` lists the decisions no test cites. |

Nothing can list the choices nobody wrote down.

Three habits:

- Look before you choose.
- Write the reason, not only the choice.
- Change the decision before the code.

For what no decision covers, look at the examples the rules file lists. A rule or a decision wins over an example.
