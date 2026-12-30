# Reading files

Rules live in [PRODUCT.md](../PRODUCT.md). Exact file discovery, text handling, and citation parsing rules follow.

## Which files are read

Every file in a listed folder is read, including hidden files, except:

- `.git` and `.beads` (folder or file)
- paths in `ignore` in `precedent.toml`
- files matched by the repo's own `.gitignore` files

The `rules` file, `decisions` file, and `rfcs` folder in `precedent.toml` are always read, even if covered by `ignore`.

Parent `.gitignore` files, global ignore files, `.git/info/exclude`, and `.ignore` files are ignored.

## Each file is read once

Each file is classified once as its most specific kind. The `rules` file, `decisions` file, and everything inside `rfcs` never count as code or tests, even when inside a listed code or test folder.

## Tests beside the code

An item in `tests` containing `*` and no `/` is a filename pattern (for example `tests = ["tests", "*_test.go"]`). Any file under `code` whose filename matches is treated as a test.

- `*` matches zero or more characters. `?`, `[`, and `{` are literal.
- Matching is case-sensitive against the filename only. Folder names never match; list folders like `src/__tests__` by path.
- For a symlink to a file, the symlink's own name is matched.
- Files excluded by `ignore` or `.gitignore` are skipped.
- A pattern that matches no file, is only `*`, or has no `code` path to search is an error.
- A root file or folder with `*` in its name cannot be listed under `tests`.

Root test files match only when `code` includes `.`. Inline tests inside a source file (as in Rust) do not count as test files.

## Links

Symlinks to folders are not followed. A broken symlink in a listed folder is reported as an unreadable file at the symlink path.

## What counts as text

- Files with a zero byte or invalid UTF-8 (such as PDFs, images, or keys) are skipped and counted.
- In the `rules` file, `decisions` file, RFC files, and RFC index, zero bytes or invalid UTF-8 are errors.
- One leading byte order mark (BOM) is stripped.
- In the `rules` file, `decisions` file, RFC files, and RFC index, an unfinished merge is reported as one error: a line starting with `<<<<<<< `, followed by `=======`, followed by a line starting with `>>>>>>> `. A first marker inside fenced code is treated as an example, so conflicts wholly inside code blocks are not reported.

Trade-off: source files in non-UTF-8 encodings (such as Latin-1) are skipped. Citations in them are not checked, listed by `impact`, or counted by `coverage`. A file that becomes non-text on a branch is omitted from `impact`, like a deleted file.

## Special files

Anything other than a regular file, folder, or symlink (such as a named pipe) is reported as unreadable without being opened.

## Citations and lists

A citation starts with `§` or `§§` followed by a number. Every number in a list is read.

- Separators: `,`, `and`, `or`, `&`, or `, and` / `, or`, with at most one space (or no-break space) on each side. `+` joins only numbers that each have `§`.
- A number with its own `§` always counts (`§1, §2 and §3`).
- After `§§`, bare numbers count (`§§1, 2 and 9`).
- After a single `§`, bare numbers count in a range (`§4-6`) or in a list that ends the line or is closed by punctuation.
- Closing punctuation (with at most one space before it): `.` `;` `!` `?` `…` `)` `]` `}` `|` `*` `_` `~`, an em dash, a quote mark, a backtick, `-->`, or a closing tag like `</b>`. `|` allows any number of spaces for padded table cells.
- Non-closing punctuation: `,`, `:`, opening tags like `<br>`, spaced `-` or `–`, a mark opening the next word after a space (`§3, 5 *minutes*`), or a mark followed immediately by a number (`§3, 5~10 minutes`). Those cite only `§3`.
- A range uses `-` or `–` with no spaces (after `§§`, one space on each side is allowed). An em dash is never a range.
- A range expands every integer from start to end when both have 1 to 3 digits, no leading zero, and end > start (`§4-6` counts as 3 citations). Otherwise only the two endpoints count.
- A bare number is skipped if it has 4+ digits or is part of a date, time, fraction, decimal point number, percentage, or word like `5th`.
- A dotted number like `§4.2` cites decision 4 when decision 4 exists, and is ignored (neither reported nor counted) when it does not. The `.2` is skipped and the list continues (`§4.2 and §9` still flags a missing 9).
- Interior numbers of a range inherit dotted handling when either endpoint is dotted (`§3.1-§5.2`).
- A list immediately after an RFC number belongs to that RFC (`RFC 0012 §2 and §4` cites no decision; `RFC 0012, §4` cites decision 4 because of the comma). In records, a code span between an RFC number and `§` is blanked (``RFC 6761 `x` §4`` cites no decision); in code, backticks are not blanked so it cites decision 4.
- `§ 7` (one sign followed by a space) is legal section notation and is not a citation.

Known edge cases:

- `§1, 2 and 9 say` cites only `§1`. Write `§§1, 2 and 9` or `§1, §2 and §9`.
- A period closes a list even before a filename: `§3, 5 .py files` cites 5.
- Lists stop at line breaks; bare numbers on the next line are ignored.
- Commas always separate: `§§1, 2,5 litres` cites 2 and 5; `§§1, 10,000 loans` cites 10 and 000; `§3, 10,000.` cites 3, 10, and 000.
- `§§1 to 9` cites only `§1`. Write `§§1-9`.
- `§§3 and 4, 5 minutes` cites 5; `§§3, 5-day loans` cites 5; `§§ 7-8` cites 7 and 8.
- `§4.2-6` cites only 4. Write `§4-6`.
- `§3.5` cites decision 3 when decision 3 exists (and marks it tested in a test file). When no decision 36 exists, a mistyped `§36.2` is ignored.
- When a branch deletes decision 63, `impact` still lists `§63.2`; after merging, nothing does.
- `§5(n)` cites decision 5. Write `§ 5(n)` with a space for legal citations.
- An RFC list stops at `/`, `to`, `;`, or a spaced dash, so in `RFC 6761 §4/§9`, `§4 to §9`, and `§4 – §9`, the second number counts as a repo decision.
- Short dates parse as ranges: `§9, 16-08` cites 9, 16, and 08; `§9-16-08` cites 9 to 16 and 08.
- After `§§`, a spaced dash still forms a range (`§§1, 2 - 5 loans` cites 1 to 5).
- Formatting around each number (`**§4**–**§6**`) cites the endpoints, not the middle.
- A range in a test covers every decision in it for `coverage` and can mark `**No test:**` out of date.

## What `check` counts

`check` reports how many files and citations it found under each listed path or test pattern, what it ignored, and what it skipped (`.gitignore` matches, non-text files, folder symlinks, and non-RFC files inside `rfcs`).

- Every citation counts, including duplicates on the same line, except dotted numbers whose decision does not exist.
- A file matching two listed paths, or a code path and a test pattern, counts under both.
- Draft, refused, and unknown-status RFCs contribute 0 citations; unreadable files have no count.
