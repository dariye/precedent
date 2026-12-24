//! precedent: checks that rules, decisions, RFCs, code and tests agree.

mod check;
pub mod citations;
pub mod config;
mod coverage;
pub mod files;
mod git;
mod impact;
pub mod init;
pub mod records;
pub mod repo;
mod report;
pub mod skill;
mod status;

pub use check::{Finding, Level, Report, check};
pub use coverage::coverage;
pub use impact::impact;
pub use status::status;
