//! Random keys of common shapes. Weights that overlook them are useless, whatever else they get right.
//!
//! The laws in [`guess`](crate::guess) are proven for every input but only cover the clearest case. This is
//! the other half: no proof, but examples of everything that a key usually looks like. Learning needs it,
//! because a harmless string can look exactly like a key, and then the network would forget both.

use compiler::domain::Rng;
use kintsugi::WeightArtifact;
use kintsugi::encoding::{FeatureEncode, encode};

use crate::clean::{CAREFUL, SURE, questions};
use crate::piece::Look;
use crate::weights::Guesser;

/// What stands around a key: nothing or quotes. What else could be there makes less of a difference.
const AROUND: [(&str, &str); 2] = [("api_key=", ""), ("password: \"", "\"")];
/// The letters that keys are made of.
const LETTERS: [&str; 6] = [
    "0123456789abcdef",
    "0123456789ABCDEF",
    "0123456789abcdefghijklmnopqrstuvwxyz",
    "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ",
    // Base64, and Base64 for addresses.
    "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ+/",
    "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_",
];
const LENGTHS: [usize; 4] = [20, 32, 40, 64];
/// Keys of each shape.
const KEYS: usize = 50;
/// How many fewer of them other weights may find than the ones in the program, as a share.
const FEWER: f32 = 0.1;

/// Two strings are as good as the same if none of the numbers from 0 to 1 that the network gets differs by
/// more. Nine in ten random keys are that close to one of the typical ones, and few names are.
const ALIKE: f32 = 0.25;
/// The same for hexadecimal digits, which nobody mistakes for a name.
const ALIKE_IN_HEX: f32 = 0.5;

/// Keys that look alike.
#[derive(Debug)]
struct Shape {
    keys: Vec<Look>,
    /// How many of them the weights in the program find, for both limits.
    found: [usize; 2],
}

/// Typical keys, and how well the weights in the program do with them.
#[derive(Debug)]
pub struct Typical(Vec<Shape>);

impl Default for Typical {
    fn default() -> Self {
        // Always the same ones, so that weights that have passed once also pass the next time.
        let mut rng = Rng::seeded(3);
        let own = Guesser::default();
        let mut shapes = Vec::new();
        for (before, after) in AROUND {
            for letters in LETTERS {
                for length in LENGTHS {
                    let mut key = || {
                        let letter = |_| char::from(letters.as_bytes()[rng.below(letters.len())]);
                        let key: String = (0..length).map(letter).collect();
                        // One without a digit is no question for the network.
                        questions(&format!("{before}{key}{after}"), false).pop()
                    };
                    let keys: Vec<_> = (0..KEYS).filter_map(|_| Some(key()?.1)).collect();
                    shapes.push(Shape {
                        found: found(&own, &keys),
                        keys,
                    });
                }
            }
        }
        Self(shapes)
    }
}

/// How many keys are reported, and how many are taken out.
fn found(guesser: &Guesser, keys: &[Look]) -> [usize; 2] {
    let chances: Vec<_> = keys.iter().map(|key| guesser.chance(*key)).collect();
    [SURE, CAREFUL].map(|sure| chances.iter().filter(|chance| **chance >= sure).count())
}

impl Typical {
    /// Whether a string can't be told from a random key. Whoever calls it harmless may be right, but the
    /// network would forget the real ones along with it. `look` has the numbers of a [`Look`], as in the file
    /// with the labels.
    pub fn is_alike(&self, look: &[f32]) -> bool {
        let own = look.iter().zip(Look::FEATURES);
        let own: Vec<_> = own
            .map(|(value, feature)| feature.normalize(*value))
            .collect();
        let is_hex = (Look::FEATURES.iter().zip(look)).any(|(f, v)| f.name == "hex" && *v > 0.5);
        let limit = if is_hex { ALIKE_IN_HEX } else { ALIKE };
        let close = |key: &Look| {
            let mut numbers = [0.0; Look::FEATURES.len()];
            encode(key, &mut numbers);
            let mut pairs = own.iter().zip(numbers);
            pairs.all(|(a, b)| (a - b).abs() < limit)
        };
        self.0.iter().flat_map(|shape| &shape.keys).any(close)
    }

    /// Keys that these weights overlook, of all shapes where the weights in the program do clearly better.
    /// For good weights, there are none.
    pub fn overlooked(&self, weights: &WeightArtifact) -> Vec<Look> {
        let guesser = Guesser::with(weights.clone());
        let worse = |shape: &&Shape| {
            let fewer = FEWER * shape.keys.len() as f32;
            let now = found(&guesser, &shape.keys).into_iter();
            (now.zip(shape.found)).any(|(now, before)| (now as f32) < before as f32 - fewer)
        };
        let keys = self.0.iter().filter(worse).flat_map(|shape| &shape.keys);
        keys.copied()
            .filter(|key| guesser.chance(*key) < SURE)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use kintsugi::encoding::natural;

    use super::*;

    fn look(line: &str) -> Vec<f32> {
        natural(&questions(line, false)[0].1).into_iter().collect()
    }

    #[test]
    fn keys_are_told_from_names() {
        let typical = Typical::default();
        for key in [
            "// KEY: 5a19f3173586b4c42f8412f4d5a786531b3231753e9e00998aec12fda8df10e4",
            "password: \"3f786850e387550fdab836ed7e6dc881\"",
            "token = 'itMkRdkYyzKDxbT78PwwQPhowFYFbYAG'",
        ] {
            assert!(typical.is_alike(&look(key)), "{key}");
        }
        for name in [
            "let key: EcPrivateKeyRfc5915Der",
            "tokens in third_party/s2n-bignum/p256_montjscalarmul",
            "KEY = test_key_for_aes_256_gcm",
        ] {
            assert!(!typical.is_alike(&look(name)), "{name}");
        }
    }

    #[test]
    fn weights_that_find_nothing_overlook_everything() {
        let typical = Typical::default();
        assert!(typical.overlooked(&crate::learn::built_in()).is_empty());
        let mut nothing = crate::learn::built_in();
        // The last one says how sure the network is before it has seen anything.
        *nothing.params.last_mut().unwrap() = -1000.0;
        let all: usize = typical.0.iter().map(|shape| shape.keys.len()).sum();
        assert!(typical.overlooked(&nothing).len() > all / 2);
    }
}
