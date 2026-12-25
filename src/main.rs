use clap::{Parser, Subcommand};
use std::io::Write;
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
        /// Set up beads too, with its files kept out of git.
        #[arg(long)]
        beads: bool,
    },
    /// Show the layout, the decisions and RFCs, and what check finds.
    Status {
        /// Print the same facts as JSON.
        #[arg(long)]
        json: bool,
    },
    /// List the decisions no test cites.
    Coverage,
    /// List what to reread: places citing a decision this branch changed, and decisions cited by what it changed.
    Impact {
        /// List the places citing one decision instead, such as 7.
        #[arg(value_name = "NUMBER")]
        decision: Option<String>,
    },
    /// Install the skill that goes with this version of precedent.
    Skill {
        #[command(subcommand)]
        command: SkillCommand,
    },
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
        Command::Coverage => (precedent::coverage(root)?, 0),
        Command::Impact { decision } => (precedent::impact(root, decision.as_deref())?, 0),
        Command::Init { .. } | Command::Skill { .. } => unreachable!("run before this"),
    })
}

fn main() -> ExitCode {
    // init writes its own output and picks its own exit code.
    let command = match Cli::parse().command {
        Command::Init { beads } => return precedent::init::run(beads),
        other => other,
    };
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
        // A reader that stops early (such as `head`) is not a reason to change the result.
        Ok((text, code)) => match std::io::stdout().lock().write_all(text.as_bytes()) {
            Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
                eprintln!("precedent: can't write the report: {e}");
                ExitCode::from(2)
            }
            _ => ExitCode::from(code),
        },
        Err(why) => {
            eprintln!("precedent: {why}");
            ExitCode::from(2)
        }
    }
}
