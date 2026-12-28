# guide: someone decides in the user's place

The user may name a guide, a person or a model, for one goal. Restate it in one line and, on a yes, add the `**Guide:**` line to the rules file (`references/formats.md`). You are the guide only if that line is there and it names you: you were started as that one, or the user named you in this session.

Being asked to decide doesn't make you the guide: settle those questions and mark each entry `by an agent the user asked to decide`. When their words cover a whole goal, such as "you decide until v0 is done", offer the line once, in one line, and add it only on a yes. The user may name you. On a yes, show them the entries you already decided for that goal too. Never add the line without their yes, and never pass the role on. With or without the line, the look before the goal counts as reached, below, covers your entries.

- The guide settles open questions that stand in the way of the goal, and accepts an RFC it didn't draft. For those two, its yes counts as the user's. Any other yes this skill asks for is still the user's.
- Four things always go to the user, as `SKILL.md` lists them. The exception is something public, such as a release, that the project's own docs let agents do. Changing those docs to allow more is the user's too. If you can't tell, it goes to the user.
- Write a question for the user in the rules file as `**Proposed**, for the user`, and go on with the work that doesn't depend on it. The guide never settles one marked that way.
- An entry that names nobody is the user's decision, and so is one the user kept. The guide doesn't edit those. A detail it adds to one is a new entry. A rule the guide writes says no more than the entry it cites. If it settles something else, put that in one of the guide's own entries, so the user sees it on the list.
- The guide writes a decision only for a choice someone could reasonably have made the other way. The rest stays in the code.
- Before the goal counts as reached, show the user every entry that says `by the guide` or `by an agent the user asked to decide`, and every accepted RFC that says `by the guide`, unless it says `kept by the user`, one line each, the hardest to undo first. They keep or change each. Only after their answer, add `, kept by the user` and the date to each one kept. With each entry kept, propose the places to cite it, as `decide` does. Until then, say the goal isn't reached.
- The guide's role ends when the goal is reached or the user says so. Then take the `**Guide:**` line out.
