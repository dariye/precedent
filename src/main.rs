use clap::{Parser, Subcommand};
use std::io::Write;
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
}

fn main() -> ExitCode {
    let strict = match Cli::parse().command {
        Command::Init { beads } => return precedent::init::run(beads),
        Command::Check { strict } => strict,
    };
    let root = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("precedent: can't tell which folder this is: {e}");
            return ExitCode::from(2);
        }
    };
    match precedent::check(&root) {
        Ok(report) => {
            let code = u8::from(report.failed(strict));
            // A reader that stops early (such as `head`) is not a reason to change the result.
            match std::io::stdout()
                .lock()
                .write_all(report.render(strict).as_bytes())
            {
                Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
                    eprintln!("precedent: can't write the report: {e}");
                    ExitCode::from(2)
                }
                _ => ExitCode::from(code),
            }
        }
        Err(why) => {
            eprintln!("precedent: {why}");
            ExitCode::from(2)
        }
    }
}
