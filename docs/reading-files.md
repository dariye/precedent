# Reading files

The high-level rules live in [PRODUCT.md](../PRODUCT.md). Below is how `precedent` finds files, decides what counts as text and parses citations.

## Which files are read

`precedent` reads every file in a listed folder, including hidden files, except:

- `.git` and `.beads`, whether a folder or a file
- paths listed under `ignore` in `precedent.toml`
- files matched by the repo's own `.gitignore` files

The `rules` file, `decisions` file and `rfcs` folder listed in `precedent.toml` are always read, even when an `ignore` path covers them.

Only the repo's own `.gitignore` files count. A parent folder's `.gitignore`, your global ignore file, `.git/info/exclude` and `.ignore` files change nothing.

## Each file is read once

Each file is read once as its most specific kind. The `rules` file, `decisions` file and everything inside the `rfcs` folder never count as code or tests, even when a listed code or test folder holds them.

## Tests beside the code

An item in `tests` that contains `*` and no `/` is a filename pattern, such as `tests = ["tests", "*_test.go"]`. Every file under your `code` paths whose filename matches counts as a test.

- `*` stands for any characters, or none. Nothing else is special, so `?`, `[` and `{` match themselves.
- Matching is case-sensitive against the file's name only. Folder names never count, so list a folder like `src/__tests__` by its path.
- For a symlink to a file, `precedent` checks the symlink's own name.
- Files excluded by `ignore` or `.gitignore` aren't matched.
- A pattern that matches no file, is only `*` or has no `code` path to look in is an error.
- A file or folder at the repo root with `*` in its name can't be listed under `tests`.

Test files at the root match only when `code` includes `.`. Tests written inside a source file, as in Rust, don't count as test files.

## Links

`precedent` never follows symlinks to folders. A broken symlink in a listed folder is reported as a file it can't read, at the symlink path.

## What counts as text

- A file with a zero byte or invalid UTF-8 (such as a PDF, an image or a key) is skipped and counted as non-text.
- In the `rules` file, `decisions` file, RFC files and RFC index, either of those is an error.
- One leading byte order mark (BOM) is ignored.
- In the `rules` file, `decisions` file, RFC files and RFC index, an unfinished merge is reported as one error: a line starting with `<<<<<<< `, then a line `=======`, then a line starting with `>>>>>>> `. A first marker inside a fenced code block is treated as an example, so a conflict wholly inside a code block isn't reported.

What this costs: a source file saved in an older encoding such as Latin-1 is skipped too. A wrong citation in it isn't reported, `impact` doesn't list it and `coverage` doesn't count it. If `check` skips more non-text files than you expect, look for one and save it as UTF-8. A file that stops being text on a branch is omitted from `impact`, like a deleted file.

## Special files

Anything that isn't a regular file, a folder or a symlink (such as a named pipe) is reported as unreadable without ever being opened, because opening it could block forever.

## Citations and lists

A citation starts with `§` or `§§` followed by a number, and `precedent` reads every number in a list.

- Numbers can be joined by `,`, `and`, `or`, `&`, `, and` or `, or`, with at most one space (or no-break space) on each side. `+` joins only numbers that each have their own `§`.
- A number with its own `§` always counts, as in `§1, §2 and §3`.
- After `§§`, bare numbers count too, as in `§§1, 2 and 9`.
- After a single `§`, bare numbers count in a range such as `§4-6`, or in a list that ends the line or is closed by punctuation.
- Closing punctuation (with at most one space before it) is `.` `;` `!` `?` `…` `)` `]` `}` `|` `*` `_` `~`, an em dash, a quote mark, a backtick, `-->` or a closing tag such as `</b>`. `|` allows any number of spaces so a padded table cell ends a list.
- Punctuation that does not close a list includes `,`, `:`, opening tags like `<br>`, spaced `-` or `–`, a mark opening the next word after a space (`§3, 5 *minutes*`) or a mark with a number right behind it (`§3, 5~10 minutes`). Those cite only `§3`.
- A range uses `-` or `–` with no spaces (after `§§`, one space on each side is allowed). An em dash is never a range.
- A range counts every integer from start to end when both have one to three digits, no leading zero and the end is higher (`§4-6` counts as three citations). Otherwise only the two written numbers count.
- A bare number is skipped if it has four or more digits, or is part of a date, a time, a fraction, a decimal written with a point, a percentage or a word like `5th`.
- A number followed by a dot and a digit, such as `§4.2`, cites decision 4 when decision 4 exists, and is ignored (neither reported nor counted) when it doesn't. The `.2` is skipped and the list continues, so in `§4.2 and §9` a missing 9 is still an error.
- Numbers inside a range inherit that dotted behaviour when either end has a dot, as in `§3.1-§5.2`.
- A list right after an RFC number belongs to that RFC, so `RFC 0012 §2 and §4` cites no decision, while `RFC 0012, §4` cites decision 4 because the comma comes before the first `§`. In records, a code span between an RFC number and its section is blanked, so ``RFC 6761 `x` §4`` cites no decision; in code, backticks aren't blanked, so it cites decision 4.
- `§ 7` (one sign followed by a space) is legal section notation and isn't a citation.

Known edge cases:

- `§1, 2 and 9 say` cites only `§1`. Write `§§1, 2 and 9` or `§1, §2 and §9`.
- A full stop closes a list even when it starts the next word, so `§3, 5 .py files` cites 5.
- A list ends at the end of its line, so a bare number on the next line isn't read.
- A comma always separates, so `§§1, 2,5 litres` cites 2 and 5, `§§1, 10,000 loans` cites 10 and 000 and `§3, 10,000.` cites 3, 10 and 000.
- `§§1 to 9` cites only `§1`. Write `§§1-9`.
- `§§3 and 4, 5 minutes` cites 5, `§§3, 5-day loans` cites 5 and `§§ 7-8` is read as decisions 7 and 8.
- `§4.2-6` cites only 4. Write `§4-6`.
- `§3.5` cites decision 3 when decision 3 exists, even when it means a section of a standard (and marks it tested in a test file). When no decision 36 exists, a mistyped `§36.2` isn't reported.
- When a branch removes decision 63, `impact` still lists places that say `§63.2`. After that branch merges, nothing does.
- A law written as `§5(n)` is read as decision 5. Write `§ 5(n)` with a space instead.
- An RFC list ends at `/`, `to`, `;` or a spaced dash, so in `RFC 6761 §4/§9`, `§4 to §9` and `§4 – §9`, the second number is read as this repo's decision.
- A short date reads as a range: `§9, 16-08` cites 9, 16 and 08, and `§9-16-08` cites 9 to 16 and 08.
- After `§§`, a spaced dash still forms a range, so `§§1, 2 - 5 loans` cites 1 to 5.
- Bold or a link around each number, as in `**§4**–**§6**`, cites the two ends and not the middle.
- A range in a test counts for every decision in it in `coverage`, and can mark a `**No test:**` line out of date.

## What `check` counts

`check` prints how many files and citations it found under each listed path or test pattern, what it ignored and what it left out (files matched by `.gitignore`, non-text files, symlinks to folders and non-RFC files inside `rfcs`).

- Every citation counts, including two on the same line, except dotted numbers whose decision doesn't exist.
- A file under two listed paths, or under a code path and a test pattern, counts under both.
- Draft, refused and unknown-status RFCs add no citations, and unreadable files have no count.
