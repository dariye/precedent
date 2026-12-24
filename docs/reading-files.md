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

## What `check` counts

`check` prints how many files it read under each listed path, and what it ignored. It counts what it left out: files named by `.gitignore`, files that aren't text, links to folders, and, when an `rfcs` folder is listed, files left out because they are in it.

Beside each path it scanned, `check` prints how many citations it found there, 0 included. Every citation counts, two on one line as two. Draft and refused RFCs, and those with an unknown status, add none, and a file that couldn't be read has no count.
