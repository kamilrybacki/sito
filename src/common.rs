//! What sito knows about names and values before anybody tells it: what passwords and keys are called, and what people
//! write there that is no secret.
//!
//! The lists come from the rules of other scanners, from the translations of large projects, and above all from counting: which
//! names stand in front of secrets in real projects, and what else stands behind them. The page *Compared with others* says how.

use crate::piece::Look;
use crate::public::{is_path_with_field, is_sealed};

/// What passwords are called. A star says that anything may stand in front, as in `PGPASSWORD`. The last lines are the same word in
/// other languages.
pub const PASSWORDS: &[&str] = &[
    "*password",
    "*passwd",
    "*pwd",
    "*passphrase",
    "pass",
    "dbpass",
    "userpass",
    "rootpass",
    "adminpass",
    "psw",
    "passwort",
    "kennwort",
    "contraseña",
    "contrasena",
    "senha",
    "mot de passe",
    "hasło",
    "haslo",
    "wachtwoord",
    "lösenord",
    "salasana",
    "heslo",
    "jelszó",
    "şifre",
    "пароль",
    "密码",
    "密碼",
    "パスワード",
    "비밀번호",
];
/// What keys are called. Too often, a word such as `my-secret` stands behind these names, so the value has to look random.
pub const KEYS: &[&str] = &[
    "secret",
    "*api key",
    "secret key",
    "access key",
    "encryption key",
    "secret token",
];

/// Words that people write where a real value has to go, in small letters and in order.
const EXAMPLES: &str = "\
a abc abcd abcdef abcdefg abcdefgh access account actual admin adminadmin administrator \
airflow alice an and another any api app application asd asdf asdfg ask attacker auth \
author aws azure bad banana bar base64 basic baz bearer best blah bob bogus boss bot \
broken browser ca cassandra ceph cert certificate certs change changed changeit changeme \
changing choose ci client cloud cluster code codecov complex config consul consumer \
correct couchbase credential credentials custom daemon data database day db dead default \
delete deleted demo deny dev developer development different django docker domain drupal \
dummy echo elastic email empty encoded encrypt encrypted encryption enter env example \
existing expected extremely fake file filtered final first fixme flask fleet foo foobar \
for friendica from front generate generated github gitlab good google grafana great \
greatest guest harbor hard hash hello here hex hi hidden hint hmac home host i id \
ignored in incorrect ingress insert internal invalid is issue it jdbc jenkins job joomla \
keep kerberos key keyboard keycloak keystore kibana kube kubernetes ldap leaked legacy \
less letmein letters lib list little live load loaded local login long longer lorem love \
made magic mail main manager many mariadb masked master me minimum minio missing mock \
mongo moodle more most mqtt must my mypass mypassword mysecret mysql name need never new \
next nextcloud nginx nil no none nonexistent not notreal notused null number oauth of \
okta old omitted on one only open openssl operator or oracle other our own owner page \
part pass passcode passphrase passw passwd password person php phrase placeholder plain \
plaintext please pls policy postgres private prod production proxy public push pw pwd \
qux qwer qwert qwerty rabbit rabbitmq random read ready real redacted redirect redis \
registry removed replace required reset response right role root run sa safe saml sample \
sauce secret secrets secure sensitive server service servicepassword session set shared \
short should sign simple site smtp so some somepassword somerandom something sonar \
source special specified spring sso staging start static store stored string stripe \
strong such sunshine super supersecret sure symfony sys system team telegram temp \
temporarily temporary test tester testing testpass text that the then thing this time \
tls to todo token tomcat tool tools top topsecret travis true truststore try two type unencrypted \
unique unknown unsafe unsecure unsecured unused update updated url use user username \
vagrant val valid value vault version very verysecret welcome word wordpress words work \
worker world write wrong xx xxx xxxx xyz yes your yours zookeeper";
/// Words with a digit in them, which would look random otherwise.
const NAMES: &str = "a11y argon2 base64 e2e ec2 ed25519 h2 http2 i18n ipv4 ipv6 k3s k8s l10n log4j md5 n8n oauth2 p12 rs256 \
                     s3 sha1 sha256 sha512 utf8 web3 x509";
/// Nobody makes a shorter key. A password can be shorter.
const SHORTEST_KEY: usize = 6;
/// The word for password in other languages, or a part of it. Whatever has it is a translation.
const TRANSLATIONS: &str = "adgangskode|awal uffir|contrase|contrasi|cyfrinair|facal-faire|ger-tremen|geslo|haslo|hasło|\
    hesl|jelsz|kata laluan|kata sandi|katasandi|kennwort|kodeord|losenord|lösenord|lozinka|lykilor|mot de pas|motdepasse|\
    palavra-pas|parola|parole|paroli|parool|pasahitz|pasfhocal|passa-parol|passord|passwird|passwort|passwuert|pasvort|\
    salasana|senha|sifra|slaptaz|slaptaž|wachtwo|wagwoor|şifre|лозинк|парол|密码|密碼|パスワード|비밀번호|패스워드";
/// Letters that lie next to each other on a keyboard, besides those that follow each other in the alphabet.
const NEIGHBOURS: &str =
    "qw we er rt ty as sd df fg zx xc cv vb bn nm 09 90 9a f0 a1 1b b2 2c c3 3d";

/// Whether a value behind one of the names is something else than a secret: an example, a text, a version, a part of code.
/// With `random`, it also is if it consists of words.
pub fn is_harmless(value: &str, random: bool) -> bool {
    let small = value.to_lowercase();
    let has_digit = value.bytes().any(|byte| byte.is_ascii_digit());
    let foreign = || {
        value.contains("\\u")
            || value.contains("\\x")
            || !has_digit && small.chars().any(|c| !c.is_ascii() && c.is_alphabetic())
    };
    is_code(value)
        || is_number(value)
        || foreign()
        || TRANSLATIONS.split('|').any(|word| small.contains(word))
        || is_label(value)
        || is_place(value)
        || is_pattern(&small)
        || is_sequence(&small)
        || is_example(value)
        || is_path_with_field(value)
        || is_sealed(value)
        || random && (value.len() < SHORTEST_KEY || is_wordy(value))
}

/// How much of it looks like words, from 0 to 1.
fn wordy(value: &str) -> f32 {
    if value.len() < 2 {
        0.0
    } else {
        Look::at(value, &(0..value.len())).wordy
    }
}

/// `).append(`, `function(`, `a => b`
fn is_code(value: &str) -> bool {
    let call = value.rfind('(').is_some_and(|at| {
        value[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_')
            && !value[at..].contains(')')
    });
    value.starts_with([')', ']', '}', ',', '+', ';', ':', '|', '&', '*'])
        || value.ends_with([',', ':'])
        || call
        || value.contains(").")
        || value.contains("=>")
        || value.contains("function")
}

/// `0x80090033`, `^1.0.0`, `4.17.4-2ubuntu3.1`, `2148073523`
fn is_number(value: &str) -> bool {
    if let Some(digits) = value.strip_prefix("0x") {
        return digits.len() <= 8 && digits.bytes().all(|b| b.is_ascii_hexdigit());
    }
    let version = value.trim_start_matches(['^', '~', '<', '>', '=', 'v']);
    let numbers = version.split(['-', '+', '~']).next().unwrap_or_default();
    let parts = numbers.split('.').count();
    let digits = numbers.bytes().all(|b| b.is_ascii_digit() || b == b'.') && !numbers.is_empty();
    digits
        && ((2..=4).contains(&parts)
            || value.len() == 10 && value.starts_with(['1', '2', '3', '4']))
}

/// One word with a capital letter, as on a button.
fn is_label(value: &str) -> bool {
    let word = value.trim_end_matches([':', '.', '?', '!']);
    let mut letters = word.chars();
    letters.next().is_some_and(|c| c.is_ascii_uppercase())
        && word.len() > 1
        && letters.all(|c| c.is_ascii_lowercase() || c == '-')
        && wordy(word) >= 0.5
}

/// Where something else is: an address, a file, the name of a value.
fn is_place(value: &str) -> bool {
    const ENDINGS: [&str; 20] = [
        ".pem", ".key", ".crt", ".txt", ".json", ".yaml", ".yml", ".p12", ".jks", ".env", ".cfg",
        ".conf", ".ini", ".py", ".js", ".ts", ".go", ".rb", ".php", ".html",
    ];
    let is_name = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    [
        "http://", "https://", "file://", "ftp://", "/", "./", "../", "~/",
    ]
    .iter()
    .any(|start| value.starts_with(start))
        || value
            .get(1..3)
            .is_some_and(|drive| [":\\", ":/"].contains(&drive))
        || ENDINGS.iter().any(|end| value.ends_with(end))
        || value.contains('.') && value.split('.').all(is_name)
}

/// `xxxx`, `aaaaaaaa`, `<your key>`, `...`: a form to fill in.
fn is_pattern(small: &str) -> bool {
    let bytes = small.as_bytes();
    let mut different: Vec<u8> = bytes.to_vec();
    different.sort_unstable();
    different.dedup();
    let repeated = bytes
        .windows(6)
        .any(|six| six.iter().all(|byte| *byte == six[0]));
    different.len() <= 2
        || repeated
        || [
            "xxxx", "...", "***", "%s", "%d", "your_", "your-", "example", "{}",
        ]
        .iter()
        .any(|part| small.contains(part))
        || small.contains('<') && small.contains('>')
}

/// `123456`, `abcdef0123456789`, `qwerty`
fn is_sequence(small: &str) -> bool {
    let bytes = small.as_bytes();
    let next = |pair: &&[u8]| {
        pair[0].abs_diff(pair[1]) <= 1
            || NEIGHBOURS
                .as_bytes()
                .chunks(3)
                .any(|known| known[..2] == **pair)
    };
    let steps = bytes.windows(2).filter(next).count();
    bytes.len() >= 3 && 4 * steps >= 3 * (bytes.len() - 1)
}

/// `test`, `my-secret-pw`, `changeme123`, `s3cret`: nothing but words that stand for a value.
fn is_example(value: &str) -> bool {
    let mut parts = parts(value).into_iter().peekable();
    parts.peek().is_some() && parts.all(|part| is_example_word(&part))
}

/// The words and numbers in a value, in small letters. `myPass` has two.
fn parts(value: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut last = ' ';
    for letter in value.chars() {
        let is_part = letter.is_ascii_alphanumeric() || letter == '$' || letter == '@';
        if !is_part || last.is_ascii_lowercase() && letter.is_ascii_uppercase() {
            parts.push(String::new());
        }
        if is_part {
            parts
                .last_mut()
                .expect("there is one")
                .push(letter.to_ascii_lowercase());
        }
        last = letter;
    }
    parts.retain(|part| !part.is_empty());
    parts
}

fn is_word(word: &str) -> bool {
    EXAMPLES.split(' ').any(|known| known == word)
}

fn is_example_word(part: &str) -> bool {
    let word = part.trim_matches(|c: char| c.is_ascii_digit());
    if word.is_empty() {
        return part.len() <= 4 || is_sequence(part);
    }
    if part.len() - word.len() <= 4 && (is_word(word) || word.len() > 4 && are_words(word, 3)) {
        return true;
    }
    // `p@ssw0rd`, `s3cret`
    let plain: String = part
        .chars()
        .map(|letter| match letter {
            '0' => 'o',
            '1' => 'i',
            '3' => 'e',
            '4' | '@' => 'a',
            '5' | '$' => 's',
            '7' => 't',
            other => other,
        })
        .collect();
    is_word(&plain)
}

/// Whether it's several words written together, such as `mysecretpassword`.
fn are_words(text: &str, most: usize) -> bool {
    is_word(text)
        || most > 0
            && (2..text.len() - 1).any(|at| {
                text.is_char_boundary(at)
                    && is_word(&text[..at])
                    && are_words(&text[at..], most - 1)
            })
}

/// `shop-2026-registry` or `SHOP_API_2`, how Kubernetes calls things and how variables are called: words and numbers with a line
/// between them, and at least one real word.
fn is_object(value: &str) -> bool {
    let one_case = !value.bytes().any(|b| b.is_ascii_lowercase())
        || !value.bytes().any(|b| b.is_ascii_uppercase());
    let small = value.to_ascii_lowercase();
    let is_number = |part: &str| part.len() <= 4 && part.bytes().all(|b| b.is_ascii_digit());
    let is_letters = |part: &str| part.bytes().all(|b| b.is_ascii_lowercase());
    let is_part = |part: &str| {
        !part.is_empty() && (is_number(part) || is_letters(part) || is_technical(part))
    };
    let is_real = |part: &str| {
        is_word(part) && part.len() >= 3
            || part.len() >= 4 && is_letters(part) && wordy(part) >= 0.6
    };
    let parts = || small.split(['-', '_']);
    one_case && parts().count() > 1 && parts().all(is_part) && parts().any(is_real)
}

fn is_technical(word: &str) -> bool {
    NAMES.split_whitespace().any(|name| name == word)
}

/// Whether most of a value is words: `google-client-secret`, `SecretsManager:GetValue`.
fn is_wordy(value: &str) -> bool {
    // `SecP256r1MLKEM768Secret` is what a type is called.
    let typical = ["Secret", "Token", "Bytes"];
    if typical.iter().any(|word| value.contains(word)) || value.contains(char::is_whitespace) {
        return true;
    }
    if !value.bytes().any(|byte| byte.is_ascii_digit()) {
        return value.contains(['-', '_', '/', ':', '.', ' ']) || wordy(value) >= 0.45;
    }
    if is_object(value) {
        return true;
    }
    let parts = parts(value);
    let words = parts.iter().filter(|part| {
        is_example_word(part)
            || is_technical(part)
            || part.bytes().all(|b| b.is_ascii_alphabetic()) && wordy(part) >= 0.5
    });
    let all: usize = parts.iter().map(String::len).sum();
    10 * words.map(|part| part.len()).sum::<usize>() >= 7 * all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stands_for_a_value_is_no_secret() {
        for value in [
            "test",
            "my-secret-pw",
            "changeme123",
            "s3cret",
            "P@ssw0rd",
            "mysecretpassword",
            "admin",
            "foo",
            "123456",
            "qwerty",
            "abcdef0123456789",
            "xxxxxxxx",
            "aaaaaaaaaaaa",
            "<your password>",
            "YOUR_PASSWORD",
            "sk_test_example",
            "Passwort",
            "Hasło użytkownika",
            "Contraseña",
            "密码错误",
            "Aucun:",
            "\\u0141\\u00f3",
            ").append(",
            "getpass(",
            "0x80090033",
            "^1.0.0",
            "4.17.4-2ubuntu3.1",
            "2148073523",
            "None,",
            "config.db.password",
            "/run/secrets/db",
            "secret.txt",
            "https://example.com",
        ] {
            assert!(is_harmless(value, false), "{value}");
        }
    }

    #[test]
    fn what_people_choose_is_one() {
        for value in [
            "hunter2",
            "swordfish",
            "kT9vLm2x",
            "Tr0ub4dor&3",
            "correct horse battery staple",
            "ybfyqpb806",
            "Summer-2024!",
            "K1ck!(me",
            "z5S4uDslg$*3§58",
            "12345Xbq967",
        ] {
            assert!(!is_harmless(value, false), "{value}");
        }
    }

    #[test]
    fn a_key_has_to_look_random() {
        for value in [
            "google-client-secret",
            "keycloak-tls",
            "MyTestDatabaseSecret-a1b2c3",
            "db-secret-1",
        ] {
            assert!(is_harmless(value, true), "{value}");
        }
        for value in ["9fKq2LxT", "x7#Kq9mP", "f8c07cf79094ec06", "QzXvKwTy"] {
            assert!(!is_harmless(value, true), "{value}");
        }
    }

    #[test]
    fn the_words_are_in_order() {
        let words: Vec<_> = EXAMPLES.split(' ').collect();
        assert!(words.is_sorted_by(|a, b| a < b));
        assert_eq!(NEIGHBOURS.len() % 3, 2);
    }
}
