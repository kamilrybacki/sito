//! Secrets that say what they are, and long strings that say they are none. No network needed.

use std::ops::Range;

/// How a kind of key begins, and how long the rest is at least.
const PREFIXES: [(&str, usize); 48] = [
    // Cloud
    ("AKIA", 16),
    ("ASIA", 16),
    ("AIza", 35),
    ("GOCSPX-", 28),
    ("dop_v1_", 64),
    ("doo_v1_", 64),
    ("dapi", 32),
    // Code
    ("ghp_", 36),
    ("gho_", 36),
    ("ghu_", 36),
    ("ghs_", 36),
    ("ghr_", 36),
    ("github_pat_", 40),
    ("glpat-", 20),
    ("gldt-", 20),
    ("glrt-", 20),
    ("npm_", 36),
    ("pypi-AgEI", 50),
    ("rubygems_", 48),
    ("dckr_pat_", 24),
    ("cio", 32),
    // Models
    ("sk-ant-", 20),
    ("sk-proj-", 20),
    ("sk-", 32),
    ("hf_", 30),
    ("gsk_", 40),
    ("r8_", 37),
    // Money
    ("sk_live_", 20),
    ("rk_live_", 20),
    ("sk_test_", 20),
    ("whsec_", 24),
    ("shpat_", 32),
    ("shpss_", 32),
    // Chat and mail
    ("xoxb-", 20),
    ("xoxp-", 20),
    ("xoxa-", 20),
    ("xoxr-", 20),
    ("xoxs-", 20),
    ("xapp-", 20),
    ("xkeysib-", 64),
    // Servers
    ("tskey-", 20),
    ("AGE-SECRET-KEY-", 50),
    ("sntrys_", 40),
    ("glsa_", 32),
    ("lin_api_", 40),
    ("ntn_", 40),
    ("figd_", 36),
    ("pul-", 40),
];

/// Tokens in parts, separated by dots: the beginning, and how many characters follow at least.
const DOTTED: [(&str, usize); 8] = [
    ("eyJ", 30),
    ("hvs.", 24),
    ("hvb.", 24),
    ("SG.", 60),
    ("v2.local.", 32),
    ("v2.public.", 32),
    ("v4.local.", 32),
    ("v4.public.", 32),
];

fn is_part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
}

/// Keys with a known beginning, tokens, private keys and passwords in addresses, in order.
pub fn known(text: &str, escaped: bool) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for block in blocks(text) {
        if block.private {
            found.push(block.place);
        }
    }
    found.extend(passwords(text));
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        // In JSON, `\n` would stick to the front.
        if escaped && bytes[at] == b'\\' {
            at += 2;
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
        let word = &text[start..at];
        // Every key has at least 20 characters, unless it goes on after a dot.
        let goes_on = bytes.get(at) == Some(&b'.');
        if at - start < 20 && !(goes_on && at - start >= 2) {
            continue;
        }
        let dotted = if goes_on { dotted(text, start) } else { None };
        if let Some(end) = dotted {
            found.push(start..end);
            at = end;
        } else if starts_a_key(word) || is_seed(word) {
            found.push(start..at);
        }
    }
    found.sort_by_key(|range| range.start);
    // The first one wins if two overlap.
    let mut end = 0;
    found.retain(|range| {
        let free = range.start >= end;
        end = if free { range.end } else { end };
        free
    });
    found
}

fn starts_a_key(word: &str) -> bool {
    let mailgun = word.strip_prefix("key-");
    let hex = |rest: &str| rest.len() == 32 && rest.bytes().all(|b| b.is_ascii_hexdigit());
    mailgun.is_some_and(hex)
        || PREFIXES.iter().any(|(prefix, least)| {
            word.strip_prefix(prefix).is_some_and(|key| {
                key.len() >= *least && key.bytes().any(|byte| byte.is_ascii_digit())
            })
        })
}

/// NATS writes keys in Base32. Those that start with S are secret, the others are public.
fn is_nkey(word: &str) -> bool {
    word.bytes().all(|b| matches!(b, b'A'..=b'Z' | b'2'..=b'7'))
        && word.bytes().any(|b| b.is_ascii_digit())
}

fn is_seed(word: &str) -> bool {
    let kind = word.as_bytes().get(1);
    word.len() == 58
        && word.starts_with('S')
        && is_nkey(word)
        && kind.is_some_and(|k| b"UAOCNX".contains(k))
}

/// The end of a token in parts that begins at `start`.
fn dotted(text: &str, start: usize) -> Option<usize> {
    let rest = &text[start..];
    let (beginning, least) = DOTTED
        .iter()
        .find(|(beginning, _)| rest.starts_with(beginning))?;
    let part = |c: char| c.is_ascii() && is_part(c as u8) || c == '.';
    let token = &rest[..rest.find(|c| !part(c)).unwrap_or(rest.len())];
    let token = token.trim_end_matches('.');
    // A web token has three parts, two if the signature is empty.
    let whole = *beginning != "eyJ" || token.contains('.');
    let long = token.len() >= beginning.len() + least;
    (whole && long && token.bytes().any(|b| b.is_ascii_digit())).then_some(start + token.len())
}

/// The password in `scheme://user:password@host`.
fn passwords(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices("://") {
        let from = at + 3;
        let ends = |c: char| c.is_whitespace() || "/\"'`<>\\,;".contains(c);
        let host = &text[from..];
        let host = &host[..host.find(ends).unwrap_or(host.len())];
        let Some(end) = host.rfind('@') else {
            continue;
        };
        let Some(colon) = host[..end].find(':') else {
            continue;
        };
        let password = &host[colon + 1..end];
        // `${DB_PASSWORD}`, `%s`, `***`, `password`: somebody took care of it already.
        let filled_in = password.contains(['$', '{', '%', '*', '[', '('])
            || password.to_ascii_lowercase().contains("pass")
            || password.to_ascii_lowercase().contains("xxx");
        if password.len() >= 3 && !filled_in {
            found.push(from + colon + 1..from + end);
        }
    }
    found
}

/// A key or a certificate in the form `-----BEGIN …-----`, some lines of letters, `-----END …-----`.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// Where it is in the text, from `-----BEGIN` to the last dash.
    pub place: Range<usize>,
    /// Whether it says `PRIVATE KEY`. A certificate has the same form and is no secret.
    pub private: bool,
}

/// Keys and certificates in PEM format. If the end is missing, they go to where the text stops looking
/// like one.
pub fn blocks(text: &str) -> Vec<Block> {
    const BEGIN: &str = "-----BEGIN ";
    const END: &str = "-----END ";
    const DASHES: &str = "-----";
    /// Shorter ones only mention a key.
    const SHORTEST: usize = 24;

    let mut found = Vec::new();
    let mut from = 0;
    while let Some(start) = text[from..].find(BEGIN).map(|at| at + from) {
        from = start + BEGIN.len();
        let title = text[from..]
            .split(['\n', '\\', '"'])
            .next()
            .unwrap_or_default();
        let Some(length) = title.find(DASHES) else {
            continue;
        };
        let private = title[..length].contains("PRIVATE KEY");
        let body = from + length + DASHES.len();
        // Some have lines like `Proc-Type: 4,ENCRYPTED` in front.
        let inside = |c: char| c.is_ascii_alphanumeric() || " \t\r\n\\+/=:,-".contains(c);
        let rest = &text[body..];
        let rest = &rest[..rest.find(|c| !inside(c)).unwrap_or(rest.len())];
        let (key, end) = match rest.find(END) {
            Some(at) => {
                let title = at + END.len();
                let end = rest[title..].find(DASHES);
                (at, end.map_or(at, |end| title + end + DASHES.len()))
            }
            None => (rest.len(), rest.len()),
        };
        if rest[..key]
            .bytes()
            .filter(u8::is_ascii_alphanumeric)
            .count()
            >= SHORTEST
        {
            from = body + end;
            found.push(Block {
                place: start..from,
                private,
            });
        }
    }
    found
}

/// Public keys of NATS. They look as random as the secret ones.
pub fn is_public(word: &str) -> bool {
    word.len() == 56 && word.starts_with(['U', 'A', 'O', 'N', 'C', 'X']) && is_nkey(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hits(text: &str) -> Vec<&str> {
        known(text, false)
            .into_iter()
            .map(|range| &text[range])
            .collect()
    }

    // Assembled here, so that scanners don't complain about this file.
    fn join(parts: &[&str]) -> String {
        parts.concat()
    }

    #[test]
    fn keys_with_a_known_beginning() {
        let github = join(&["ghp", "_16C7e42F292c6912E7710c838347Ae178B4a"]);
        assert_eq!(hits(&format!("use {github}.")), [&github]);
        let tailscale = join(&["tskey", "-auth-kFGiAS7CNTRL-9fKq2LxT7vRb0WmZ3n"]);
        assert_eq!(hits(&format!("up --authkey={tailscale}")), [&tailscale]);
        let mailgun = join(&["key", "-3f786850e387550fdab836ed7e6dc881"]);
        assert_eq!(hits(&mailgun), [&mailgun]);
        assert!(hits("sk-learn-is-a-library-for-machine-learning-in-python").is_empty());
        assert!(hits("key-value-store-with-a-very-long-name").is_empty());
    }

    #[test]
    fn escapes_dont_stick_to_a_key() {
        let key = join(&["ghp", "_16C7e42F292c6912E7710c838347Ae178B4a"]);
        let text = format!("a\\n{key}");
        assert_eq!(&text[known(&text, true)[0].clone()], key);
    }

    #[test]
    fn tokens_are_taken_as_a_whole() {
        let token = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJzaXRvIn0.dGhpcyBpcyBub3QgcmVhbA";
        assert_eq!(hits(&format!("Bearer {token}, and")), [token]);
        assert!(hits("eyJhbGciOiJIUzI1NiJ9 alone").is_empty());
        let vault = join(&["hvs", ".CAESIJ9fKq2LxT7vRb0WmZ3nYc"]);
        assert_eq!(hits(&format!("VAULT_TOKEN={vault}")), [&vault]);
    }

    #[test]
    fn passwords_in_addresses() {
        assert_eq!(hits("redis://:hunter2@cache:6379/0"), ["hunter2"]);
        assert_eq!(hits("\"postgres://app:p:4@ss@db/shop\""), ["p:4@ss"]);
        for harmless in [
            "http://localhost:8080/a@b",
            "postgres://app:${DB_PASSWORD}@db",
            "https://user:password@example.com",
            "https://git@github.com/a/b",
        ] {
            assert!(hits(harmless).is_empty(), "{harmless}");
        }
    }

    #[test]
    fn private_keys_go_from_begin_to_end() {
        let body = "MIIEvQIBADANBgkqhkiG9w0BAQ";
        let begin = "-----BEGIN RSA PRIVATE KEY-----";
        let key = format!("{begin}\n{body}\n-----END RSA PRIVATE KEY-----");
        assert_eq!(hits(&format!("x\n{key}\ny")), [&key]);
        let cut_off = format!("{begin}\n{body}");
        assert_eq!(hits(&format!("{cut_off}\", and")), [&cut_off]);
        assert!(hits(&format!("starts with `{begin}`, usually")).is_empty());
    }

    #[test]
    fn certificates_are_public() {
        let body = "MIIEvQIBADANBgkqhkiG9w0BAQ";
        let text = format!("-----BEGIN CERTIFICATE-----\n{body}\n-----END CERTIFICATE-----");
        assert!(hits(&text).is_empty());
        let [block] = &blocks(&text)[..] else {
            panic!("one block expected")
        };
        assert_eq!((block.place.clone(), block.private), (0..text.len(), false));
    }

    #[test]
    fn nats_has_secret_and_public_keys() {
        let rest = "ABJHLOVMPA4CI6R5KLNGOB4GSLNIY7IOUPAJC4YFNDLQVIOBYQGUWVLA";
        assert!(is_public(rest));
        let seed = format!("SU{rest}");
        assert_eq!(hits(&seed), [&seed]);
    }
}
