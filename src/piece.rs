//! Cuts text into pieces that could be a secret, and describes them in numbers.

use std::ops::Range;

/// Shorter ones are too easy to mistake for something else.
pub const SHORTEST: usize = 16;
/// Longer ones are embedded images and the like.
const LONGEST: usize = 512;
/// How much of the line before a piece may tell what it is.
const CONTEXT: usize = 45;

/// Words that come before secrets.
pub const SECRET_WORDS: [&str; 15] = [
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
        && !is_code_points(content)
        && !is_drawing(content)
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

/// `1f469-1f3ff-200d` and the like, as in names of emoji.
fn is_code_points(piece: &[u8]) -> bool {
    piece
        .split(|byte| *byte == b'-')
        .all(|point| (4..=5).contains(&point.len()) && point.iter().all(u8::is_ascii_hexdigit))
}

/// `0x9e37_79b9_7f4a_7c15`, `6.366197723675814e+39` and the like. Hexadecimal numbers with more than
/// 128 bits could be keys.
fn is_number(piece: &[u8]) -> bool {
    if let Some(digits) = piece.strip_prefix(b"0x") {
        let digits = digits.strip_suffix(b"u").unwrap_or(digits);
        let digits = || digits.iter().filter(|byte| **byte != b'_');
        return digits().count() <= 32 && digits().all(u8::is_ascii_hexdigit);
    }
    piece
        .iter()
        .filter(|byte| byte.is_ascii_alphabetic())
        .count()
        <= 1
}

/// Coordinates from a picture: `120H384V512` in SVG.
fn is_drawing(piece: &[u8]) -> bool {
    let digits = piece.iter().filter(|byte| byte.is_ascii_digit()).count();
    5 * digits >= 3 * piece.len()
        && (piece.iter())
            .all(|byte| byte.is_ascii_digit() || b"-MmLlHhVvCcSsQqTtAaZz".contains(byte))
}

const HASHES: [&str; 6] = ["sha1", "sha256", "sha384", "sha512", "md5", "blake3"];

fn names_a_hash(name: &str, piece: &[u8]) -> bool {
    let name = name.trim_end_matches(['"', '\'', '-']);
    // `sha256-…` in the lock files of npm, `serde-1ecc6299db9ec823` from Cargo.
    let tagged = |hash: &&str| {
        piece
            .strip_prefix(hash.as_bytes())
            .is_some_and(|rest| rest.starts_with(b"-"))
    };
    let built = piece.len() > 17 && piece[piece.len() - 17] == b'-' && {
        let (name, hash) = piece.split_at(piece.len() - 17);
        hash[1..].iter().all(u8::is_ascii_hexdigit) && name.iter().any(u8::is_ascii_alphabetic)
    };
    built || HASHES.iter().any(|hash| name.ends_with(hash)) || HASHES.iter().any(tagged)
}

/// `gift_card_3481935`, `blk_6285161494041403917`: words and numbers with a line between them. Services
/// name things that way, and in keys letters and digits stand side by side.
fn is_words_and_numbers(piece: &[u8]) -> bool {
    let is_word = |part: &[u8]| {
        let (first, rest) = part.split_at(1);
        let small = rest.iter().all(u8::is_ascii_lowercase) && first[0].is_ascii_alphabetic();
        small || part.iter().all(u8::is_ascii_uppercase)
    };
    let mut parts = (piece.split(|byte| matches!(byte, b'_' | b'-'))).filter(|p| !p.is_empty());
    piece.contains(&b'_') | piece.contains(&b'-')
        && parts.all(|part| part.iter().all(u8::is_ascii_digit) || is_word(part))
}

/// What a piece and the text before it look like. Shares are between 0 and 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// How many characters it has.
    pub length: f32,
    /// Share of digits.
    pub digits: f32,
    /// Share of capital letters.
    pub capitals: f32,
    /// Only hexadecimal digits.
    pub hex: bool,
    /// Share of `_` and `-`.
    pub dashes: f32,
    /// Share of `/`.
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
    /// Share of characters in runs of at least four letters that look written, as in `Name` or `NAME`.
    pub written: f32,
    /// The text in front of it has a word such as `password` or `token`.
    pub called_secret: bool,
    /// The text in front of it has a word such as `commit` or `checksum`, or ends with `id`.
    pub called_public: bool,
    /// A quote stands right in front.
    pub quoted: bool,
    /// Comes right after `=` or `:`.
    pub assigned: bool,
    /// Comes right after `Bearer` or `Basic`.
    pub in_header: bool,
    /// `sha256=` or something like it stands right in front, or a build tool added a hash to a name.
    pub names_a_hash: bool,
    /// Consists of words and numbers with `_` or `-` between them.
    pub words_and_numbers: bool,
}

impl Look {
    /// A hash that is called a hash. Lock files are full of them, and that takes no network.
    pub fn is_checksum(&self) -> bool {
        let called = self.names_a_hash || self.hex && self.length >= 32.0 && self.called_public;
        called && !self.called_secret
    }

    /// An identifier such as `gift_card_3481935`. It could still be a password, if it's called one.
    pub fn is_identifier(&self) -> bool {
        self.words_and_numbers && !self.called_secret
    }

    /// What follows `Bearer` or `Basic` is one by definition, unless it's a sentence about them.
    pub fn is_credential(&self) -> bool {
        self.in_header && self.length >= 20.0 && self.wordy < 0.5
    }

    /// Describes this part of a text. What stands in front of it counts as well.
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
            written: share(written(content)),
            called_secret: says(&SECRET_WORDS),
            called_public: says(&PUBLIC_WORDS) || is_id,
            quoted: bare.len() < before.len(),
            assigned: bare.trim_end().ends_with(['=', ':']),
            names_a_hash: names_a_hash(name, content),
            words_and_numbers: is_words_and_numbers(content),
            in_header: before.ends_with("bearer ") || before.ends_with("basic "),
        }
    }
}

/// Characters in runs like `name`, `Name` or `NAME` with at least four letters.
fn written(content: &[u8]) -> usize {
    let mut total = 0;
    let mut at = 0;
    while at < content.len() {
        let start = at;
        while at < content.len() && content[at].is_ascii_uppercase() {
            at += 1;
        }
        // Several capitals are a run of their own, one of them may start a word.
        if at - start <= 1 {
            while at < content.len() && content[at].is_ascii_lowercase() {
                at += 1;
            }
        }
        total += if at - start >= 4 { at - start } else { 0 };
        at = at.max(start + 1);
    }
    total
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
    fn hashes_are_recognized_by_their_names() {
        let checksum = |text: &str| Look::at(text, &pieces(text, false)[0]).is_checksum();
        assert!(checksum(
            "a.py,sha256=q84AkdgGIceORrH5K3I11-o4lERel4Sp6eVoJoE1cNc,39"
        ));
        assert!(checksum(
            "\"integrity\": \"sha512-q84AkdgGIceORrH5K3I11o4lERel4Sp6eVoJ\""
        ));
        assert!(checksum("target/debug/deps/serde-1ecc6299db9ec823"));
        assert!(checksum(
            "checksum: 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b"
        ));
        assert!(!checksum(
            "secret sha256=q84AkdgGIceORrH5K3I11-o4lERel4Sp6eVoJoE1cNc,39"
        ));
        assert!(!checksum("token: 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b"));
    }

    #[test]
    fn identifiers_are_words_and_numbers() {
        let identifier = |text: &str| Look::at(text, &pieces(text, false)[0]).is_identifier();
        assert!(identifier("\"payment\": \"gift_card_3481935\""));
        assert!(identifier("deleted blk_6285161494041403917"));
        assert!(identifier("task attempt_201706092018_0024_m_000000_970"));
        assert!(identifier("on WORKER-NODE-0042-EUROPE"));
        assert!(!identifier("password: summer_vacation_2024"));
        assert!(!identifier("got 9fKq2LxT-7vRb0WmZ_3nYc"));
        assert!(!identifier("got KxQzWvBn_1234567890"));
    }

    #[test]
    fn written_words_are_counted() {
        assert_eq!(written(b"QUANTIZED_16BIT_Lstm"), 13);
        assert_eq!(written(b"toClientAuth2x"), 10);
        assert_eq!(written(b"9fKq2LxT7vRb0WmZ3nYc"), 0);
    }

    #[test]
    fn uuids_numbers_domains_and_plain_words_are_left_alone() {
        assert!(cut("6.366197723675814e+39 120H384V512H64V120H", false).is_empty());
        assert!(cut("1f469-1f3ff-200d-1f91d-200d-1f469", false).is_empty());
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
