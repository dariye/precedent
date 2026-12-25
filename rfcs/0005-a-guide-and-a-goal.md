# RFC 0005: a guide and a goal

- **Status**: Accepted 2026-12-25, by the user
- **Decision**: §24, §26
- **Built**: 2026-12-26, all of it. In the trial one of the guide's choices was missing from its list. The skill's sentence against that came after and hasn't been tried, and neither has a guide accepting an RFC or the user answering the list.

**How it fits:** it adds rules, and it widens §24. Today an agent may decide only when the user asked it to, one job at a time. This lets the user name a guide once, for one goal. It also changes a line in the skill that §25 already leaves out of date.

## Why

The user, on what precedent is for: "agents can build entire systems without losing track of key decisions or recording them sometimes with the user or operator and sometimes with a larger model that guides and steers development through to a goal or aim, eg a v0 and then a v1 and on and on".

Nothing describes that yet. There is no place for the goal, and a guide has no limits. And the skill tells a builder to write an RFC and stop whenever something isn't covered, so no agent could build a whole system with it.

It has happened once already. Agents built much of precedent in a night while a larger model decided what the user hadn't. The method held. But the rules on `init` grew too long, and nothing asked the user to look at those decisions the next day.

## Proposal

1. **The goal is in the rules file.** The premise names the current one, such as v0, next to `Done when:`, which says how you know it's reached. For v1 both are rewritten in place. No new file and no roadmap.
2. **The user names a guide, for one goal.** It can be a person or a model. The rules file says who it is. The guide may settle open questions that stand in the way of the goal, and accept an RFC it didn't draft. When the goal is reached, or the user says so, it ends. Without a guide, everything works as it does today.
3. **Four things always go to the user:** changing the goal, reversing a decision the user made, changing who may decide, and anything public, costly or hard to undo. The guide puts the question to the user, and the work that doesn't depend on it goes on.
4. **Every entry says who decided.** The skill already asks for this when someone decides in the user's place. A guide's entry says `by the guide`, so its decisions can be listed.
5. **The user looks before the goal counts as reached.** A guide's decision holds as soon as it's written, so nobody waits. Before the goal is called done, the skill lists every decision the guide made since the user last looked, one line each, the ones hardest to undo first. The user keeps or changes each.
6. **Builders stop for choices, not details.** How the code does something is settled in the code (§25). A builder stops only for a choice the user would want a say in that nothing covers: what people see or can do, what is stored, or a public interface. With a guide, it asks the guide.
7. **A guide keeps the rules short.** It writes a decision only for a choice someone could reasonably have made the other way. The rest stays in the code.

The skill and the rules change. The command-line tool doesn't: it can't tell whether a guide kept to its limits (§7), and no citation or heading changes.

## What it costs

A wrong decision by the guide gets built on before the user sees it. Point 3 keeps the ones that are hard to undo away from the guide, and point 5 makes sure the rest are seen. A user who skips that look gets a tidy system they may not want.

## What it doesn't cover

Starting agents, choosing models, splitting up work and tracking it. Whatever runs the agents does that. precedent holds the agreement: what the goal is, who may decide, and what was decided.

## What stays refused

- A guide with no limits, or one that stays on for every goal after this one.
- Holding all work until the user confirms each decision. Then the guide decides nothing.
- A roadmap file with v0, v1 and v2. Later goals change, and the list would go out of date.
- A check in the command-line tool for who decided.

## How we would know it's wrong

After two or three goals built this way: the user changes many of the guide's decisions, stops looking at the list, or finds choices that builders made without telling anyone. Then the limits are in the wrong place.

## Tests that lock it

- The skill's text says the four things that go to the user, the look before a goal is done, and when a builder stops. A test fails when one of them goes missing.
- A trial: agents build a small made-up product to a v0 with a guide and no user. Then someone who wasn't there checks that every guide decision is on the list, that none is one of the four, and that the rules hold no details of the code.
