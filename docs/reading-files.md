# Reading files

How `precedent` reads a repo. [PRODUCT.md](../PRODUCT.md) has the rules. This page has the detail.

## Which files are read

Every file in a listed folder is read, hidden files too, except:

- `.git` and `.beads`, whether a folder or a file
- the `ignore` paths in `precedent.toml`
- files named by the repo's own `.gitignore` files

The rules file, the decisions file and the `rfcs` folder listed in `precedent.toml` are read even when an `ignore` path covers them.

Only the repo's own `.gitignore` files count. A parent folder's `.gitignore`, your global ignore file, `.git/info/exclude` and `.ignore` files change nothing.

## Each file is read once

A file is read once, as its most specific kind. The rules file, the decisions file and everything in the `rfcs` folder never count as code or tests, even when a listed folder holds them.

## Tests beside the code

An item in `tests` with a `*` and no `/` is a file name pattern, as in `tests = ["tests", "*_test.go"]`. Every file under the `code` paths whose name matches is a test.

- `*` stands for any characters, or none. Nothing else is special, so `?`, `[` and `{` are ordinary characters.
- The pattern is compared with the file's name, in the case it is written. A folder's name never counts, so list a folder such as `src/__tests__` by its path.
- For a link to a file, the link's own name is compared.
- Files that `ignore` or `.gitignore` leaves out aren't matched.
- A pattern that matches no file is an error, and so is one that is only `*`, or one with no `code` path to look in.
- A file or folder at the root with a `*` in its own name can't be listed under `tests`.

Test files at the root count only when `code` covers the root, as in `code = ["."]`. Tests written inside a code file, as in Rust, don't count.

## Links

A link to a folder isn't followed. A broken link in a listed folder is a file that can't be read, and is reported at the link.

## What counts as text

- A file with a zero byte, or one that isn't valid UTF-8, isn't text. It is skipped and counted. PDFs, images and keys are the usual ones.
- In the rules file, the decisions file, the RFC files and the RFC index, both are errors.
- One leading byte order mark is ignored.
- In the rules file, the decisions file, the RFC files and the RFC index, an unfinished merge is one error too: a line starting `<<<<<<< `, then a line `=======`, then a line starting `>>>>>>> `. A first marker in fenced code is an example, so a conflict shown in a code block doesn't count. A conflict wholly inside a code block can't be told from an example, and isn't found.

What this costs: a source file saved in an older encoding, such as Latin-1, isn't read either. A wrong citation in it isn't reported, `impact` doesn't list it, and `coverage` doesn't count it. If `check` leaves out more files that aren't text than you expect, look for one and save it as UTF-8. A file that stops being text on a branch isn't listed by `impact`, like a file that was deleted.

## Special files

Anything that isn't a regular file, a folder or a link, such as a named pipe, is a file that can't be read. It is reported without being opened, because opening it could block for ever.

## Citations and lists

A citation is `§7`, or two signs and a number. Every number in a list is read.

- Numbers are joined by a comma, `and`, `or`, `&`, or a comma with `and` or `or`, with at most one space on each side. A no-break space counts as a space. A `+` joins only numbers that have their own sign.
- A number with its own `§` always goes on the list, as in `§1, §2 and §3`.
- After `§§`, bare numbers go on the list too, as in `§§1, 2 and 9`.
- After a single `§`, bare numbers count in a range such as `§4-6`, or in a list that ends the line or is closed by punctuation.
- What closes such a list: `.` `;` `!` `?` `…` `)` `]` `}` `|` `*` `_` `~`, an em dash, a quote mark, a backtick, `-->` or a closing tag such as `</b>`, with at most one space before it. A `|` may have any number, so a padded table cell ends a list.
- What doesn't: a comma, a colon, `<br>` or another opening tag, and a spaced `-` or `–`. Nor does a mark that opens the next word after a space, as in `§3, 5 *minutes*`, or one with a number right behind it, as in `§3, 5~10 minutes`. Each of these cites only `§3`.
- A range is `-` or `–` with no spaces. After `§§`, one space on each side is allowed. An em dash is never a range.
- A range counts every number from the first to the last, when both have one to three digits, no leading zero and the last is higher. Otherwise only the two written numbers count. A range counts once for each number in it, so `§4-6` is three.
- A bare number isn't part of a list when it has four or more digits, or is part of a date, a time, a fraction, a decimal written with a point, a percentage or a word such as `5th`.
- A number followed by a dot and a digit, as in `§4.2`, cites decision 4 when there is one. When there isn't, `check` neither reports nor counts it. The `.2` is skipped, so the list goes on after it, and each number is judged by itself: in `§4.2 and §9`, a missing 9 is an error.
- A number only inside a range is treated as if it had a dot when either end has one, as in `§3.1-§5.2`.
- A list right after an RFC number belongs to the RFC, so `RFC 0012 §2 and §4` cites no decision. `RFC 0012, §4` cites decision 4, because the comma comes before the first sign. In a record, a code span between an RFC number and its section changes nothing, so ``RFC 6761 `x` §4`` cites no decision. In code, where backticks aren't blanked, the same words cite decision 4.
- One sign and a space, as in `§ 7`, is how laws are written, and isn't a citation.

What this costs:

- `§1, 2 and 9 say` cites only `§1`. Write `§§1, 2 and 9` or `§1, §2 and §9`.
- A full stop closes a list even when it starts the next word, so `§3, 5 .py files` cites 5.
- A list ends at the end of its line, so a bare number on the next line isn't read.
- A comma always separates, so a decimal comma reads as two numbers: `§§1, 2,5 litres` cites 2 and 5, and `§§1, 10,000 loans` cites 10 and 000. After a single `§` it happens when the list is closed, so `§3, 10,000.` cites 3, 10 and 000.
- `§§1 to 9` cites only `§1`. Write `§§1-9`.
- `§§3 and 4, 5 minutes` cites 5, so does `§§3, 5-day loans`, and a law written `§§ 7-8` is read as decisions 7 and 8.
- `§4.2-6` cites only 4. Write `§4-6`.
- `§3.5` cites decision 3 where there is one, even when it means a section of a standard. In a test, that marks decision 3 as tested. Where there is no decision 3, nothing is said, so a mistyped `§36.2` isn't reported.
- When a branch removes decision 63, `impact` lists the places that say `§63.2`. After that branch is merged, nothing does.
- A law cited as `§5(n)` is read as decision 5. Write `§ 5(n)`, with a space.
- An RFC's list ends at `/`, `to`, `;` or a spaced dash, so in `RFC 6761 §4/§9`, `§4 to §9` and `§4 – §9` after it, the second number is read as this repo's decision.
- A short date reads as a range: `§9, 16-08` cites 9, 16 and 08, and `§9-16-08` cites 9 to 16 and 08.
- After `§§`, a spaced dash that is only a pause still makes a range, so `§§1, 2 - 5 loans` cites 1 to 5.
- Bold or a link around each number, as in `**§4**–**§6**`, cites the two ends and not the middle.
- A range in a test counts for every decision in it in `coverage`, and can mark a `**No test:**` line out of date.

## What `check` counts

`check` prints how many files it read under each listed path, and what it ignored. It counts what it left out: files named by `.gitignore`, files that aren't text, links to folders, and, when an `rfcs` folder is listed, files left out because they are in it.

Beside each path it scanned, `check` prints how many citations it found there, 0 included. Every citation counts, two on one line as two, except a number with a dot whose decision doesn't exist. A pattern in `tests` is shown like a path, with its own counts. A file under two listed paths, or under a code path and a pattern, counts under both. Draft and refused RFCs, and those with an unknown status, add none, and a file that couldn't be read has no count.
