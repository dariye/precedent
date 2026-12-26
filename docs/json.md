# `precedent status --json`

The same facts as `precedent status`, for a program to read. No other command prints JSON.

When the command can't run, it prints nothing on standard output, says why on standard error and exits with 2.

## Example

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

## Fields

Decision and RFC numbers are strings, because a leading zero is part of the number. Every field is always there.

| Field | What it holds |
| --- | --- |
| `paths` | The paths as `precedent.toml` lists them. A key left out of that file is `null`. |
| `paths.rules` | The rules file, or `null`. |
| `paths.decisions` | The decisions file. |
| `paths.rfcs` | The RFC folder, or `null`. |
| `paths.code` | A list of code paths, or `null`. |
| `paths.tests` | A list of test paths and file name patterns, or `null`. |
| `paths.ignore` | A list of paths that aren't read, or `null`. |
| `decisions` | How many decisions there are. A number used twice counts once. |
| `rfcs` | One item for each RFC file, in file name order. Empty without an RFC folder. |
| `rfcs[].number` | The four digits its file name starts with. |
| `rfcs[].title` | Its first heading, or else its title in the index, or else its file name. |
| `rfcs[].status` | `draft`, `accepted`, `refused`, or `unknown` when its Status line says none of these or the file can't be read. |
| `rfcs[].decisions` | The decisions it names, in its header or its index row. |
| `rfcs[].built` | What its `Built:` line says, or `null`. |
| `accepted_not_built` | The numbers of accepted RFCs with no `Built:` line. |
| `check` | What `precedent check` finds. |
| `check.errors` | How many errors. Above 0, the other fields may be incomplete. |
| `check.warnings` | How many warnings. |
