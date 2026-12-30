# JSON output

Two commands print JSON: `precedent status --json`, which the skill reads, and `precedent entries --json`, which gives other tools your decisions and their text. No other command prints JSON.

When either command can't run, it writes nothing to standard output, prints why on standard error and exits with 2.

## `precedent status --json`

Prints the same facts as `precedent status` for a program to read.

### Example

```json
{
  "paths": {
    "rules": "PRODUCT.md",
    "decisions": "DECISIONS.md",
    "rfcs": "rfcs",
    "code": [
      "src"
    ],
    "tests": [
      "tests"
    ],
    "ignore": [
      "src/vendor"
    ]
  },
  "decisions": 4,
  "rfcs": [
    {
      "number": "0012",
      "title": "Reminders",
      "status": "accepted",
      "decisions": [
        "3"
      ],
      "built": null
    },
    {
      "number": "0013",
      "title": "Ladders",
      "status": "draft",
      "decisions": [],
      "built": null
    },
    {
      "number": "0014",
      "title": "Fines",
      "status": "refused",
      "decisions": [],
      "built": null
    }
  ],
  "accepted_not_built": [
    "0012"
  ],
  "check": {
    "errors": 0,
    "warnings": 0
  }
}
```

### Fields

Decision and RFC numbers are strings so leading zeros stay intact. Every field is always present.

| Field | What it holds |
| --- | --- |
| `paths` | The paths as `precedent.toml` lists them. A key left out of that file is `null`. |
| `paths.rules` | The rules file, or `null`. |
| `paths.decisions` | The decisions file. |
| `paths.rfcs` | The RFC folder, or `null`. |
| `paths.code` | A list of code paths, or `null`. |
| `paths.tests` | A list of test paths and filename patterns, or `null`. |
| `paths.ignore` | A list of paths that aren't read, or `null`. |
| `decisions` | How many decisions there are. A number used twice counts once. |
| `rfcs` | One item for each RFC file, in filename order. Empty without an RFC folder. |
| `rfcs[].number` | The four digits its filename starts with. |
| `rfcs[].title` | Its first heading, else its title in the index, else its filename. |
| `rfcs[].status` | `draft`, `accepted`, `refused` or `unknown` when its Status line says none of these or the file can't be read. |
| `rfcs[].decisions` | The decisions it names in its header or its index row. |
| `rfcs[].built` | What its `Built:` line says, or `null`. |
| `accepted_not_built` | The numbers of accepted RFCs with no `Built:` line. |
| `check` | What `precedent check` finds. |
| `check.errors` | How many errors. Above 0, the other fields may be incomplete. |
| `check.warnings` | How many warnings. |

## `precedent entries --json`

Lists the decisions in file order. It reads only `precedent.toml` and the decisions file without running `check`.

Fields here are only ever added: none is renamed, removed or given another meaning.

### Example

```json
{
  "file": "DECISIONS.md",
  "decisions": [
    {
      "number": "1",
      "title": "Loan length",
      "choice": "two weeks",
      "date": "2025-01-15",
      "line": 5,
      "end_line": 8,
      "text": "## 1. Loan length: **two weeks**\n\nDecided 2025-01-15. Reasoning: toolshed-a1b. Two weeks lets a drill reach the next member without a queue.\n**Refused:** one week, and loans with no end date."
    },
    {
      "number": "2",
      "title": "Renewals",
      "choice": "one renewal per loan",
      "date": "2025-01-15",
      "line": 10,
      "end_line": 12,
      "text": "## 2. Renewals — **one renewal per loan**\n\nDecided 2025-01-15."
    },
    {
      "number": "3",
      "title": "Late returns",
      "choice": "a reminder, never a fine",
      "date": "2025-02-02",
      "line": 14,
      "end_line": 17,
      "text": "## 3. Late returns: **a reminder, never a fine**\n\nDecided 2025-02-02. A member who is late is told, and nothing else happens.\n**No test:** this is a policy, there is nothing to run."
    },
    {
      "number": "5",
      "title": "Opening hours",
      "choice": "Saturdays, 10 to 14",
      "date": "2025-03-04",
      "line": 19,
      "end_line": 21,
      "text": "## 5. Opening hours: **Saturdays, 10 to 14**\n\nDecided 2025-03-04. This replaces the earlier opening hours."
    }
  ]
}
```

### Fields

Every field is always present. When the decisions file has no numbered entry, `decisions` is `[]`.

| Field | What it holds |
| --- | --- |
| `file` | The decisions file, relative to `precedent.toml`'s folder, written the same way as `paths.decisions` in `status --json`. |
| `decisions` | One item for each entry, in file order. A number used twice appears twice. |
| `decisions[].number` | The digits in the heading, as a string. |
| `decisions[].title` | The heading text between the number and the first colon or em dash. |
| `decisions[].choice` | The bold text in the heading after the colon or em dash, or `null` when it has none. |
| `decisions[].date` | The first `YYYY-MM-DD` date in the entry, or `null` when it has none. |
| `decisions[].line` | The 1-based line number of the entry's heading. |
| `decisions[].end_line` | The 1-based line number of the entry's last non-blank line. |
| `decisions[].text` | The entry from its heading to `end_line`, with trailing blank lines removed and `\n` line breaks. An entry ends at the next level-1 or level-2 heading, including one inside a quote or a list. |

### Linking to a decision

A number is a decision's permanent address and is never given to another decision, even after its entry is gone. Because entries are rewritten in place, a heading link can break when a title or choice changes, while the number stays the same.

To link to an entry as it stood at one commit, put `file`, `line` and `end_line` together with that commit. When `precedent.toml` isn't at the top of the git repo, put its folder before `file`:

```text
https://github.com/<owner>/<repo>/blob/<commit>/<file>#L<line>-L<end_line>
```

On GitHub, a Markdown file needs `?plain=1` before `#`, as in `https://github.com/<owner>/<repo>/blob/<commit>/<file>?plain=1#L<line>-L<end_line>`, so GitHub highlights the lines instead of rendering the page.
