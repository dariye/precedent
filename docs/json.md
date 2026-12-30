# JSON output

Two commands output JSON: `precedent status --json` (read by the skill) and `precedent entries --json` (for external tools).

When either command cannot run, it writes nothing to `stdout`, prints the error to `stderr`, and exits with 2.

## `precedent status --json`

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

Decision and RFC numbers are strings to preserve leading zeros. Every field is always present.

| Field | Value |
| --- | --- |
| `paths` | Paths from `precedent.toml`; omitted keys are `null`. |
| `paths.rules` | Rules file path, or `null`. |
| `paths.decisions` | Decisions file path. |
| `paths.rfcs` | RFC folder path, or `null`. |
| `paths.code` | List of code paths, or `null`. |
| `paths.tests` | List of test paths and filename patterns, or `null`. |
| `paths.ignore` | List of ignored paths, or `null`. |
| `decisions` | Number of unique decision numbers. |
| `rfcs` | One entry per RFC file, sorted by filename. Empty if `paths.rfcs` is `null`. |
| `rfcs[].number` | Leading four digits of the filename. |
| `rfcs[].title` | First heading, else index title, else filename. |
| `rfcs[].status` | `draft`, `accepted`, `refused`, or `unknown` (missing/unrecognized Status line or unreadable file). |
| `rfcs[].decisions` | Decision numbers named in the RFC header or index row. |
| `rfcs[].built` | Value of the `Built:` line, or `null`. |
| `accepted_not_built` | Numbers of accepted RFCs with no `Built:` line. |
| `check` | Result counts from `precedent check`. |
| `check.errors` | Error count. Above 0, other fields may be incomplete. |
| `check.warnings` | Warning count. |

## `precedent entries --json`

Decisions in file order. Reads only `precedent.toml` and the decisions file without running `check`.

Compatibility: fields are only added, never renamed, removed, or repurposed.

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

Every field is always present. When the file has no numbered entries, `decisions` is `[]`.

| Field | Value |
| --- | --- |
| `file` | Decisions file path relative to `precedent.toml`'s folder (same format as `paths.decisions`). |
| `decisions` | Entries in file order. Duplicate numbers appear twice. |
| `decisions[].number` | Heading digits as a string. |
| `decisions[].title` | Heading text between the number and the first colon or em dash. |
| `decisions[].choice` | Bold text in the heading after the colon or em dash, or `null`. |
| `decisions[].date` | First `YYYY-MM-DD` date in the entry, or `null`. |
| `decisions[].line` | 1-based line number of the heading. |
| `decisions[].end_line` | 1-based line number of the last non-blank line in the entry. |
| `decisions[].text` | Entry text from `line` to `end_line` with `\n` line breaks, ending before the next level-1 or level-2 heading (including inside a quote or list). |

### Linking to a decision

A decision number is its permanent address and is never reused, even after its entry is deleted. Heading anchors can break when a title or choice is rewritten in place, while the number stays the same.

To link to an entry at a specific commit, combine `file`, `line`, and `end_line` (prefixing `precedent.toml`'s folder if it is not at the repo root):

```text
https://github.com/<owner>/<repo>/blob/<commit>/<file>#L<line>-L<end_line>
```

On GitHub, add `?plain=1` before `#` (`.../<file>?plain=1#L<line>-L<end_line>`) to highlight lines in the raw markdown view.
