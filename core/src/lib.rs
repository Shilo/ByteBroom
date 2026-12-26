//! Finds what AI-assisted development left on the disk, and removes what a person chose.
//! Only `clean`, `recycle`, and `programs` change anything on it. `advice` can keep API keys,
//! and `update` what GitHub said last.

pub mod advice;
pub mod ai_apps;
mod at_once;
pub mod clean;
pub mod git;
mod job;
pub mod model;
pub mod programs;
pub mod reach;
pub mod recycle;
mod registry;
mod run;
pub mod scan;
pub mod scratch;
mod space;
pub mod update;
pub mod walk;
