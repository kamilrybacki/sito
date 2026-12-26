//! Secrets that say what they are, and long strings that say they are none. No network needed.

use std::ops::Range;
use std::sync::LazyLock;

use crate::command::arguments;
use crate::common::is_harmless;

/// How a kind of key begins, and how long the rest is at least. Most services say so in their documentation. The others are in
/// the rules of gitleaks and betterleaks (MIT) or of Nosey Parker and Kingfisher (Apache 2.0).
///
/// This is one text because a compiler puts strings right behind each other. In the program, `sk_live_` and what follows then
/// looked like a key to other scanners.
const PREFIXES: &str = "
    # Cloud
    AKIA 16, ASIA 16, ABSK 100, LTAI 17, AIza 35, GOCSPX- 28, dop_v1_ 64, doo_v1_ 64, dor_v1_ 64, dos_v1_ 64, dapi 32,
    cfat_ 40, cfk_ 40, cfut_ 40, cfoat_ 40, vcp_ 24, vci_ 24, vca_ 24, vcr_ 24, vck_ 24, fm1a_ 100, fm1r_ 100,
    fm2_ 100, fo1_ 43, HRKU-AA 58, rnd_ 28, tk-us- 48, ucat_ 24,
    # Code
    ghp_ 36, gho_ 36, ghu_ 36, ghs_ 36, ghr_ 36, github_pat_ 40, glpat- 20, gldt- 20, glrt- 20, glrtr- 20, glcbt- 20,
    gljsrt- 20, glptt- 40, glft- 20, glimt- 25, glagent- 40, glwt- 20, glsoat- 20, glffct- 20, glhcat- 20, gloas- 60,
    GR1348941 20, ATATT3 60, ATBB 28, BBDC- 32, npm_ 36, pypi-AgEI 50, rubygems_ 48, cio 32, CLOJARS_ 60, oy2 43,
    packagist_acs_ 60, packagist_out_ 60, packagist_ort_ 60, dckr_pat_ 24, dckr_oat_ 32, AKCp 65, CCIPAT_ 60,
    CCIPRJ_ 60, bkua_ 40, bkpat_ 50, mergify_application_key_ 40, sgp_ 40, squ_ 40, sqp_ 40, sqa_ 40, tuist_ 45,
    ico- 32, ddp_ 36, ddo_ 36, vtwn_ 20, waka_ 36,
    # Models
    sk-ant- 20, sk-proj- 20, sk- 32, hf_ 30, api_org_ 34, gsk_ 40, r8_ 37, pplx- 48, xai- 70, nvapi- 60, csk- 48,
    tgp_v1_ 43, jina_ 60, tvly- 32, fc- 32, llx- 44, lsv2_pt_ 43, lsv2_sk_ 43, wandb_v1_ 70, e2b_ 40, dtn_ 64,
    lbx_ 43, sk_car_ 20,
    # Money
    sk_live_ 20, rk_live_ 20, sk_test_ 20, rk_test_ 20, sk_prod_ 20, rk_prod_ 20, whsec_ 24, shpat_ 32, shpss_ 32,
    shpca_ 32, shppa_ 32, sq0atp- 22, sq0csp- 43, rzp_live_ 14, FLWSECK- 12, FLWSECK_TEST- 12, xnd_production_ 50,
    mercury_production_ 50, ramp_sec_ 48, polar_oat_ 20, polar_pat_ 20, polar_at_ 20, duffel_live_ 43,
    duffel_test_ 43, shippo_live_ 40, shippo_test_ 40, EZAK 54, EZTK 54,
    # Chat and mail
    xoxb- 20, xoxp- 20, xoxa- 20, xoxr- 20, xoxs- 20, xoxc- 60, xoxd- 60, xoxe- 60, xapp- 20, xkeysib- 64, re_ 33,
    nyk_ 60, os_v2_app_ 100, os_v2_org_ 100, samsara_api_ 26,
    # Servers and data
    tskey- 20, AGE-SECRET-KEY- 50, SWMKEY-1- 40, SWMTKN-1- 70, sntrys_ 40, sntryu_ 60, glsa_ 32, glc_ 32, NRAK- 27,
    NRII- 32, phx_ 41, rootly_ 60, essu_ 60, napi_ 60, pscale_oauth_ 32, pscale_pw_ 32, pscale_tkn_ 32, mdb_sa_sk_ 40,
    CCDB1_ 60, pcsk_ 60, sb_secret_ 31, sbp_ 40,
    # Everything else
    lin_api_ 40, ntn_ 40, figd_ 36, pul- 40, PMAK- 59, PMAT- 26, apify_api_ 34, aio_ 28, p8e- 32, authress_ 56,
    cal_live_ 32, dnkey- 80, fio-u- 64, ion_ 42, lip_ 20, pina_ 20, pnu_ 36, pnb_ 36, rdme_ 70, s-s4t2af- 64,
    s-s4t2ud- 64, sm_aat_ 16, sm_pat_ 16, sm_sat_ 16, unkey_ 20, zpka_ 41, ops_eyJ 200,
";

/// Tokens in parts, separated by dots: the beginning, and how many characters follow at least.
const DOTTED: &[(&str, usize)] = &[
    ("eyJ", 30),
    ("hvs.", 24),
    ("hvb.", 24),
    ("hvr.", 24),
    ("SG.", 60),
    ("v2.local.", 32),
    ("v2.public.", 32),
    ("v4.local.", 32),
    ("v4.public.", 32),
    ("dt0c01.", 80),
    ("dp.pt.", 40),
    ("dp.st.", 40),
    ("dp.ct.", 40),
    ("dp.sa.", 40),
    ("dp.scim.", 40),
    ("dp.audit.", 40),
    ("mlsn.", 60),
    ("ya29.", 20),
];

/// Addresses with a key in the last step of the path, and how long that is at least.
const ADDRESSES: &[(&str, usize)] = &[
    ("hooks.slack.com/services/", 20),
    ("hooks.slack.com/workflows/", 20),
    ("hooks.slack.com/triggers/", 20),
    ("discord.com/api/webhooks/", 60),
    ("discordapp.com/api/webhooks/", 60),
];

fn is_part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
}

/// Keys with a known beginning, tokens, private keys, and passwords in addresses and commands, in order.
pub fn known(text: &str, escaped: bool) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for block in blocks(text) {
        if block.private {
            found.push(block.place);
        }
    }
    found.extend(passwords(text));
    found.extend(arguments(text, escaped));
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        // In JSON, `\n` would stick to the front.
        if escaped && bytes[at] == b'\\' {
            at += 2;
            continue;
        }
        if !is_part(bytes[at]) {
            if bytes[at] == b':' {
                found.extend(bot(bytes, at));
            }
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

/// The entries of [`PREFIXES`].
fn prefixes() -> impl Iterator<Item = (&'static str, usize)> {
    let lines = PREFIXES
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'));
    let entries = lines
        .flat_map(|line| line.split(','))
        .map(str::trim)
        .filter(|entry| !entry.is_empty());
    entries.map(|entry| {
        let (prefix, least) = entry.split_once(' ').expect("a beginning and a length");
        (prefix, least.parse().expect("a length"))
    })
}

/// How all the keys begin that need no network.
pub fn formats() -> impl Iterator<Item = &'static str> {
    prefixes()
        .chain(DOTTED.iter().copied())
        .map(|(beginning, _)| beginning)
}

/// The addresses in front of a key.
pub fn addresses() -> impl Iterator<Item = &'static str> {
    ADDRESSES.iter().map(|(address, _)| *address)
}

/// The beginnings with the same first letter as this word. There are too many to compare all of them each time.
fn beginnings(word: &str) -> impl Iterator<Item = &'static (&'static str, usize)> {
    static SORTED: LazyLock<Vec<Vec<(&str, usize)>>> = LazyLock::new(|| {
        let mut sorted = vec![Vec::new(); 128];
        for entry in prefixes() {
            sorted[usize::from(entry.0.as_bytes()[0])].push(entry);
        }
        sorted
    });
    let first = word.bytes().next().map(usize::from);
    first
        .and_then(|first| SORTED.get(first))
        .into_iter()
        .flatten()
}

fn starts_a_key(word: &str) -> bool {
    let mailgun = word.strip_prefix("key-");
    let hex = |rest: &str| rest.len() == 32 && rest.bytes().all(|b| b.is_ascii_hexdigit());
    mailgun.is_some_and(hex)
        || beginnings(word).any(|(prefix, least)| {
            word.strip_prefix(prefix).is_some_and(|key| {
                // `re_export_the_names_of_2_modules` is a name. In keys, lines are rare.
                let lines = key
                    .bytes()
                    .filter(|byte| matches!(byte, b'_' | b'-'))
                    .count();
                let has_digit = key.bytes().any(|byte| byte.is_ascii_digit());
                key.len() >= *least && has_digit && 6 * lines <= key.len()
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

/// The key in the address of a webhook, which begins without its `https://` here.
fn webhook(address: &str) -> Option<Range<usize>> {
    let (host, least) = (ADDRESSES.iter()).find(|(host, _)| address.starts_with(host))?;
    let path = &address.as_bytes()[host.len()..];
    let length = path
        .iter()
        .take_while(|byte| is_part(**byte) || **byte == b'/')
        .count();
    let end = host.len() + length;
    let key = address[..end].rsplit('/').next().unwrap_or_default();
    (key.len() >= *least).then(|| end - key.len()..end)
}

/// The key of a bot for Telegram, `1234567890:AA…`, if this is its colon. The number in front is no secret.
fn bot(bytes: &[u8], colon: usize) -> Option<Range<usize>> {
    const LENGTH: usize = 35;
    let key = &bytes[colon + 1..];
    if !key.starts_with(b"AA") {
        return None;
    }
    let number = (bytes[..colon].iter().rev())
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    let length = key.iter().take_while(|byte| is_part(**byte)).count();
    ((8..=10).contains(&number) && length == LENGTH).then(|| colon + 1..colon + 1 + LENGTH)
}

/// The password in `scheme://user:password@host`, and the key in the address of a webhook.
fn passwords(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices("://") {
        let from = at + 3;
        let ends = |c: char| c.is_whitespace() || "/\"'`<>\\,;".contains(c);
        let host = &text[from..];
        if let Some(key) = webhook(host) {
            found.push(from + key.start..from + key.end);
        }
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
        if password.len() >= 3 && !filled_in && !is_harmless(password, false) {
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
pub fn is_public_nkey(word: &str) -> bool {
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
        assert!(is_public_nkey(rest));
        let seed = format!("SU{rest}");
        assert_eq!(hits(&seed), [&seed]);
    }
}
