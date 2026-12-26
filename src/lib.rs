//! precedent: checks that rules, decisions, RFCs, code and tests agree.

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
compile_error!("precedent runs on Mac and Linux only for now.");

mod check;
pub mod citations;
pub mod config;
mod coverage;
pub mod files;
mod git;
mod impact;
// Unix only. Left out elsewhere, so the sentence above is the one error.
#[cfg(unix)]
pub mod init;
pub mod records;
pub mod repo;
mod report;
// Unix only. Left out elsewhere, so the sentence above is the one error.
#[cfg(unix)]
pub mod skill;
mod status;

pub use check::{Finding, Level, Report, check};
pub use coverage::coverage;
pub use impact::impact;
pub use status::status;
