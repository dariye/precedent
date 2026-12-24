# RFC 0003: The skill and skill install

- **Status**: Accepted 2026-12-23, by an agent the user asked to decide overnight
- **Decision**: §24
- **Built**: 2026-12-24, all of it

The skill holds the judgement and the CLI holds the facts (§7). It replaces the `storyboard` skill (§17), so it has to cover what that one does. This is what was settled about where it is installed, what it covers and what it drops.

## Proposal

1. **Where it goes.** `skill install` takes no flags (§21). It writes to `.claude/skills/precedent` in the home folder of whoever runs it. For an agent that looks elsewhere, or to keep the skill in a repo, copy that folder, and the README says so. It never removes `storyboard`. When the old skill sits beside the new one, it says both would answer the same requests and how to remove the old one. Refused: `--project` and `--dir`, which a first version can do without.
2. **Updating.** The files are bundled in the binary and carry its version. Each install writes a list of the files it wrote, with a hash of each, so the next one can tell what was edited. Installing again replaces the files that still match the list, removes listed files the new version no longer has, and leaves other files alone. If a file was edited, or the folder exists with no list, it stops, changes nothing, names the file, and says to move or delete it and run the command again. Refused: `--force`, because the message already says what to do, and writing over edits.
3. **What it covers.** The old skill's eight jobs, under the names they have there (`product`, `decide`, `rfc`, `rfc accept`, `review`, `continuity`, `handoff` and `refine`), called as `/precedent decide`. The short forms such as `/decide` go, because §17 chose no alias. The jobs are: interviewing for a new product, settling one decision, writing an RFC and classifying it against the rules, accepting one through the gate that stops an RFC from contradicting a decision until that decision is rewritten, a fresh reader's review of the rules against each other, comparing code with the rules, handing over to a builder, and the loop that repeats until the product is ready to build. Ready is the skill's judgement: `check` passes, no question is open, and a fresh reader's review of the current commit found nothing serious. An open question is a line marked Proposed in the rules file, or an open decision bead where the repo uses beads. It still compares code with a design file when the repo has one, and the CLI doesn't read that file. The review log, the comparison log and the builder's hand-over page move from the `storyboard` folder to a `precedent` folder in the repo. The loop still commits the record files after each round and never pushes.
4. **What it drops.** The second file format, because §6 refused supporting two. The scripts, because the CLI gives the facts (RFC 0001 says what `status` shows) and the skill works out the rest. The command that shortens old decision files, because it was a one-time change of format. Superseded marks and dated amendment notes, because a decision is rewritten in place (§1). The Withdrawn status, because §13 has three: a withdrawn RFC is marked Refused, with the reason. Looking up beads stays in the skill and never moves to the CLI (§14).
5. **How it reads the repo.** It starts from `precedent status --json`, runs `coverage` and `impact` in reviews, and never counts for itself what the CLI reports. In a repo with no `precedent.toml` it offers to run `precedent init` first. When `precedent --version` isn't the version the skill carries, it says to run `precedent skill install` again.
6. **Who settles.** The skill writes a decision only when the user confirmed it in one restated line, or when the user asked someone to decide in their place. Then the entry says who decided, so the user can find it and overturn it. The draft allowed only the first, which would have forbidden the way this RFC was accepted. The skill never accepts an RFC in the session that drafted it.

7. **Cases found while planning.** They follow from the points above.
   - A file that isn't on the list stops the install when the new version needs its name.
   - A link where one of the skill's files or folders goes stops the install. A link that has nothing to do with them is left alone. Links above the skill's folder are followed, because that is where people keep their skills.
   - A listed file that is gone is written again. A list that can't be used counts as no list.
   - `skill install` exits with 0 when the skill is installed and current, and 2 when it stopped or couldn't write.
   - The loop agrees with the user how many reviews to run before the first one. At that number it stops, says the product isn't ready, and offers to hand over with the open questions listed.
   - A review counts while the rules, decisions and RFCs are the same as at the commit it read.
   - A job that changes files commits only those. On main it asks first, and the loop also offers a branch. The skill never pushes. The repo's own rules on commits come first.
   - The old `[axiom]` mark goes. When a rule names no decision, the skill asks what it rests on.

## Tests that lock it

- Installing twice changes nothing the second time. An edited file stops the install, is kept, and is named with what to do.
- A `storyboard` folder beside the target is still there after the install.
- Every command and JSON field the skill names exists in the CLI.
