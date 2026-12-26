//! Puts it all together: finds secrets and replaces them.

use std::collections::HashSet;
use std::ops::Range;

use crate::known::{blocks, is_public, known};
use crate::piece::{Look, SHORTEST, pieces};
use crate::weights::Guesser;

/// How sure the network has to be when a secret is only reported. A false alarm can stop a commit.
pub const SURE: f32 = 0.5;
/// The same for taking secrets out, where a leak is worse than a word too many.
pub const CAREFUL: f32 = 0.25;

/// Strings that are left to the network: long, mixed, and nothing anybody has a rule for.
pub fn questions(text: &str, escaped: bool) -> Vec<(Range<usize>, Look)> {
    let settled: Vec<_> = (blocks(text).into_iter().map(|block| block.place))
        .chain(known(text, escaped))
        .collect();
    let open = |piece: &Range<usize>| {
        !is_public(&text[piece.clone()])
            && !settled
                .iter()
                .any(|s| s.start < piece.end && piece.start < s.end)
    };
    (pieces(text, escaped).into_iter().filter(open))
        .map(|piece| (piece.clone(), Look::at(text, &piece)))
        .filter(|(_, look)| !look.is_checksum() && !look.is_identifier())
        .collect()
}

/// Where the secrets are, in order and without overlaps.
pub fn find(text: &str, escaped: bool, sure: f32, guesser: &Guesser) -> Vec<Range<usize>> {
    let mut found = known(text, escaped);
    for (piece, look) in questions(text, escaped) {
        if look.is_credential() || guesser.chance(look) >= sure {
            found.push(piece);
        }
    }
    found.sort_by_key(|range| range.start);
    found
}

/// What stands in for a secret. It depends only on the secret, so whoever reads the text can tell
/// secrets apart, even in different texts. Sixteen bits don't help anybody to guess one.
pub fn name(secret: &str) -> String {
    let hash = (secret.bytes()).fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    let short = hash ^ (hash >> 16) ^ (hash >> 32) ^ (hash >> 48);
    format!("[secret-{:04x}]", short & 0xffff)
}

/// Replaces secrets with their [`name`].
#[derive(Debug)]
pub struct Cleaner {
    seen: HashSet<String>,
    /// Those of them that are too short for a piece.
    short: Vec<String>,
    /// How many were replaced, repetitions included.
    pub replaced: usize,
    sure: f32,
    guesser: Guesser,
}

impl Default for Cleaner {
    fn default() -> Self {
        Self::new(CAREFUL, Guesser::default())
    }
}

impl Cleaner {
    /// Takes out what the network is at least this sure about, from 0 to 1.
    pub fn new(sure: f32, guesser: Guesser) -> Self {
        Self {
            seen: HashSet::new(),
            short: Vec::new(),
            replaced: 0,
            sure,
            guesser,
        }
    }

    /// The text with a name in place of each secret. `escaped` is for text inside of JSON, where `\n` is two
    /// characters.
    pub fn clean(&mut self, text: &str, escaped: bool) -> String {
        let mut out = String::with_capacity(text.len());
        let mut done = 0;
        let mut secrets = find(text, escaped, self.sure, &self.guesser);
        for secret in &secrets {
            let value = &text[secret.clone()];
            if self.seen.insert(value.to_owned()) && (7..SHORTEST).contains(&value.len()) {
                self.short.push(value.to_owned());
            }
        }
        // What was a secret next to its name still is one where it stands alone.
        if !self.seen.is_empty() {
            let mut again: Vec<_> = pieces(text, escaped);
            again.retain(|piece| self.seen.contains(&text[piece.clone()]));
            // Passwords from addresses can be too short to be a piece. Those without a digit could be
            // ordinary words elsewhere.
            for value in self
                .short
                .iter()
                .filter(|v| v.bytes().any(|b| b.is_ascii_digit()))
            {
                let places = text.match_indices(value.as_str());
                again.extend(places.map(|(start, _)| start..start + value.len()));
            }
            for place in again {
                if !secrets
                    .iter()
                    .any(|s| s.start < place.end && place.start < s.end)
                {
                    secrets.push(place);
                }
            }
        }
        secrets.sort_by_key(|secret| secret.start);
        for secret in secrets {
            let value = &text[secret.clone()];
            out += &text[done..secret.start];
            out += &name(value);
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
        assert_eq!(both, format!("{0} api_key={0}", name(KEY)));
        assert_eq!(cleaner.clean(KEY, false), name(KEY));
        assert_eq!((cleaner.different(), cleaner.replaced), (1, 3));
    }

    #[test]
    fn a_password_from_an_address_is_recognized_again() {
        let text = "redis://:hunter2@cache failed: wrong password hunter2";
        let expected = "redis://:_@cache failed: wrong password _".replace('_', &name("hunter2"));
        assert_eq!(Cleaner::default().clean(text, false), expected);
    }

    #[test]
    fn names_stay_the_same_and_have_a_fixed_length() {
        assert_eq!(name(KEY), name(KEY));
        assert_ne!(name(KEY), name("something else"));
        assert_eq!(name("").len(), "[secret-0000]".len());
    }

    #[test]
    fn certificates_stay_and_headers_go() {
        let certificate = "-----BEGIN CERTIFICATE-----\nMIIDdzCCAl+gAwIBAgIEAgAAuTANBgkqhkiG9w0BAQUFADBaMQsw\n\
                           -----END CERTIFICATE-----";
        let header = "authorization: Bearer 3f786850e387550fdab836ed7e6dc881";
        let cleaned = Cleaner::default().clean(&format!("{certificate}\n{header}"), false);
        assert!(cleaned.starts_with(certificate), "{cleaned}");
        assert!(cleaned.ends_with(&name(KEY)), "{cleaned}");
    }
}
