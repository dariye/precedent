# RFC 0007: open work that cites a decision, and decisions other tools can read

- **Status**: Draft

**How it fits:** it contradicts three decisions and adds to two.

| Decision | Today | With this RFC |
| --- | --- | --- |
| §14 | The CLI never looks a bead up | `impact` reads the beads on this machine, to list open work to reread. Nothing else does |
| §7 | The same files always give the same result | Still true of `check`, `status`, `coverage` and `entries`. `impact` also depends on beads, where there are any |
| §22 | Only `status` takes `--json`, because the skill is its one reader | `entries` takes it too, for tools outside the project |
| §11 | `impact` lists places in files | It also lists open beads |
| §6 | Nothing says a number is kept | A number is never used again for another decision |

§14 refused checking bead ids, and that stays refused. Its reason was that a clone and CI must get the same result. They still do from `check`, the only gate, and this list never fails anything.

## Why

**Open work goes stale when a decision changes.** `impact` lists the code, tests and records to reread, and not the work that is planned. We replayed the history of four real projects: 180 times a decision was rewritten, and each time we listed the open beads citing it. Most were the bead that made the change. One was a real miss, still open: a question to someone outside that a later decision had made pointless. We read eight of the beads still open by hand, and the other seven held.

Agents already write `§7` in a bead's text: 79 of 324 work beads in those projects have one. None has a link in a field made for it. So this reads what is there, and asks for no new habit.

**Other tools can't find a decision.** Someone who keeps a knowledge base asked for a way to link to decisions and to fetch them. A link to a heading breaks when the heading is rewritten, which has happened to 9 decisions in three of those projects.

## Proposal: open work

1. **What it adds.** `impact` ends with the open beads that cite a decision the branch changed, added or removed. `impact 7` ends with the open beads that cite decision 7. Decisions that only a changed file cites add no beads, because they stayed as they were.
2. **What counts as citing.** A `§7`, read as §9 reads it, in a bead's title, description, design, acceptance criteria or external reference. Notes and comments don't count, because they tell what happened. Every status but closed counts as open.
3. **What it prints.** The bead's id and title, under the decision. The bead that asked for the change is usually among them, and the last line allows for that:

   ```
   Open work that cites them:

   §2: Late fees: none
     lib-4f2  Send a letter about unpaid fees

   1 open bead to reread. Close it, change it, or leave it if it still holds.
   ```

4. **It never says something is wrong.** There is no finding, and `impact` still exits with 0 when it ran.
5. **Where it looks.** For a `.beads` folder beside `precedent.toml`, or in the same place in the main checkout when this is a worktree. With none, it runs nothing and prints what it prints today, byte for byte.
6. **How it reads.** It runs `bd list --all --limit 0 --json --readonly` once. It doesn't read the export file, which is off by default and can be out of date, or the database. `bd` gets the settings `init --beads` gives it, so the repo's git settings and the user's `BD_` and `BEADS_` variables don't steer it.
7. **When it can't.** `bd` is missing, fails, or prints something else: one line says open work wasn't read and why, the rest is printed, and the exit code stays 0.

## Proposal: decisions for other tools

8. **`precedent entries`.** It prints one line for each decision, with its number, title and choice, in the order of the file. It reads only `precedent.toml` and the decisions file, so it stays fast in a big repo.
9. **`precedent entries --json`.** For a program:

   ```json
   {
     "file": "DECISIONS.md",
     "decisions": [
       {
         "number": "2",
         "title": "Late fees",
         "choice": "none",
         "date": "2026-03-12",
         "line": 9,
         "end_line": 12,
         "text": "## 2. Late fees: **none**\n\nDecided 2026-03-12. ..."
       }
     ]
   }
   ```

   `choice` and `date` are `null` when the entry has none. `docs/json.md` lists the fields. They may be added to, and none is renamed, removed or given another meaning.
10. **It exits like `status`.** 0 when it ran, and 2 with nothing on standard output when it couldn't. A number used twice is printed twice, because `check` is what reports that.
11. **The number is the address.** A decision's number is never given to another decision, even after its entry is gone. The skill says this already, and it becomes a rule. A page, "Linking to a decision", says so and shows how to turn `line` and `end_line` into a link to one commit.

## Proposal: the skill

12. When work rests on a decision, its bead says `§7`. Work that rests on none says nothing, and nobody is asked about it.
13. After a decision changes, the agent reads each open bead `impact` lists, and changes it, closes it or leaves it. Closing or changing work the user asked for needs the user's yes.
14. Whether work matches what a decision meant is judged there, never by the CLI (§7).

## What it costs

- `impact` takes about half a second longer where there are beads, nearly all of it `bd` starting. With 20,000 made-up beads it was 1.3 to 1.6 seconds.
- The CLI depends on a few fields of another tool's output, and that tool is young. Point 7 keeps a change there from breaking `impact`.
- A new command, and a format that outside programs rely on.

## What it can't see

- A bead that rests on a decision and doesn't cite it.
- A decision that was wrong for the work from the start.
- Closed work. The code it left behind is what the first two lists are for.

## What stays refused

- Reading beads in `check`, the hook or as a warning.
- Checking bead ids, or reporting work that cites nothing.
- A `show` command (§7). `entries` prints no entry's text to a person. Only `--json` holds it.
- The decisions inside `status --json`. `status` reads every file, about 6 seconds on 40,000 made-up files, and the skill would read every entry at each job.

## Left for later

- The code that cites each decision, in `entries --json`. It means reading every file, and nobody has said they need it.
- Citing another folder's decision, for a big repo where each team has its own `precedent.toml`. `file` is in the JSON so that this stays possible.
- Making `check` faster on a big repo.

## Tests that lock it

- A branch rewrites decision 2: an open bead with `§2` in its description is listed, a closed one isn't, and neither is one with `§2` only in its notes or with `§20`.
- The same for a decision that is gone, and for `impact 2` with nothing changed.
- A changed file cites decision 1, which didn't change: no bead is listed for it.
- With no `.beads`, `bd` is never started and the output is what it was before.
- In a worktree, the main checkout's beads are read.
- `bd` missing, failing, and printing something that isn't JSON: one line each, the rest of the list, and exit code 0.
- A bead's title with control characters is shown as escapes (§27).
- `check` gives the same output with and without beads.
- `entries --json` on a file with an em dash heading, a heading inside a code block, an entry with no date, and a number used twice.
- `entries` runs when a folder listed under `code` is missing.
- Every example fails when its check is taken out (§20).
