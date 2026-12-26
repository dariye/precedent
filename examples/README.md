# Examples

Small made-up repos for testing `check`. `clean` and `clean-variations` follow every rule and must pass. Each other folder is a copy of `clean` with one small edit that breaks one rule, and `check` must report exactly the finding written next to it. An edit adds at most one file and changes at most two files by one line each. Nothing here comes from a real project (§3). A `§` number in brackets on this page points at an entry in [DECISIONS.md](../DECISIONS.md).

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
cites = "§99"               # optional: text the message must contain, such as the number cited
problem = "what the message must tell the reader"
fix = "what the message must tell the reader to do"
```

Errors fail both modes. Warnings pass `check` and fail `--strict`. The clean repo has `check = "pass"`, `strict = "pass"` and `finding = []`.

A test matches both results, `kind`, `level`, `file` and `line` exactly, and allows no extra finding. Findings are compared as a sorted list, so two findings that look alike both count. `cites` is there so a message about `§96` can't pass as one about `§99`. Every example about a missing decision or RFC has it. `problem` and `fix` say what the message must tell the reader. Their wording is not fixed, but the message must say where and how to fix it (§18).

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
| `unknown-decision-in-subfolder` | code in a subfolder of a listed folder cites a decision that doesn't exist | error |
| `two-unknown-decisions` | one line cites two decisions that don't exist | two errors |
| `unknown-decision-two-digits` | a citation of `§12` where only decision 1 exists | error |
| `unknown-decision-beside-rfc` | a line cites `§99 and RFC 0012 §4` | error, for `§99` only |
| `unknown-decision-in-backticks` | code cites a missing decision inside backticks | error |
| `unknown-decision-in-decisions` | a decision cites a decision that doesn't exist | error |
| `unknown-decision-in-accepted-rfc` | an accepted RFC cites a decision that doesn't exist | error |
| `unknown-decision-in-index` | the RFC index cites a decision that doesn't exist | error |
| `unknown-rfc-in-decisions` | a decision cites an RFC that doesn't exist | error |
| `unknown-decision-in-hidden-file` | a file in a hidden folder cites a decision that doesn't exist | error |
| `unknown-decision-without-extension` | a file with no extension cites a decision that doesn't exist | error |
| `decision-without-date-midway` | a decision that isn't the last has no date | warning |
| `decision-without-choice-midway` | a decision's heading has no bold, but its body has a bold line | warning |
| `rfc-without-known-status` | an RFC header says Parked, and only the header | warning |
| `missing-ignore-path` | `ignore` lists a folder that doesn't exist | error |
| `unknown-decision-after-two-signs` | a list after `§§` names a decision that doesn't exist | error |
| `unknown-decision-in-tight-list` | a list with no spaces after its commas names a decision that doesn't exist | error |
| `unknown-decision-in-bare-list` | a list in brackets after one `§` names a decision that doesn't exist | error |
| `unknown-decisions-in-range` | a range `§1-9` covers decisions that don't exist | five errors |
| `unknown-decision-inside-range` | a decision in the middle of a range doesn't exist | error |
| `no-decisions` | `precedent.toml` points at a decisions file with no numbered entry, and decisions are cited | error |
| `unmatched-test-pattern` | `tests` holds a file name pattern that matches no file | error |
| `folder-as-decisions` | `precedent.toml` gives a folder as the decisions file | error |
| `unfinished-merge` | an RFC still has the markers of an unfinished merge | error |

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

## What `clean-variations` keeps quiet about

A second passing repo with its own layout, so `clean` can stay as it is. Each case is placed so that misreading it produces a finding.

- The rules, decisions and RFCs live in `docs/rules.md`, `docs/decisions/log.md` and `docs/proposals`, and the code is in `app` and `tools`. A checker that looks for the usual names finds nothing (§8).
- `RFC 0099` and `§99` sit in backticks and in a code block in the rules file, in the decisions file and in an accepted RFC. They are examples there (§9).
- A draft and a refused RFC cite `§99`. Only accepted RFCs are checked (§9).
- RFC 0004 is a draft, and a later list in it has a bullet that starts `Status row: Accepted`. Only the first list is the header (§13).
- RFC 0002 says `Part A accepted 2025-05-01` and names its decision only in the index. RFC 0001 names its decision only in the header, and its index number is a link (§13).
- RFC 0003 writes its status label with an em dash, as one real repo does. It is the only line in the examples with an em dash outside a decision heading (§13).
- `0001-demo.html` sits beside RFC 0001 and cites `§99`. It is not an RFC and not code (§6).
- Decision 1 has a date and no word `Decided` (§6).
- `RFC 6761 §4` has no decision 4 behind it, and `[RFC 0002](proposals/0002-evenings.md) §4` in the rules file has a link between the number and its section. A `§1` after a link that isn't an RFC still counts, so the rules file also cites `[the log](decisions/log.md) §1` (§9).
- The index row for RFC 0003 shows `§99` in backticks in its title, so only accepted RFCs' index rows are read with code spans blanked (§9). The row for RFC 0004 writes its number in backticks (§6).
- `0001notes.md` has no hyphen after the number, so it is not an RFC and its `§99` is not read (§6).
- `app/cache/old.py` cites `§99` and is named by the repo's `.gitignore`, so it is left out and counted. It is in git because it was added with `git add -f` (§8).
- `app/lists.py` writes a time, a date, a decimal, a law and an RFC's own list next to a `§`, none of which is a list of decisions (§9).
- `app/blob.dat` has a zero byte before its `§99`, so it isn't text. It is skipped and counted (§8).
- `app/shared` is a link to `extras`, which isn't a listed folder and cites `§99`. Links to folders aren't followed (§8).
- `app/generated` is ignored in `precedent.toml` and `§98` in it doesn't count (§8).
- `tools/restock` has no extension and is read (§8).
