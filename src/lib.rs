//! Finds secrets in text and takes them out.
//!
//! Text goes through three steps. [`known`] is ordinary code for secrets that give themselves away.
//! [`piece`] cuts the rest into strings and describes each of them in 16 numbers. [`guess`] is a neural
//! function that sees these numbers and says whether the string is a key, or just a checksum.
//!
//! [`clean`] puts the three together and replaces what they find. [`scan`] only reports it, for files
//! and commits, and [`hook`] speaks the format of Claude Code. [`learn`] makes new weights from what
//! people and [`judge`] have pointed out, and [`weights`] is the file for them. What no network can learn,
//! such as a PIN, people can put on a list, which is [`always`].

#![warn(missing_docs)]

pub mod always;
pub mod clean;
pub mod command;
pub mod common;
pub mod guess;
pub mod hook;
pub mod judge;
pub mod known;
pub mod learn;

pub mod piece;
pub mod public;
pub mod scan;
pub mod typical;
pub mod weights;

/// Runs the examples in the documentation.
#[cfg(doctest)]
#[doc = include_str!("../docs/pages/library.md")]
struct Library;
