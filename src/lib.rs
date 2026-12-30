//! precedent: checks that rules, decisions, RFCs, code and tests agree.

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
compile_error!("precedent runs on Mac and Linux only for now.");

#[cfg(unix)]
mod beads;
#[cfg(not(unix))]
mod beads {
    use std::collections::BTreeMap;
    use std::path::Path;
    pub(crate) struct Bead {
        pub id: String,
        pub title: String,
    }
    #[derive(Default)]
    pub(crate) struct OpenWork {
        pub by_decision: BTreeMap<String, Vec<Bead>>,
        pub note: Option<String>,
    }
    pub(crate) fn for_decisions(_root: &Path, _decisions: &[&str]) -> OpenWork {
        OpenWork::default()
    }
}
mod check;
pub mod citations;
pub mod config;
mod coverage;
mod entries;
pub mod files;
mod git;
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
