use clap::{Parser, Subcommand};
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
}

fn main() -> ExitCode {
    let Command::Check { strict } = Cli::parse().command;
    let root = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("precedent: can't tell which folder this is: {e}");
            return ExitCode::from(2);
        }
    };
    match precedent::check(&root) {
        Ok(report) => {
            print!("{}", report.render(strict));
            ExitCode::from(u8::from(report.failed(strict)))
        }
        Err(why) => {
            eprintln!("precedent: {why}");
            ExitCode::from(2)
        }
    }
}
