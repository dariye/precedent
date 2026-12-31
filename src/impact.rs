//! `impact`: what to reread. Every place citing a decision, so someone can check that it still
//! holds, the open beads that cite it (§14), and the decisions cited by what the branch changed (§11).

use crate::beads::{self, Bead};
use crate::citations::Cited;
use crate::config;
use crate::files;
use crate::git::{self, Then};
use crate::records::{self, Decision};
use crate::repo::{self, Decoded, Kind, Repo, RfcFolder};
use crate::report::{self, Numbered};
use crate::style::{self, COMMAND, HEADING, PLAIN, QUIET, paint, visible};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The groups places are listed under, in this order.
const GROUPS: [&str; 3] = ["code", "tests", "records"];

/// A line that cites a decision: its group, file and line. One line is one place. Line 0 stands
/// for the whole file.
type Place<'a> = (&'static str, &'a str, usize);

fn group(kind: Kind) -> &'static str {
    match kind {
        Kind::Code => GROUPS[0],
        Kind::Test => GROUPS[1],
        Kind::Rules | Kind::Decisions | Kind::Rfc => GROUPS[2],
    }
}

/// Every place citing the decision. An entry naming its own number isn't one.
fn places<'a>(repo: &'a Repo, number: &str, entries: &[Numbered]) -> BTreeSet<Place<'a>> {
    let own: Vec<(usize, usize)> = entries
        .iter()
        .filter(|n| n.number == number)
        .flat_map(|n| n.entries.iter().map(|d| (d.line, d.end_line)))
        .collect();
    repo.citations
        .iter()
        .filter(|c| matches!(&c.cited, Cited::Decision(n) if n == number))
        .filter(|c| {
            c.kind != Kind::Decisions
                || !own
                    .iter()
                    .any(|&(first, last)| (first..=last).contains(&c.line))
        })
        .map(|c| (group(c.kind), &*c.file, c.line))
        .collect()
}

/// The places under their group names, each as file and line, or the file alone, followed by any
/// open beads under `open work`.
fn listed(places: &BTreeSet<Place>, beads: &[Bead]) -> Vec<String> {
    let mut out = Vec::new();
    for group in GROUPS {
        let mut under = places.iter().filter(|p| p.0 == group).peekable();
        if under.peek().is_some() {
            out.push(paint(QUIET, format!("  {group}")));
        }
        out.extend(under.map(|&(_, file, line)| {
            let place = match line {
                0 => file.to_string(),
                _ => format!("{file}:{line}"),
            };
            format!("    {}", visible(&place))
        }));
    }
    if !beads.is_empty() {
        out.push(paint(QUIET, "  open work"));
        out.extend(beads.iter().map(|b| {
            format!(
                "    {}  {}",
                visible(&b.id),
                style::numbers(PLAIN, &visible(&b.title))
            )
        }));
    }
    out
}

/// The number in `7` or `§7`.
fn number(asked: &str) -> Result<&str, String> {
    let number = asked.strip_prefix('§').unwrap_or(asked);
    if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "\"{asked}\" isn't a decision number. Write it as in precedent impact 7."
        ));
    }
    Ok(number)
}

/// The places citing one decision, changed or not, and any open beads citing it. It needs no git.
fn one(root: &Path, repo: &Repo, entries: &[Numbered], asked: &str) -> Result<Vec<String>, String> {
    let number = number(asked)?;
    let path = &repo.decisions_path;
    let Some(decision) = entries.iter().find(|n| n.number == number) else {
        return Err(if entries.is_empty() {
            report::no_entries(path)
        } else {
            format!("{path} has no entry {number}. Use a number from one of its headings.")
        });
    };
    let places = places(repo, number, entries);
    let open_work = beads::for_decisions(root, &[number]);
    let beads = open_work
        .by_decision
        .get(number)
        .map_or(&[][..], Vec::as_slice);
    let heading = format!("§{number}: {}", visible(decision.title));
    let mut out = vec![style::numbers(HEADING, &heading)];
    if places.is_empty() && beads.is_empty() {
        out.push("  Nothing cites it yet.".to_string());
    }
    out.extend(listed(&places, beads));
    out.extend(open_work.note);
    Ok(out)
}

/// The decisions at the base. A note says why there are none, when that isn't plain.
struct Before {
    entries: Vec<Decision>,
    note: Option<String>,
    /// Where the rules file was.
    rules: Option<String>,
}

fn none_because(why: &str) -> Before {
    Before {
        entries: Vec::new(),
        note: Some(format!(
            "That commit {why}, so every decision is listed as added."
        )),
        rules: None,
    }
}

/// `link` is the path that was a link: the file asked for, or a folder above it.
fn linked(link: &str, asked: &str, base: &git::Base) -> String {
    let (what, real) = if link == asked {
        ("the text it held then", "the real file")
    } else {
        ("what was under it", "a real folder")
    };
    format!(
        "{link} is a link at {}, so {what} can't be read. Put {real} at that path on {main}, merge {main} into this branch, then run this again.",
        base.short(),
        main = base.main
    )
}

/// Reads the base's decisions, from where the base's own `precedent.toml` says they were. A base
/// without them counts as having none. A base that can't be read is an `Err`, not the same thing.
fn before(root: &Path, base: &git::Base) -> Result<Before, String> {
    let unusable = "has a precedent.toml that can't be used";
    let config = match git::read(root, &base.commit, "precedent.toml")? {
        Then::Missing => return Ok(none_because("has no precedent.toml")),
        Then::Link(at) => return Err(linked(&at, "precedent.toml", base)),
        Then::File(bytes) => match repo::decode(bytes) {
            Decoded::Text(text) => config::parse(&text).ok(),
            _ => None,
        },
    };
    let Some(config) = config else {
        return Ok(none_because(unusable));
    };
    let path = repo::shown(&config.decisions);
    let rules = config.rules.as_ref().map(repo::shown);
    let why = match git::read(root, &base.commit, &path)? {
        Then::Missing => {
            return Ok(Before {
                rules,
                ..none_because("has no decisions file")
            });
        }
        Then::Link(at) => return Err(linked(&at, &path, base)),
        Then::File(bytes) => match repo::decode(bytes) {
            Decoded::Text(text) => {
                return Ok(Before {
                    entries: records::decisions(&text),
                    note: None,
                    rules,
                });
            }
            Decoded::NotText => "it has a zero byte, so it isn't text".to_string(),
            Decoded::NotUtf8 => repo::NOT_UTF8.to_string(),
            Decoded::Failed(why) => why,
        },
    };
    Err(format!(
        "can't read {path} as it was at {}: {why}. Fix the file on {main}, merge {main} into this branch, then run this again.",
        base.short(),
        main = base.main
    ))
}

/// An entry's text with each run of white space as one space, so only other changes count (§11).
fn words(decision: &Numbered) -> String {
    let words: Vec<&str> = decision
        .entries
        .iter()
        .flat_map(|d| d.text.split_whitespace())
        .collect();
    words.join(" ")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Changed,
    Added,
    Gone,
}

/// The decisions that differ, in the order of the decisions file, with those that are gone last.
fn changes<'a>(
    now: &'a [Numbered<'a>],
    before: &'a [Numbered<'a>],
) -> Vec<(Change, &'a Numbered<'a>)> {
    let find = |list: &'a [Numbered<'a>], number: &str| list.iter().find(|n| n.number == number);
    let mut out: Vec<_> = now
        .iter()
        .filter_map(|n| match find(before, n.number) {
            None => Some((Change::Added, n)),
            Some(old) => (words(old) != words(n)).then_some((Change::Changed, n)),
        })
        .collect();
    out.extend(
        before
            .iter()
            .filter(|old| find(now, old.number).is_none())
            .map(|old| (Change::Gone, old)),
    );
    out
}

/// What happened to the decisions in the first list, in one word for all of them.
fn verb(changes: &[(Change, &Numbered)]) -> &'static str {
    if changes.iter().all(|(c, _)| *c == Change::Added) {
        "added"
    } else {
        "changed"
    }
}

/// How many decisions, in how many places, and what to do about them.
fn total(changes: &[(Change, &Numbered)], places: usize, open_work: bool) -> String {
    let count = report::count(changes.len(), "decision");
    let found = format!("{count} {}", verb(changes));
    match places {
        0 if open_work => format!("{found}, cited in no file yet. Check the open work."),
        0 => format!("{found}, cited nowhere yet."),
        1 => format!("{found}, cited in 1 place. Check that it still holds."),
        _ => format!("{found}, cited in {places} places. Check that each place still holds."),
    }
}

/// A line with each run of white space as one space.
fn spaced(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Which lines of a changed record to count: those that aren't lines of it as it was at the base.
/// `None` counts them all, for a record with no earlier copy that can be read as text. `was_at` is
/// tried before the record's own path.
fn new_lines(
    root: &Path,
    base: &git::Base,
    file: &str,
    was_at: Option<&str>,
) -> Result<Option<BTreeSet<usize>>, String> {
    let Ok(Decoded::Text(now)) = fs::read(root.join(file)).map(repo::decode) else {
        return Ok(None);
    };
    for path in was_at.into_iter().chain([file]) {
        let Then::File(bytes) = git::read(root, &base.commit, path)? else {
            continue;
        };
        let Decoded::Text(old) = repo::decode(bytes) else {
            return Ok(None);
        };
        let old: BTreeSet<String> = old.lines().map(spaced).collect();
        let lines = now.lines().enumerate();
        return Ok(Some(
            lines
                .filter(|(_, line)| !old.contains(&spaced(line)))
                .map(|(i, _)| i + 1)
                .collect(),
        ));
    }
    Ok(None)
}

/// The second list, and the numbers of the decisions in it.
struct Reread<'a> {
    numbers: Vec<&'a str>,
    lines: Vec<String>,
}

/// The second list: each decision cited by what the branch changed, with where. `first` holds the
/// numbers already listed, which aren't listed again. When it lists any, its last line says what to
/// do.
fn reread<'a>(
    root: &Path,
    repo: &Repo,
    entries: &[Numbered<'a>],
    base: &git::Base,
    rules_was_at: Option<&str>,
    first: &BTreeSet<&str>,
) -> Result<Reread<'a>, String> {
    let cites: Vec<_> = repo
        .citations
        .iter()
        .filter(|c| c.kind != Kind::Decisions)
        .filter_map(|c| match &c.cited {
            Cited::Decision(n) if !first.contains(n.as_str()) => Some((n.as_str(), c)),
            _ => None,
        })
        .collect();
    let files = cites.iter().map(|(_, c)| &*c.file).collect();
    let changed = git::changed(root, &base.commit, &files)?;
    let mut lines = BTreeMap::new();
    let mut found: BTreeMap<&str, BTreeSet<Place>> = BTreeMap::new();
    for (number, c) in cites {
        let file: &str = &c.file;
        let Some(reaches) = changed.get(file) else {
            continue;
        };
        let line = match c.kind {
            // Code and tests count whole.
            Kind::Code | Kind::Test => 0,
            Kind::Rules | Kind::Decisions | Kind::Rfc => {
                if !lines.contains_key(file) {
                    // For a link, the old text is its target's.
                    let rules_were = rules_was_at.filter(|_| c.kind == Kind::Rules);
                    let was_at = reaches.as_deref().or(rules_were);
                    lines.insert(file, new_lines(root, base, file, was_at)?);
                }
                if lines[file].as_ref().is_some_and(|l| !l.contains(&c.line)) {
                    continue;
                }
                c.line
            }
        };
        found
            .entry(number)
            .or_default()
            .insert((group(c.kind), file, line));
    }

    // In the order of the decisions file. A number with no entry is `check`'s to report.
    let found: Vec<(&Numbered, &BTreeSet<Place>)> = entries
        .iter()
        .filter_map(|n| Some((n, found.get(n.number)?)))
        .collect();
    if found.is_empty() {
        let none = if first.is_empty() {
            "Nothing this branch changed cites a decision."
        } else {
            "What this branch changed cites no other decision."
        };
        return Ok(Reread {
            numbers: Vec::new(),
            lines: vec![String::new(), none.to_string()],
        });
    }
    let one = found.len() == 1;
    let mut out = vec![
        String::new(),
        if one {
            "This branch changed places that cite this decision, and the decision stayed as it was:"
        } else {
            "This branch changed places that cite these decisions, and the decisions stayed as they were:"
        }
        .to_string(),
        String::new(),
    ];
    for (decision, places) in &found {
        let choice = decision.entries[0].choice.as_ref();
        let choice = choice.map_or_else(String::new, |c| format!(": {}", visible(c)));
        let title = visible(decision.title);
        let heading = format!("§{}: {title}{choice}", decision.number);
        out.push(style::numbers(HEADING, &heading));
        out.extend(listed(places, &[]));
    }
    out.push(String::new());
    out.push(format!(
        "{} to reread. Check that each change still does what {}.",
        report::count(found.len(), "decision"),
        if one { "it says" } else { "they say" }
    ));
    Ok(Reread {
        numbers: found.iter().map(|(d, _)| d.number).collect(),
        lines: out,
    })
}

/// The numbers of both lists, one line each. They go first and again before the last line that
/// counts decisions, so that output cut to its first or last lines still names every one (§11).
fn numbers(changes: &[(Change, &Numbered)], reread: &[&str]) -> Vec<String> {
    let line = |label: &str, numbers: Vec<&str>| {
        let numbers: Vec<String> = numbers.iter().map(|n| format!("§{n}")).collect();
        (!numbers.is_empty())
            .then(|| style::numbers(PLAIN, &format!("{label}: {}", numbers.join(", "))))
    };
    let changed = changes.iter().map(|(_, d)| d.number).collect();
    let label = if verb(changes) == "added" {
        "Added"
    } else {
        "Changed"
    };
    [line(label, changed), line("To reread", reread.to_vec())]
        .into_iter()
        .flatten()
        .collect()
}

/// Whether there is no work to compare: HEAD is the base, and no listed file differs from it.
fn nothing_to_compare(root: &Path, repo: &Repo, base: &git::Base) -> Result<bool, String> {
    let config = &repo.config;
    let listed: Vec<PathBuf> = [&config.rules, &config.rfcs]
        .into_iter()
        .flatten()
        .chain([&config.decisions])
        .chain(config.code.iter().flatten())
        .chain(config.tests.iter().flatten())
        .filter(|l| !files::is_pattern(&l.path))
        .map(|l| files::normal(&l.path))
        .chain([PathBuf::from("precedent.toml")])
        .collect();
    let ignored: Vec<PathBuf> = config
        .ignore
        .iter()
        .flatten()
        .map(|l| files::normal(&l.path))
        .collect();
    let mut now: BTreeSet<String> = files::scan(root, &listed, &ignored)
        .files
        .iter()
        .map(|f| f.to_string_lossy().into_owned())
        .collect();
    // Records are also read by their own paths, through a linked folder or where git ignores them.
    now.extend(repo.rules.iter().map(|r| r.path.clone()));
    if let RfcFolder::Read { rfcs, .. } = &repo.rfcs {
        now.extend(rfcs.iter().map(|r| r.path.clone()));
        let index = format!("{}/README.md", repo.rfcs_path);
        if root.join(&index).exists() {
            now.insert(index);
        }
    }
    git::untouched(root, base, now, |path| {
        listed.iter().any(|l| path.starts_with(l)) && !ignored.iter().any(|i| path.starts_with(i))
    })
}

/// The places citing each decision this branch changed, then the decisions cited by what else it
/// changed.
fn branch(root: &Path, repo: &Repo, entries: &[Numbered]) -> Result<Vec<String>, String> {
    let base = git::base(root)?;
    let before = before(root, &base)?;
    let old = report::numbered(&before.entries);
    let changes = changes(entries, &old);

    let mut out = vec![format!(
        "Compared with {}, where this branch left {}.",
        base.short(),
        visible(&base.main)
    )];
    out.extend(before.note.clone());
    if let Some(first) = entries.first()
        && changes.is_empty()
        && nothing_to_compare(root, repo, &base)?
    {
        out.push(String::new());
        out.push(format!(
            "Nothing to compare: none of the files precedent reads has changed since that commit. To see what cites a decision, run {}.",
            paint(COMMAND, format!("precedent impact {}", first.number))
        ));
        return Ok(out);
    }
    let open_work = if changes.is_empty() {
        beads::OpenWork::default()
    } else {
        let wanted: Vec<&str> = changes.iter().map(|(_, d)| d.number).collect();
        beads::for_decisions(root, &wanted)
    };
    out.extend(open_work.note);
    // Where the numbers go once both lists are known.
    let after_base = out.len();
    // Distinct across decisions: one line citing two of them is one place to check.
    let mut all: BTreeSet<Place> = BTreeSet::new();
    let mut any_beads = false;
    for (change, decision) in &changes {
        let number = decision.number;
        let what = match change {
            Change::Changed => " changed:",
            Change::Added => " added:",
            Change::Gone => " is gone:",
        };
        out.push(String::new());
        let heading = format!("§{number}{what} {}", visible(decision.title));
        out.push(style::numbers(HEADING, &heading));
        let places = places(repo, number, entries);
        let beads = open_work
            .by_decision
            .get(number)
            .map_or(&[][..], Vec::as_slice);
        if !beads.is_empty() {
            any_beads = true;
        }
        out.extend(listed(&places, beads));
        let cited = places.len() + beads.len();
        if cited == 0 {
            out.push("  Nothing cites it yet.".to_string());
        } else if *change == Change::Gone {
            out.push(if cited == 1 {
                "  Point it at another decision.".to_string()
            } else {
                "  Point these at another decision.".to_string()
            });
        }
        all.extend(places);
    }
    // Where the second copy goes, when the first list is all there is.
    let mut instruction = None;
    if !changes.is_empty() {
        out.push(String::new());
        instruction = Some(out.len());
        out.push(total(&changes, all.len(), any_beads));
    }
    if entries.is_empty() {
        out.push(String::new());
        out.push(report::no_entries(&repo.decisions_path));
    } else if changes.is_empty() {
        out.push(String::new());
        out.push("No decision changed.".to_string());
    }
    let mut to_reread = Vec::new();
    if !entries.is_empty() {
        let first = changes.iter().map(|(_, d)| d.number).collect();
        let rules_was_at = before.rules.as_deref();
        let second = reread(root, repo, entries, &base, rules_was_at, &first)?;
        out.extend(second.lines);
        if !second.numbers.is_empty() {
            instruction = Some(out.len() - 1);
        }
        to_reread = second.numbers;
    }
    let named = numbers(&changes, &to_reread);
    if let Some(at) = instruction {
        out.splice(at..at, named.clone());
        out.splice(after_base..after_base, named);
    }
    Ok(out)
}

/// The text of `impact`: for one decision when it is named, or else for each one the branch changed.
pub fn impact(root: &Path, asked: Option<&str>) -> Result<String, String> {
    let repo = report::open(root)?;
    let entries = report::numbered(repo.decisions.as_deref().unwrap_or_default());
    let mut out = match asked {
        Some(asked) => one(root, &repo, &entries, asked)?,
        None => branch(root, &repo, &entries)?,
    };
    out.extend(report::incomplete(&repo.check()));
    Ok(out.join("\n") + "\n")
}
