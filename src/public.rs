//! What looks like a secret and is meant to be seen: ciphertext, checksums, public keys, pictures, and names that only say
//! where a secret is.
//!
//! None of this needs a guess, so the network isn't asked. Every rule wants the exact form. Whoever wants to hide a secret in such a
//! form can also encode it, and nothing here helps against that.

use std::ops::Range;

use crate::known::is_public_nkey;

/// Bytes in front of a string that are looked at.
const CONTEXT: usize = 120;

/// The public keys of SSH, by how each kind begins in Base64.
const SSH: [&str; 5] = [
    "AAAAB3NzaC1yc2E",
    "AAAAC3NzaC1lZDI1NTE5",
    "AAAAE2VjZHNhLXNoYTIt",
    "AAAAGnNrLXNzaC1lZDI1NTE5",
    "AAAAInNrLWVjZHNhLXNoYTIt",
];

/// What stands right in front of a checksum in hexadecimal digits, and how many of them there are.
const SUMS: [(&str, usize); 5] = [
    ("md5:", 32),
    ("sha1:", 40),
    ("sha256:", 64),
    ("sha384:", 96),
    ("sha512:", 128),
];

/// Files that people list with their checksum. `.key` and `.pem` aren't here, because `api.key` is a name of a setting.
const FILES: &str = "bin bz2 c cc cpp css csv dll exe gguf go gz h html ico java jpeg jpg js json jsonl lock map md mjs model onnx \
                     parquet pdf php png proto py rb rs safetensors sh so sql svg tar tgz toml ts tsx txt wasm webp whl woff \
                     woff2 xml xz yaml yml zip";

/// Where the first step of a path is the name of an account, and some of these look random.
const HOSTS: [&str; 4] = [
    "github.com/",
    "gitlab.com/",
    "bitbucket.org/",
    "huggingface.co/",
];

/// What Helm and Kubernetes call the name of a Secret, in small letters and without signs.
const NAMES_OF_SECRETS: [&str; 4] = ["existingsecret", "secretname", "secretref", "secretkeyref"];

/// Places that are no secret as a whole, in order: values that SOPS has encrypted, and pictures or fonts inside of a page.
pub fn settled(text: &str) -> Vec<Range<usize>> {
    let sops = (text.match_indices(SOPS)).filter_map(|(at, _)| Some(at..at + sops(&text[at..])?));
    let media = text.match_indices(";base64,").filter_map(|(at, sign)| {
        let from = text.floor_char_boundary(at.saturating_sub(60));
        let kind = &text[from..at];
        let kind = &kind[kind.rfind("data:")? + "data:".len()..];
        let is_media = ["image/", "font/", "audio/", "video/"]
            .iter()
            .any(|start| kind.starts_with(start));
        let start = at + sign.len();
        let content = text.as_bytes()[start..]
            .iter()
            .take_while(|byte| is_base64(**byte));
        is_media.then(|| start..start + content.count())
    });
    let mut found: Vec<_> = sops.chain(media).collect();
    found.sort_by_key(|place| place.start);
    found
}

const SOPS: &str = "ENC[AES256_GCM,data:";

/// The length of `ENC[AES256_GCM,data:…,iv:…,tag:…,type:str]`, if all of it is there.
fn sops(text: &str) -> Option<usize> {
    let mut at = SOPS.len();
    let mut skip = |sign: &str, least: usize, most: usize| {
        let length = text.as_bytes()[at..]
            .iter()
            .take_while(|byte| is_base64(**byte))
            .count();
        at += length;
        let fits = (least..=most).contains(&length) && text[at..].starts_with(sign);
        at += sign.len();
        fits.then_some(())
    };
    skip(",iv:", 0, usize::MAX)?;
    skip(",tag:", 43, 44)?;
    skip(",type:", 22, 24)?;
    skip("]", 3, 8)?;
    Some(at)
}

fn is_base64(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=')
}

/// Whether a string is meant to be seen, by what it is or by what stands around it.
pub fn is_public(text: &str, piece: &Range<usize>) -> bool {
    let word = &text[piece.clone()];
    let from = text.floor_char_boundary(piece.start.saturating_sub(CONTEXT));
    let (before, after) = (&text[from..piece.start], &text[piece.end..]);
    is_public_nkey(word)
        || SSH.iter().any(|start| word.starts_with(start))
        || is_sum(before, word, after)
        || is_version(before, word)
        || HOSTS.iter().any(|host| before.ends_with(host)) && !after.starts_with(['@', ':'])
        || names_a_secret(before, word)
        || is_reference(before, word, after)
}

/// `sha256:9f86…`, `h1:…=` in a `go.sum`, `"tokenizer.json": "9f86…"`
fn is_sum(before: &str, word: &str, after: &str) -> bool {
    if before.ends_with("h1:") || before.ends_with("h1:/") {
        let length = word.trim_end_matches('=').len();
        return (40..=43).contains(&length) && (length < word.len() || after.starts_with('='));
    }
    if !word.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return false;
    }
    let called = |(sign, length): &(&str, usize)| before.ends_with(sign) && word.len() == *length;
    let is_file = || {
        let file = before.trim_end_matches([' ', '"', '\'', '\\', '`', ':', '=']);
        let end = file.rsplit('.').next().unwrap_or_default();
        file.len() < before.len()
            && end.len() < file.len()
            && FILES.split(' ').any(|known| known == end)
    };
    SUMS.iter().any(called) || matches!(word.len(), 32 | 40 | 64 | 96 | 128) && is_file()
}

/// `v0.5.1-0.20240101120000-ab12cd34ef56`, how Go names a commit without a version.
fn is_version(before: &str, word: &str) -> bool {
    // `v0.0.0-2024…-ab12…` is cut after the last point.
    let word = word.strip_prefix("0-").unwrap_or(word);
    before.ends_with(['.', '-'])
        && word.split_once('-').is_some_and(|(time, commit)| {
            time.len() == 14
                && time.bytes().all(|byte| byte.is_ascii_digit())
                && commit.len() == 12
                && commit.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

/// `existingSecret: shop-2026-db`: what the Secret is called and not what's in it.
fn names_a_secret(before: &str, word: &str) -> bool {
    let is_name = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    if !word.contains('-') || !word.bytes().all(is_name) {
        return false;
    }
    let name = before.trim_end_matches([' ', '"', '\'', '\\', ':', '=']);
    let start = name
        .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || "_-".contains(c))
        .len();
    let mut name = name[start..].to_ascii_lowercase();
    name.retain(|c| c.is_ascii_alphanumeric());
    NAMES_OF_SECRETS.iter().any(|end| name.ends_with(end))
}

/// `shop/db#password`: where a secret is in Vault. All of it consists of names.
fn is_reference(before: &str, word: &str, after: &str) -> bool {
    let starts = !before.ends_with(|c: char| c.is_ascii_alphanumeric() || "/_-.#".contains(c));
    // Not all of a file with a single line, for every string in it.
    let after = &after[..after.floor_char_boundary(CONTEXT)];
    let is_part = |c: char| c.is_ascii_alphanumeric() || "_-#".contains(c);
    let field = after.len() - after.trim_start_matches(is_part).len();
    starts && after.starts_with('#') && is_path_with_field(&format!("{word}{}", &after[..field]))
}

/// The same for a whole value.
pub fn is_path_with_field(value: &str) -> bool {
    let Some((path, field)) = value.split_once('#') else {
        return false;
    };
    let is_name = |name: &str| {
        let digits = name.bytes().filter(u8::is_ascii_digit).count();
        name.starts_with(|c: char| c.is_ascii_lowercase())
            && name.len() <= 40
            && digits <= 4
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-.".contains(&b))
    };
    path.contains('/') && path.split('/').all(is_name) && is_name(field)
}

/// A value in a SealedSecret of Kubernetes. It begins with the length of the encrypted key in it, which is always the same.
pub fn is_sealed(value: &str) -> bool {
    value.len() > 700
        && value.starts_with("Ag")
        && value.as_bytes()[2].is_ascii_uppercase()
        && value.as_bytes()[2] <= b'D'
        && value.bytes().all(is_base64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::pieces;

    fn all_public(text: &str) -> bool {
        let pieces = pieces(text, false);
        !pieces.is_empty() && pieces.iter().all(|piece| is_public(text, piece))
    }

    const SUM: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
    const NOISE: &str = "9fKq2LxT7vRb0WmZ3nYc9fKq2LxT7vRb0WmZ3nYc9fK";

    #[test]
    fn what_is_meant_to_be_seen_is_public() {
        for text in [
            format!("aiosignal-1.4.tar.gz\", hash = \"sha256:{SUM}\""),
            format!("\"tokenizer.json\": \"{SUM}\""),
            format!("\"src/session_key.py\": \"{SUM}\","),
            format!("tokenizer/tokenizer.json: {SUM}"),
            format!("go-check-sumtype v0.2.2/go.mod h1:{}=", &NOISE[1..]),
            "sign v0.5.1-0.20240101120000-ab12cd34ef56".to_owned(),
            "golang.org/x/oauth2 v0.0.0-20240101120000-ab12cd34ef56/go.mod".to_owned(),
            format!("hostKey: ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI{NOISE}"),
            "token of https://github.com/hzmkqvwtrpxdbfg84213/kit".to_owned(),
            "existingSecret: shop-2026-registry".to_owned(),
            "token: n8n/openclaw-bridge#token".to_owned(),
        ] {
            assert!(all_public(&text), "{text}");
        }
    }

    #[test]
    fn only_the_exact_form_is() {
        for text in [
            // Names of settings, not of files.
            format!("api.key={SUM}"),
            format!("jwt.secret: {SUM}"),
            format!("secret: {SUM}"),
            format!("\"config.json\": \"{NOISE}\""),
            format!("h1:{NOISE}"),
            "key-20240101120000-ab12cd34ef567".to_owned(),
            "secretKey: shop-2026-registry".to_owned(),
            "password: 9fKq/2LxT7vRb0WmZ3nYc#x7".to_owned(),
            "https://github.com/a/b?token=9fKq2LxT7vRb0WmZ3nYc".to_owned(),
        ] {
            assert!(!all_public(&text), "{text}");
        }
    }

    #[test]
    fn ciphertext_and_pictures_are_settled_as_a_whole() {
        let (iv, tag) = ("A".repeat(43) + "=", "B".repeat(22) + "==");
        let value = format!("ENC[AES256_GCM,data:{NOISE},iv:{iv},tag:{tag},type:str]");
        let text = format!("token: {value}\nmac: \"{value}\"");
        let found: Vec<_> = settled(&text)
            .into_iter()
            .map(|place| &text[place])
            .collect();
        assert_eq!(found, [&value, &value]);
        for text in [
            format!("ENC[AES256_GCM,data:{NOISE}]"),
            format!("ENC[AES256_GCM,data:{NOISE},iv:short,tag:{tag},type:str]"),
            format!("data:text/plain;base64,{NOISE}"),
        ] {
            assert_eq!(settled(&text), [], "{text}");
        }
        let text = format!("<img src=\"data:image/png;base64,{NOISE}=\">");
        assert_eq!(&text[settled(&text)[0].clone()], format!("{NOISE}="));
    }

    #[test]
    fn a_sealed_value_is_long_and_begins_the_same() {
        assert!(is_sealed(&format!("AgB{}", NOISE.repeat(17))));
        assert!(!is_sealed(&format!("AgB{NOISE}")));
        assert!(!is_sealed(&NOISE.repeat(17)));
    }
}
