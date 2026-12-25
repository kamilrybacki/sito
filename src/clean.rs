//! Puts it all together: finds secrets and replaces them.

use std::ops::Range;

use crate::guess::is_secret;
use crate::known::known;
use crate::piece::{Look, pieces};

/// Secrets the network is at least this sure about are taken out.
pub const SURE: f32 = 0.5;

/// Where the secrets are, in order and without overlaps.
pub fn find(text: &str, escaped: bool, sure: f32) -> Vec<Range<usize>> {
    let mut found = known(text);
    for piece in pieces(text, escaped) {
        let covered = found
            .iter()
            .any(|f| f.start < piece.end && piece.start < f.end);
        if covered {
            continue;
        }
        let look = Look::at(text, &piece);
        if !look.is_checksum() && is_secret(look).0 >= sure {
            found.push(piece);
        }
    }
    found.sort_by_key(|range| range.start);
    found
}

/// Replaces secrets with `[secret-1]`, `[secret-2]` and so on. The same secret always gets the same
/// number, so whoever reads the text can still tell them apart.
#[derive(Debug)]
pub struct Cleaner {
    seen: Vec<String>,
    /// How many were replaced, repetitions included.
    pub replaced: usize,
    sure: f32,
}

impl Default for Cleaner {
    fn default() -> Self {
        Self::new(SURE)
    }
}

impl Cleaner {
    /// Takes out what the network is at least this sure about, from 0 to 1.
    pub fn new(sure: f32) -> Self {
        Self {
            seen: Vec::new(),
            replaced: 0,
            sure,
        }
    }

    pub fn clean(&mut self, text: &str, escaped: bool) -> String {
        let mut out = String::with_capacity(text.len());
        let mut done = 0;
        let mut secrets = find(text, escaped, self.sure);
        // What was a secret next to its name still is one where it stands alone.
        let known: Vec<_> = secrets.iter().map(|secret| &text[secret.clone()]).collect();
        let again = |piece: &Range<usize>| {
            let value = &text[piece.clone()];
            (known.contains(&value) || self.seen.iter().any(|seen| seen == value))
                && !secrets
                    .iter()
                    .any(|s| s.start < piece.end && piece.start < s.end)
        };
        let more: Vec<_> = pieces(text, escaped).into_iter().filter(again).collect();
        secrets.extend(more);
        secrets.sort_by_key(|secret| secret.start);
        for secret in secrets {
            let value = &text[secret.clone()];
            let number = self
                .seen
                .iter()
                .position(|seen| seen == value)
                .unwrap_or_else(|| {
                    self.seen.push(value.to_owned());
                    self.seen.len() - 1
                });
            out += &text[done..secret.start];
            out += &format!("[secret-{}]", number + 1);
            done = secret.end;
            self.replaced += 1;
        }
        out + &text[done..]
    }

    /// How many different secrets there were.
    pub fn different(&self) -> usize {
        self.seen.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up, and harmless as far as the network can tell without a name.
    const KEY: &str = "3f786850e387550fdab836ed7e6dc881";

    #[test]
    fn a_secret_is_recognized_wherever_it_appears_again() {
        let mut cleaner = Cleaner::default();
        assert_eq!(cleaner.clean(KEY, false), KEY);
        let both = cleaner.clean(&format!("{KEY} api_key={KEY}"), false);
        assert_eq!(both, "[secret-1] api_key=[secret-1]");
        assert_eq!(cleaner.clean(KEY, false), "[secret-1]");
        assert_eq!((cleaner.different(), cleaner.replaced), (1, 3));
    }
}
