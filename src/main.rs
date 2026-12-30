use clap::{CommandFactory, Parser, Subcommand, ValueEnum, error::ErrorKind};
use precedent::{init::Tracker, start, style};
use std::path::Path;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    version,
    about = "Checks that rules, decisions, RFCs, code and tests agree."
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check the repo in the current folder. Exit code 0 is a pass, 1 a fail, 2 means it couldn't run.
    Check {
        /// Fail on warnings too.
        #[arg(long)]
        strict: bool,
    },
    /// Set up precedent in the current folder. It never replaces a file.
    Init {
        /// Set up a task tracker, or leave it out.
        #[arg(long, value_name = "NAME")]
        tracker: Option<TrackerArg>,
        /// Set up beads too, with its files kept out of git.
        #[arg(long, hide = true)]
        beads: bool,
        /// Write a GitHub Actions workflow that runs the check too.
        #[arg(long)]
        ci: bool,
    },
    /// Show the layout, the decisions and RFCs, and what check finds.
    Status {
        /// Print the same facts as JSON.
        #[arg(long)]
        json: bool,
    },
    /// List the decisions, for you or for another tool.
    Entries {
        /// Print the decisions as JSON, with their lines and text.
        #[arg(long)]
        json: bool,
    },
    /// List the decisions no test cites.
    Coverage,
    /// List what to reread: places and open beads citing a decision this branch changed, and decisions cited by what it changed.
    Impact {
        /// List the places and open beads citing one decision instead, such as 7.
        #[arg(value_name = "NUMBER")]
        decision: Option<String>,
    },
    /// Install the skill that goes with this version of precedent.
    Skill {
        #[command(subcommand)]
        command: SkillCommand,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum TrackerArg {
    Beads,
    None,
}

#[derive(Subcommand)]
enum SkillCommand {
    /// Put the skill in ~/.claude/skills/precedent. It never writes over an edited file.
    Install,
}

/// What to print, and the exit code. An `Err` means the command couldn't run, and says why.
fn run(command: Command, root: &Path) -> Result<(String, u8), String> {
    Ok(match command {
        Command::Check { strict } => {
            let report = precedent::check(root)?;
            (report.render(strict), u8::from(report.failed(strict)))
        }
        Command::Status { json } => (precedent::status(root, json)?, 0),
        Command::Entries { json } => (precedent::entries(root, json)?, 0),
        Command::Coverage => (precedent::coverage(root)?, 0),
        Command::Impact { decision } => (precedent::impact(root, decision.as_deref())?, 0),
        Command::Init { .. } | Command::Skill { .. } => unreachable!("run before this"),
    })
}

/// The command, or what to show and the exit code when there is none to run. clap would pick its
/// own colours for help and for mistakes, so they are printed here instead (§27).
fn parse() -> Result<Command, ExitCode> {
    // With no arguments, the start screen. It goes where clap's help for a missing command went.
    if std::env::args_os().len() <= 1 {
        let _ = style::write(std::io::stderr().lock(), &start::screen());
        return Err(ExitCode::from(2));
    }
    let command = Cli::try_parse().map(|cli| cli.command).map_err(|e| {
        let text = e.render().ansi().to_string();
        let _ = if e.use_stderr() {
            style::write(std::io::stderr().lock(), &text)
        } else {
            style::write(std::io::stdout().lock(), &text)
        };
        ExitCode::from(u8::try_from(e.exit_code()).unwrap_or(2))
    })?;
    if let Command::Init {
        tracker: Some(TrackerArg::None),
        beads: true,
        ..
    } = command
    {
        let err = Cli::command().error(
            ErrorKind::ArgumentConflict,
            "the argument '--beads' cannot be used with '--tracker none'",
        );
        let text = err.render().ansi().to_string();
        let _ = style::write(std::io::stderr().lock(), &text);
        return Err(ExitCode::from(2));
    }
    Ok(command)
}

fn main() -> ExitCode {
    let command = match parse() {
        // init writes its own output and picks its own exit code.
        Ok(Command::Init { tracker, beads, ci }) => {
            let tracker = match (tracker, beads) {
                (Some(TrackerArg::Beads), _) | (None, true) => Tracker::Beads,
                (Some(TrackerArg::None), _) => Tracker::None,
                (None, false) => Tracker::Default,
            };
            return precedent::init::run(tracker, ci);
        }
        Ok(other) => other,
        Err(code) => return code,
    };
    // JSON is for a program, so it is written as it is.
    let json = matches!(
        command,
        Command::Status { json: true } | Command::Entries { json: true }
    );
    let ran = match command {
        // The skill goes in the home folder, so it doesn't matter where this is run from.
        Command::Skill {
            command: SkillCommand::Install,
        } => precedent::skill::install_bundled().map(|said| (said, 0)),
        other => std::env::current_dir()
            .map_err(|e| format!("can't tell which folder this is: {e}"))
            .and_then(|root| run(other, &root)),
    };
    match ran {
        Ok((text, code)) => {
            let out = std::io::stdout().lock();
            let written = if json {
                std::io::Write::write_all(&mut { out }, text.as_bytes())
            } else {
                style::write(out, &text)
            };
            // A reader that stops early (such as `head`) is not a reason to change the result.
            match written {
                Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
                    eprintln!("precedent: can't write the report: {e}");
                    ExitCode::from(2)
                }
                _ => ExitCode::from(code),
            }
        }
        Err(why) => {
            eprintln!("precedent: {}", style::visible_lines(&why));
            ExitCode::from(2)
        }
    }
}
