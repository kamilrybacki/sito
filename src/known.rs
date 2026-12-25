//! Secrets that say what they are. No network needed.

use std::ops::Range;

/// How a kind of key begins, and how long the rest is at least.
const PREFIXES: [(&str, usize); 19] = [
    ("AKIA", 16),
    ("ASIA", 16),
    ("AIza", 35),
    ("ghp_", 36),
    ("gho_", 36),
    ("ghu_", 36),
    ("ghs_", 36),
    ("ghr_", 36),
    ("github_pat_", 40),
    ("glpat-", 20),
    ("sk-ant-", 20),
    ("sk-proj-", 20),
    ("sk-", 32),
    ("sk_live_", 20),
    ("rk_live_", 20),
    ("xoxb-", 20),
    ("xoxp-", 20),
    ("hf_", 30),
    ("npm_", 36),
];

fn is_part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
}

/// Keys with a known prefix, JSON web tokens and private keys in PEM format, in order.
pub fn known(text: &str) -> Vec<Range<usize>> {
    let mut found = private_keys(text);
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if !is_part(bytes[at]) {
            at += 1;
            continue;
        }
        let start = at;
        while at < bytes.len() && is_part(bytes[at]) {
            at += 1;
        }
        if text[start..].starts_with("eyJ") {
            // A web token has three parts. The last one may be empty.
            let rest = text[at..].split(|c: char| !(c.is_ascii() && is_part(c as u8) || c == '.'));
            let rest = rest.into_iter().next().unwrap_or_default();
            if rest.starts_with('.') && rest.matches('.').count() >= 2 && rest.len() > 10 {
                at += rest.trim_end_matches('.').len();
                found.push(start..at);
            }
            continue;
        }
        // In JSON, `\n` can stick to the front.
        let word = &text[start..at];
        let hit = PREFIXES.iter().find_map(|(prefix, rest)| {
            let from = if word.starts_with(prefix) {
                0
            } else if start > 0 && bytes[start - 1] == b'\\' && word[1..].starts_with(prefix) {
                1
            } else {
                return None;
            };
            let key = &word[from + prefix.len()..];
            let real = key.len() >= *rest && key.bytes().any(|byte| byte.is_ascii_digit());
            real.then_some(start + from..at)
        });
        found.extend(hit);
    }
    found.sort_by_key(|range| range.start);
    found
}

/// From `-----BEGIN … PRIVATE KEY-----` to the end of the block. If the end is missing, to where it stops
/// looking like a key.
fn private_keys(text: &str) -> Vec<Range<usize>> {
    const BEGIN: &str = "-----BEGIN ";
    const END: &str = "-----END ";
    const LABEL: &str = "PRIVATE KEY-----";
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
        let Some(body) = title.find(LABEL).map(|at| from + at + LABEL.len()) else {
            continue;
        };
        // Some have lines like `Proc-Type: 4,ENCRYPTED` in front.
        let inside = |c: char| c.is_ascii_alphanumeric() || " \t\r\n\\+/=:,-".contains(c);
        let rest = &text[body..];
        let rest = &rest[..rest.find(|c| !inside(c)).unwrap_or(rest.len())];
        let (key, end) = match rest.find(END) {
            Some(at) => (
                at,
                rest[at..]
                    .find(LABEL)
                    .map_or(at, |label| at + label + LABEL.len()),
            ),
            None => (rest.len(), rest.len()),
        };
        if rest[..key]
            .bytes()
            .filter(u8::is_ascii_alphanumeric)
            .count()
            >= SHORTEST
        {
            from = body + end;
            found.push(start..from);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hits(text: &str) -> Vec<&str> {
        known(text).into_iter().map(|range| &text[range]).collect()
    }

    #[test]
    fn prefixes_give_keys_away() {
        // Assembled here, so that scanners don't complain about this file.
        let key = ["ghp", "_16C7e42F292c6912E7710c838347Ae178B4a"].concat();
        assert_eq!(hits(&format!("use {key}.")), [&key]);
        assert_eq!(hits(&format!("a\\n{key}")), [&key]);
        assert!(hits("sk-learn-is-a-library-for-machine-learning-in-python").is_empty());
    }

    #[test]
    fn web_tokens_are_taken_as_a_whole() {
        let token = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJzaXRvIn0.dGhpcyBpcyBub3QgcmVhbA";
        assert_eq!(hits(&format!("Bearer {token}, and")), [token]);
        assert!(hits("eyJhbGciOiJIUzI1NiJ9 alone").is_empty());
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
        assert!(hits(&format!("-----BEGIN CERTIFICATE-----\n{body}")).is_empty());
    }
}
