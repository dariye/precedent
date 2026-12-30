//! precedent: checks that rules, decisions, RFCs, code and tests agree.

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
compile_error!("precedent runs on Mac and Linux only for now.");

mod beads;
mod check;
pub mod citations;
pub mod config;
mod coverage;
mod entries;
pub mod files;
mod git;
#[cfg(unix)]
pub mod guide;
mod impact;
// `init` and `skill` are Unix only. Left out elsewhere, so the sentence above is the one error.
#[cfg(unix)]
pub mod init;
pub mod records;
pub mod repo;
mod report;
#[cfg(unix)]
pub mod skill;
pub mod start;
mod status;
pub mod style;

pub use check::{Finding, Level, Report, check};
pub use coverage::coverage;
pub use entries::entries;
pub use impact::impact;
pub use status::status;
