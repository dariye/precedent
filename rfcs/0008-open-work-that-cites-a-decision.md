# RFC 0008: open work that cites a decision

- **Status**: Accepted 2026-12-30, by the user
- **Decision**: §7, §11, §14, §24, §27
- **Built**: 2026-12-30, all of it

**How it fits:** it changes two decisions and adds to three.

| Decision | Today | With this RFC |
| --- | --- | --- |
| §14 | The CLI never looks a bead up | `impact` reads the beads on this machine, to list open work to reread. Nothing else does |
| §7 | The same files always give the same result | Still true of every other command. `impact` can differ between two machines, or between a laptop and CI, because beads often aren't in git |
| §11 | `impact` lists places in files | Under each decision that changed, it also lists open beads |
| §24 | The skill has the builder and reviewer go through what `impact` lists | They go through the open beads as well, and a bead that rests on a decision cites it |
| §27 | Text from the repo is shown with control characters as escapes | So is text from beads and from `bd` |

§14 refused checking bead ids, and that stays refused. Its reason was that a clone and CI must get the same result. They still do from `check`, the only gate, and this list never fails anything.

## Why

Open work goes stale when a decision changes. `impact` lists the code, tests and records to reread, and not the work that is planned.

We replayed the history of four real projects: 180 times a decision was rewritten. The change and a bead that cites the decision met 107 times, over 48 beads. Most were the bead that made the change. Eight are still open and we read those. Seven still hold, and one was a real miss: a question to someone outside that a later decision had made pointless. The replay used each bead's text as it is now, not as it was, and we didn't read the closed ones, so there may have been more.

One miss is not many. What makes it worth it is that the link is there already: 67 of 325 work beads in those projects cite a decision, without being asked to. Use differs: from 1 in 22 in one project to 38 in 174 in another.

## What we tried first

On 2026-12-30 we tried this against a simpler way: a line in the skill that has the agent search the beads itself. A stand-in played the part of `impact`. In short sessions on a made-up library, a decision changed and one open bead no longer fitted it. The hardest two cases had 300 other open beads, and in one of them the bead cited a range, outside its description. There, agents noticed the bead in 4 of 8 sessions with today's skill, in 12 of 12 with one line that prints what every open bead cites, and in 20 of 20 with the stand-in. A plainer search, of descriptions only, missed it about as often as not when the citation was a range.

So the skill gets that line first, because it needs no change to §7 or §14. What this RFC adds is that nobody has to remember it: whoever runs `impact` sees the open beads, whether or not they use the skill, and only those that cite what changed. When it is built, the line in the skill gives way to reading what `impact` lists.

## Proposal

1. **What it adds.** Under each decision the branch changed, added or removed, `impact` lists the open beads that cite it, after the places. `impact 2` does the same for decision 2:

   ```
   §2 changed: Late fees
     code
       src/fees.rs:14
     open work
       lib-4f2  Send a letter about unpaid fees
       lib-9c1  Drop the fee table
   ```

   Beads are in the order of their ids. A decision that no open bead cites has no such group. The second list, of decisions a changed file cites, has none either, because those decisions stayed as they were. The first and last lines stay as §11 has them, and count places in files only. When only beads cite the decisions that changed, the last line says they are cited in no file yet, instead of nowhere.
2. **What counts as citing.** A `§2`, read as in code (§9), so one in backticks counts, in a bead's title, description, design or acceptance criteria. Notes and comments don't count, because they tell what happened. Beads of every type count, and open means what `bd list` lists when it is given no status.
3. **It never says something is wrong.** There is no finding, and `impact` still exits with 0 when it ran.
4. **Where it looks.** For a `.beads` folder beside `precedent.toml`, then at the top of the repo, then at the top of the main checkout when this is a worktree. Without git it looks only in the first place. A folder with no database in it is passed over, because a worktree can hold a copy of the settings without the beads. The first one that holds a database, or says its beads are kept elsewhere, is used.
5. **When it runs `bd`.** Once, and only when there is a decision to list beads for and the folder holds a beads database. So with no database, as in most CI, and on a branch that changes no decision, nothing is run and the output is what it is today, byte for byte. The one exception is a repo that keeps its beads elsewhere, which gets the line in point 7.
6. **Only this project's beads, and never the network.** A repo's own beads settings can send `bd` to a server or to another project's beads: we tried both, and `bd list --readonly` followed them. So `bd` never sees those settings. precedent gives it a temporary settings folder of its own, which names this project's database and nothing else. precedent reads the repo's settings itself, only to see whether they send `bd` elsewhere. If they do, nothing is read, not even an old database left behind. It also stops at a link in the beads folder or anywhere in the database, because a link there led `bd` to another project's beads too.
7. **When it can't.** `bd` is missing or fails, it prints something else than a list, the beads are kept elsewhere, or there is a link in the way: one line says open work wasn't read and why. The rest is printed, and the exit code stays 0.
8. **The skill.** When work rests on a decision, its bead says `§7`. Work that rests on none says nothing, and nobody is asked about it. After a decision changes, the agent reads each open bead `impact` lists, and changes it, closes it or leaves it. Closing or changing work the user asked for needs the user's yes. Whether work matches what a decision meant is judged there, never by the CLI (§7).

## What it costs

- **Time.** When a decision changed, `impact` takes about half a second longer, nearly all of it `bd` starting. On a small repo that is far more than the rest of the command, which takes about 30 thousandths of a second. With 20,000 made-up beads it was 1.3 to 1.6 seconds. All of it was measured on one Mac.
- **A line most people don't need.** The bead that asked for the change is usually listed too.
- **A read that touches files.** `bd` updates the times of its own database files and takes its lock even when it only reads, so `impact` is no longer quite read-only. It fails when it can't write there, and then point 7 applies.
- **Another tool's insides.** Point 6 rests on where `bd` keeps its database and on a few fields of its output, and that tool is young. An update can stop this list from working. Point 7 keeps that from breaking `impact`.

## What it can't see

- A bead that rests on a decision and doesn't cite it.
- A decision that was wrong for the work from the start.
- Closed work. The code it left behind is what the other lists are for.

## What stays refused

- Reading beads in `check` or the hook, or a warning about one.
- Checking bead ids, or reporting work that cites nothing (§14).
- Reading the file `bd` can export. It is off by default, and was out of date when we tried it.
- Following a repo's settings to beads kept on a server. That would let reading a repo open a connection (§7).

## Tests that lock it

- A branch rewrites decision 2: an open bead with `§2` is listed, for each of the four fields, for a bead in progress, and for `§2` in backticks and in `§§1-3`. A closed bead isn't, and neither is one with `§2` only in its notes, with `§20`, or with `RFC 0002 §2`.
- The same for a decision that was added, one that is gone, and `impact 2` with nothing changed.
- A bead that cites two changed decisions is under both.
- The first and last lines are the same with and without beads, except when only beads cite what changed.
- A changed file cites decision 1, which didn't change: no bead is listed for it.
- `bd` is never started with no `.beads`, with a `.beads` that holds no database, and with no decision changed.
- In a worktree the main checkout's beads are read, also when the worktree has a `.beads` with settings and no database, and in a subfolder those at the top. `impact 2` runs without git.
- A repo whose beads settings name a server: nothing connects. One whose settings point at another project's beads: none of those beads are shown. Both in every way `bd` has for it: `redirect`, `config.yaml` and `metadata.json`. The same with an old database left beside those settings: it isn't read, and one line says why.
- A link in place of the `.beads` folder, the database folder, or a folder or file inside it: `bd` is never started, and one line says why.
- `bd` gets no `BD_`, `BEADS_`, `DOLT_` or `GIT_` variable of the user's, and has usage reporting off.
- `bd` missing, failing, and printing something that isn't a list: one line each, the rest of the output, and exit code 0.
- Control characters and CI workflow commands in a bead's title and in what `bd` says are shown as text (§27).
- `check` gives the same output with and without beads.
