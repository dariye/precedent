# Reading files

How `precedent` reads a repo. [PRODUCT.md](../PRODUCT.md) has the rules. This page has the detail.

## Which files are read

Every file in a listed folder is read, hidden files too, except:

- `.git`, whether it is a folder or a file
- the `ignore` paths in `precedent.toml`
- files named by the repo's own `.gitignore` files

Only the repo's own `.gitignore` files count. A parent folder's `.gitignore`, your global ignore file, `.git/info/exclude` and `.ignore` files change nothing.

## Each file is read once

A file is read once, as its most specific kind. The rules file, the decisions file and everything in the `rfcs` folder never count as code or tests, even when a listed folder holds them.

## Links

A link to a folder isn't followed. A broken link in a listed folder is a file that can't be read, and is reported at the link.

## What counts as text

- A file with a zero byte isn't text. It is skipped, except in the rules file, the decisions file, the RFC files and the RFC index, where it is an error.
- Text that isn't valid UTF-8 is an error. One leading byte order mark is ignored.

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
- The `.2` in `§4.2` is skipped, so the list goes on after it.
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
- `§3.5` cites decision 3.
- An RFC's list ends at `/`, `to`, `;` or a spaced dash, so in `RFC 6761 §4/§9`, `§4 to §9` and `§4 – §9` after it, the second number is read as this repo's decision.
- A short date reads as a range: `§9, 16-08` cites 9, 16 and 08, and `§9-16-08` cites 9 to 16 and 08.
- After `§§`, a spaced dash that is only a pause still makes a range, so `§§1, 2 - 5 loans` cites 1 to 5.
- Bold or a link around each number, as in `**§4**–**§6**`, cites the two ends and not the middle.
- A range in a test counts for every decision in it in `coverage`, and can mark a `**No test:**` line out of date.

## What `check` counts

`check` prints how many files it read under each listed path, and what it ignored. It counts what it left out: files named by `.gitignore`, files that aren't text, links to folders, and, when an `rfcs` folder is listed, files left out because they are in it.

Beside each path it scanned, `check` prints how many citations it found there, 0 included. Every citation counts, two on one line as two. Draft and refused RFCs, and those with an unknown status, add none, and a file that couldn't be read has no count.
