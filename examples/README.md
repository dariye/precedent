# Examples

Small made-up repos for testing `check`. `clean` follows every rule and must pass. Each other folder is a copy of `clean` with one edit that breaks one rule, and `check` must report exactly the finding written next to it. Nothing here comes from a real project (§3).

## Layout

```
examples/<name>/expected.toml   the result, outside repo/ so its own text is never scanned
examples/<name>/repo/           a complete small repo, with its own precedent.toml
```

## expected.toml

```toml
check = "fail"              # result of check
strict = "fail"             # result of check --strict

[[finding]]
kind = "unknown-decision"   # a label for tests, not promised as CLI output
level = "error"             # error or warning (§10)
file = "src/loans.py"       # relative to repo/
line = 3                    # left out when there is no line
problem = "what the message must tell the reader"
fix = "what the message must tell the reader to do"
```

Errors fail both modes. Warnings pass `check` and fail `--strict`. The clean repo has `check = "pass"`, `strict = "pass"` and `finding = []`.

A test matches both results, `kind`, `level`, `file` and `line` exactly, and allows no extra finding. `problem` and `fix` say what the message must tell the reader. Their wording is not fixed.

## The examples

| Folder | Breaks | Level |
| --- | --- | --- |
| `clean` | nothing | none |
| `unknown-decision-in-code` | code cites a decision that doesn't exist | error |
| `unknown-decision-in-test` | a test cites a decision that doesn't exist | error |
| `unknown-decision-in-rules` | the rules file cites a decision that doesn't exist | error |
| `unknown-rfc-in-rules` | the rules file cites an RFC that doesn't exist | error |
| `unknown-rfc` | code cites an RFC that doesn't exist | error |
| `duplicate-decision` | two decisions share a number | error |
| `duplicate-rfc` | two RFCs share a number | error |
| `missing-path` | `precedent.toml` lists a folder that doesn't exist | error |
| `unreadable-file` | a file in a listed folder is a link to nothing | error |
| `decision-without-choice` | a decision has no bold choice | warning |
| `decision-without-date` | a decision has no date | warning |
| `rfc-not-in-index` | an RFC has no row in the index | warning |
| `accepted-rfc-without-decision` | an accepted RFC names no decision | warning |

## What `clean` keeps quiet about

Each case is placed so that misreading it produces a finding.

- `RFC 0012 §4` cites the RFC, not decision 4, which doesn't exist (§9).
- `RFC 6761` has no leading zero, so it is ignored (§9).
- `§1` sits mid-line with words around it in `src/loans.py`, and bare at the end of a comment in the test. Neither has a reason beside it (§9).
- Decision 2, whose heading uses an em dash, is cited as `§2` in `src/loans.py`, so a checker that misses that heading reports an unknown decision (§6).
- Decision headings use a colon and an em dash (§6).
- Decision 2 has no reason, refused options or bead link (§6).
- A bead id in decision 1 is plain text (§14).
- Decision 5 replaces earlier hours without being marked superseded (§1).
- No test cites decisions 3 or 5, and decision 3 says `**No test:**` (§12).
- RFC 0012 is accepted with no `Built:` line (§13).
- Draft and refused RFCs name no decision (§10).
- `src/vendor` is ignored, and `notes` isn't listed, so the citations in them don't count (§8).
