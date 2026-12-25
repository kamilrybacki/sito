//! Cuts text into pieces that could be a secret, and describes them in numbers.

use std::ops::Range;

/// Shorter ones are too easy to mistake for something else.
const SHORTEST: usize = 16;
/// Longer ones are embedded images and the like.
const LONGEST: usize = 512;
/// How much of the line before a piece may tell what it is.
const CONTEXT: usize = 45;

/// Words that come before secrets.
const SECRET_WORDS: [&str; 15] = [
    "secret", "passw", "pwd", "token", "key", "auth", "cred", "bearer", "basic", "nonce", "salt",
    "sign", "private", "session", "cookie",
];
/// Words that come before things that only look like secrets.
const PUBLIC_WORDS: [&str; 20] = [
    "sha",
    "md5",
    "hash",
    "checksum",
    "digest",
    "integrity",
    "commit",
    "revision",
    "fingerprint",
    "etag",
    "http:",
    "https:",
    "www",
    "import",
    "version",
    "public",
    "uuid",
    "path",
    "file",
    "class",
];
/// The most common pairs of letters in English words and in code.
const PAIRS: &[u8] = b"thheineranreonatendntiesoreteofedisitalarsttonngsehaasouioleve\
comedehirironiceneearacelichllbemasiomurabacadagamapctemexfigeidilimlalomonanoolopplpopr\
qurtshsospsssutatrtyulunususutwawewirstsnsdsckayeyoweewifogetut";

fn is_part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'+' | b'/')
}

/// Everything in `text` that is long and mixed enough to be a secret. With `escaped`, the text is JSON
/// and `\n` ends a piece.
pub fn pieces(text: &str, escaped: bool) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if escaped && bytes[at] == b'\\' {
            // `\u003c` has four more characters.
            at += if bytes.get(at + 1) == Some(&b'u') {
                6
            } else {
                2
            };
            continue;
        }
        if !is_part(bytes[at]) {
            at += 1;
            continue;
        }
        let start = at;
        while at < bytes.len() && is_part(bytes[at]) {
            at += 1;
        }
        // In an address every step is a piece of its own. Elsewhere `/` belongs to Base64.
        let address = bytes[start] == b'/' || start > 0 && bytes[start - 1] == b'.';
        if address {
            let mut from = start;
            for step in text[start..at].split('/') {
                keep(text, from..from + step.len(), &mut found);
                from += step.len() + 1;
            }
        } else {
            let padding = bytes[at..]
                .iter()
                .take(2)
                .take_while(|b| **b == b'=')
                .count();
            keep(text, start..at + padding, &mut found);
        }
    }
    found
}

fn keep(text: &str, piece: Range<usize>, found: &mut Vec<Range<usize>>) {
    let content = &text.as_bytes()[piece.clone()];
    let mixed =
        content.iter().any(u8::is_ascii_digit) && content.iter().any(u8::is_ascii_alphabetic);
    if (SHORTEST..=LONGEST).contains(&content.len())
        && mixed
        && !is_uuid(content)
        && !is_number(content)
        && !content.starts_with(b"xn--")
    {
        found.push(piece);
    }
}

/// UUIDs name things. Some services use them as keys, but far more often they are harmless.
fn is_uuid(piece: &[u8]) -> bool {
    piece.len() == 36
        && piece.iter().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

/// `0x9e37_79b9_7f4a_7c15` and other numbers of up to 128 bits. Longer ones could be keys.
fn is_number(piece: &[u8]) -> bool {
    piece.strip_prefix(b"0x").is_some_and(|digits| {
        let value = |byte: &&u8| **byte != b'_';
        digits.iter().filter(value).count() <= 32
            && digits.iter().filter(value).all(u8::is_ascii_hexdigit)
    })
}

/// What a piece and the text before it look like. Shares are between 0 and 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub length: f32,
    pub digits: f32,
    pub capitals: f32,
    /// Only 0 to 9 and a to f.
    pub hex: bool,
    /// Share of `_` and `-`.
    pub dashes: f32,
    pub slashes: f32,
    /// Share of neighbouring letters that are common in words.
    pub wordy: f32,
    /// How often digits, small and capital letters take turns.
    pub turns: f32,
    /// Different characters compared with all characters.
    pub variety: f32,
    /// Most letters of the same case in a row.
    pub longest_word: f32,
    /// How often a character is followed by the same one or the next, as in `1234` or `aaaa`.
    pub steps: f32,
    pub called_secret: bool,
    pub called_public: bool,
    pub quoted: bool,
    /// Comes right after `=` or `:`.
    pub assigned: bool,
}

impl Look {
    /// A hash that is called a hash. Lock files are full of them, and that takes no network.
    pub fn is_checksum(&self) -> bool {
        self.hex && self.length >= 32.0 && self.called_public && !self.called_secret
    }

    pub fn at(text: &str, piece: &Range<usize>) -> Self {
        let content = &text.as_bytes()[piece.clone()];
        let share = |count: usize| count as f32 / content.len() as f32;
        let count = |is: fn(&u8) -> bool| content.iter().filter(|byte| is(byte)).count();
        let next = || content.windows(2).map(|pair| (pair[0], pair[1]));
        let steps = (content.len() - 1) as f32;

        let letters = |&(a, b): &(u8, u8)| a.is_ascii_alphabetic() && b.is_ascii_alphabetic();
        let common = |&(a, b): &(u8, u8)| {
            let pair = [a.to_ascii_lowercase(), b.to_ascii_lowercase()];
            PAIRS.as_chunks::<2>().0.contains(&pair)
        };
        let pairs = next().filter(letters).count().max(1);

        let mut seen = [false; 128];
        let mut longest = 0;
        let mut run = 0;
        let mut last = b' ';
        for &byte in content {
            seen[usize::from(byte & 127)] = true;
            let same = kind(byte) == kind(last) && byte.is_ascii_alphabetic();
            run = if same {
                run + 1
            } else {
                usize::from(byte.is_ascii_alphabetic())
            };
            longest = longest.max(run);
            last = byte;
        }

        let line = text[..piece.start].rfind('\n').map_or(0, |at| at + 1);
        let mut from = piece.start.saturating_sub(CONTEXT).max(line);
        while !text.is_char_boundary(from) {
            from += 1;
        }
        let before = text[from..piece.start].to_ascii_lowercase();
        let says = |words: &[&str]| words.iter().any(|word| before.contains(word));
        let bare = before.trim_end_matches(['"', '\'', '`', '\\']);
        let name = bare.trim_end_matches([' ', ':', '=', '>']);
        let is_id = name.trim_end_matches(['"', '\'']).ends_with("id");

        Self {
            length: content.len() as f32,
            digits: share(count(u8::is_ascii_digit)),
            capitals: share(count(u8::is_ascii_uppercase)),
            hex: content.iter().all(u8::is_ascii_hexdigit),
            dashes: share(count(|b| matches!(b, b'_' | b'-'))),
            slashes: share(count(|b| *b == b'/')),
            wordy: next().filter(letters).filter(common).count() as f32 / pairs as f32,
            turns: next().filter(|&(a, b)| kind(a) != kind(b)).count() as f32 / steps,
            variety: seen.iter().filter(|seen| **seen).count() as f32
                / content.len().min(64) as f32,
            longest_word: longest as f32,
            steps: next().filter(|&(a, b)| a.abs_diff(b) <= 1).count() as f32 / steps,
            called_secret: says(&SECRET_WORDS),
            called_public: says(&PUBLIC_WORDS) || is_id,
            quoted: bare.len() < before.len(),
            assigned: bare.trim_end().ends_with(['=', ':']),
        }
    }
}

fn kind(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => 0,
        b'a'..=b'z' => 1,
        b'A'..=b'Z' => 2,
        _ => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(text: &str, escaped: bool) -> Vec<&str> {
        pieces(text, escaped)
            .into_iter()
            .map(|piece| &text[piece])
            .collect()
    }

    #[test]
    fn values_are_separated_from_their_names() {
        assert_eq!(
            cut("API_KEY=9fKq2LxT7vRb0WmZ3nYc", false),
            ["9fKq2LxT7vRb0WmZ3nYc"]
        );
        assert_eq!(
            cut("sum: aGVsbG8gd29ybGQh/zEyMw== ", false),
            ["aGVsbG8gd29ybGQh/zEyMw=="]
        );
    }

    #[test]
    fn addresses_are_cut_at_every_step() {
        let address = "https://hooks.example.com/services/9fKq2LxT7vRb0WmZ3nYc/on";
        assert_eq!(cut(address, false), ["9fKq2LxT7vRb0WmZ3nYc"]);
    }

    #[test]
    fn escapes_end_a_piece() {
        assert_eq!(
            cut(r"a\n9fKq2LxT7vRb0WmZ3nYc\u003cb", true),
            ["9fKq2LxT7vRb0WmZ3nYc"]
        );
    }

    #[test]
    fn uuids_numbers_domains_and_plain_words_are_left_alone() {
        assert!(cut("0x9e37_79b9_7f4a_7c15 xn--7hb713lfwbi1311b", false).is_empty());
        assert!(cut("6f9619ff-8b86-d011-b42d-00c04fc964ff", false).is_empty());
        assert!(cut("a_rather_long_function_name", false).is_empty());
    }

    #[test]
    fn the_line_before_counts_but_not_the_one_above() {
        let look = |text: &str| Look::at(text, &pieces(text, false)[0]);
        assert!(look("token: \"9fKq2LxT7vRb0WmZ3nYc\"").called_secret);
        assert!(look("token: \"9fKq2LxT7vRb0WmZ3nYc\"").quoted);
        assert!(!look("token\nzażółć = 9fKq2LxT7vRb0WmZ3nYc").called_secret);
        assert!(look("sha256 = 9fKq2LxT7vRb0WmZ3nYc").called_public);
        assert!(look("\"userId\": \"9fKq2LxT7vRb0WmZ3nYc\"").called_public);
    }
}
