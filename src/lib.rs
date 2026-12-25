//! Finds secrets in text and takes them out.
//!
//! [`known`] is ordinary code for secrets that give themselves away. [`guess`] is a neural function for
//! the rest: random strings that may be a key, or just a checksum.

pub mod clean;
pub mod guess;
pub mod hook;
pub mod judge;
pub mod known;
pub mod learn;
pub mod piece;
pub mod scan;
pub mod weights;
