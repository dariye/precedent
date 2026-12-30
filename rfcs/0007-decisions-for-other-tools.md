# RFC 0007: decisions other tools can read and link to

- **Status**: Accepted 2026-12-30, by the user
- **Decision**: §6, §7, §22, §27
- **Built**: 2026-12-30, precedent entries

**How it fits:** it changes one decision and adds to three. It needs no beads, and RFC 0008 doesn't depend on it.

| Decision | Today | With this RFC |
| --- | --- | --- |
| §22 | Only `status` takes `--json`, because the skill is its one reader | `entries` takes it too, for tools outside the project |
| §6 | Nothing says a number is kept | A number is never used again for another decision |
| §7 | There is no `show` command | Still none, but `entries --json` holds each entry's text, so a program can get it |
| §27 | `status --json` is never coloured | Neither is `entries --json` |

## Why

Someone who keeps a knowledge base asked for a way to link to decisions and to fetch them. Today their tool has to read the markdown itself, and get right what counts as an entry. A link to a heading breaks when the heading is rewritten, which has happened to 9 decisions in three real projects.

## Proposal

1. **`precedent entries`.** It lists the decisions in the order of the file, a line for each:

   ```
   §1: Lending period: three weeks
   §2: Late fees: none
   §3: Reminders

   3 decisions in DECISIONS.md.
   ```

   Decision 3 has no choice, so its line ends with the title. With no entry in the file it says so and shows how to add one, as `status` does (§22).
2. **`precedent entries --json`.** For a program:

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

   `file` is the path as `status --json` gives it. `choice` and `date` are `null` when the entry has none. `text` and `end_line` stop at the entry's last line that isn't blank. With no entry, `decisions` is an empty list.
3. **Fields are only added.** `docs/json.md` lists them. None is renamed, removed or given another meaning.
4. **It reads two files.** Those are `precedent.toml` and the decisions file, so it stays fast in a big repo. It doesn't look for `check`'s errors, and doesn't count them.
5. **It exits with 0 when it ran, and with 2 when it couldn't,** with nothing on standard output. It can't run when `precedent.toml` is missing or `check` would refuse it, or when the decisions file is missing, can't be read as text or has an unfinished merge. A listed folder that is missing doesn't stop it. A number used twice is listed twice, because `check` is what reports that.
6. **The number is the address.** A decision's number is never given to another decision, even after its entry is gone. The skill says this already, and it becomes a rule. `docs/json.md` says so, and shows how to make a link to one commit from `file`, `line` and `end_line`.

## What it costs

- A new command, and a format that outside programs rely on.
- `entries --json` prints every entry whole. An agent that wants one decision can use it as the `show` command §7 refused. Opening the file is still shorter.
- Nothing checks that a number isn't used again. `check` reads one version of the file, so it can't see a number that is gone.

## What stays refused

- A `show` command (§7).
- The decisions inside `status --json`. `status` reads every file, about 6 seconds on 40,000 made-up files, and the skill would read every entry at each job.

## Left for later

- The code that cites each decision, in `entries --json`. It means reading every file, and nobody has said they need it.
- Citing another folder's decision, for a big repo where each team has its own `precedent.toml`. `file` is in the JSON so that this stays possible.

## Tests that lock it

- Both forms on a file with an em dash heading, a heading inside a code block, an entry with no choice, one with no date, and a number used twice.
- Both forms on a file with no entry.
- `text` and `end_line` leave out the blank lines before the next heading and at the end of the file.
- Exit code 2 with nothing on standard output: no `precedent.toml`, an unknown key, and a decisions file that is missing, a folder, not UTF-8 or in an unfinished merge.
- It runs when a folder listed under `code` is missing.
- Control characters in a title are shown as escapes, and the JSON has no colour in a terminal (§27).
