//! Finds what AI-assisted development left on the disk, and removes what a person chose.
//! Only `clean`, `recycle`, and `programs` change anything.

pub mod ai_apps;
pub mod clean;
pub mod git;
pub mod model;
pub mod programs;
pub mod reach;
pub mod recycle;
pub mod scan;
pub mod walk;
