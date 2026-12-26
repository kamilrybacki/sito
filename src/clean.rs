//! Puts it all together: finds secrets and replaces them.

use std::collections::{BTreeMap, HashSet};
use std::ops::Range;

use crate::always::{Always, Care, is_escaped, starts_inside};
use crate::command::{arguments, unfinished};
use crate::known::{blocks, known};
use crate::piece::{Look, SHORTEST, pieces};
use crate::public::{is_public, settled};
use crate::weights::Guesser;

/// How sure the network has to be when a secret is only reported. A false alarm can stop a commit.
pub const SURE: f32 = 0.5;
/// The same for taking secrets out, where a leak is worse than a word too many.
pub const CAREFUL: f32 = 0.25;

/// Strings that are left to the network: long, mixed, and nothing anybody has a rule for.
pub fn questions(text: &str, escaped: bool) -> Vec<(Range<usize>, Look)> {
    open_questions(text, escaped, &known(text, escaped))
}

/// The same if it's clear already what [`known`] says.
fn open_questions(text: &str, escaped: bool, known: &[Range<usize>]) -> Vec<(Range<usize>, Look)> {
    let settled: Vec<_> = (blocks(text).into_iter().map(|block| block.place))
        .chain(known.iter().cloned())
        .chain(settled(text))
        .collect();
    let open = |piece: &Range<usize>| {
        !is_public(text, piece)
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
pub fn find(
    text: &str,
    escaped: bool,
    sure: f32,
    guesser: &Guesser,
    always: &Always,
) -> Vec<Range<usize>> {
    let care = if sure < SURE { Care::Mask } else { Care::Scan };
    let mut found = known(text, escaped);
    let questions = open_questions(text, escaped, &found);
    found.extend(always.find(text, escaped, care));
    for (piece, look) in questions {
        if look.is_credential() || guesser.chance(look) >= sure {
            found.push(piece);
        }
    }
    let settled = settled(text);
    let is_settled = |range: &Range<usize>| {
        let next = settled.partition_point(|place| place.start <= range.start);
        next > 0 && range.end <= settled[next - 1].end
    };
    found.retain(|range| !is_settled(range));
    found.sort_by_key(|range| range.start);
    // What is on the list can contain something that is found anyway. Then all of it is one secret.
    let mut whole: Vec<Range<usize>> = Vec::with_capacity(found.len());
    for range in found {
        match whole.last_mut() {
            Some(last) if range.start < last.end => last.end = last.end.max(range.end),
            _ => whole.push(range),
        }
    }
    whole
}

/// What stands in for a secret. It depends only on the secret, so whoever reads the text can tell
/// secrets apart, even in different texts. Sixteen bits don't help anybody to guess a random key. A PIN or
/// a short password can be tried out until the bits fit, so they all have the same name.
pub fn name(secret: &str) -> String {
    if secret.len() < SHORTEST {
        return "[secret]".to_owned();
    }
    let hash = (secret.bytes()).fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    let short = hash ^ (hash >> 16) ^ (hash >> 32) ^ (hash >> 48);
    format!("[secret-{:04x}]", short & 0xffff)
}

/// More of them would take too long, because every text is searched for each.
const MOST: usize = 1000;
/// Shorter secrets are only taken out where something says what they are.
const RARE: usize = 7;

/// Places without overlaps, with their start and end.
type Places = BTreeMap<usize, usize>;

/// Adds places that are still free.
fn add(places: &mut Places, more: impl IntoIterator<Item = Range<usize>>) {
    for place in more {
        let before = places.range(..place.end).next_back();
        if before.is_none_or(|(_, end)| *end <= place.start) {
            places.insert(place.start, place.end);
        }
    }
}

/// How many quotes of JSON are in a text, without those that belong to a string.
fn quotes(json: &str) -> usize {
    let places = json.match_indices('"');
    places.filter(|(at, _)| !is_escaped(json, *at)).count()
}

/// Replaces secrets with their [`name`].
#[derive(Debug)]
pub struct Cleaner {
    seen: HashSet<String>,
    /// Those that aren't a piece by themselves, such as short passwords. The longest come first.
    odd: Vec<String>,
    /// How many were replaced, repetitions included.
    pub replaced: usize,
    sure: f32,
    guesser: Guesser,
    always: Always,
    /// The lines before, if they have the name of a secret that comes in the next one, or a command that goes on.
    above: Option<String>,
}

impl Default for Cleaner {
    fn default() -> Self {
        Self::new(CAREFUL, Guesser::default(), Always::default())
    }
}

impl Cleaner {
    /// Takes out what the network is at least this sure about, from 0 to 1, and what is
    /// always secret.
    pub fn new(sure: f32, guesser: Guesser, always: Always) -> Self {
        let mut cleaner = Self {
            seen: HashSet::new(),
            odd: Vec::new(),
            replaced: 0,
            sure,
            guesser,
            always: Always::empty(),
            above: None,
        };
        for value in always.values() {
            cleaner.look_for(value);
        }
        cleaner.always = always;
        cleaner
    }

    /// Takes this out wherever it stands.
    fn look_for(&mut self, value: &str) {
        if self.odd.len() < MOST && !self.odd.iter().any(|known| known == value) {
            let longer = self.odd.partition_point(|odd| odd.len() >= value.len());
            self.odd.insert(longer, value.to_owned());
        }
    }

    /// The text with a name in place of each secret. `escaped` is for text inside of JSON, where `\n` is two
    /// characters.
    pub fn clean(&mut self, text: &str, escaped: bool) -> String {
        let mut out = String::with_capacity(text.len());
        let mut done = 0;
        let found = find(text, escaped, self.sure, &self.guesser, &self.always);
        let mut secrets: Places = found.into_iter().map(|s| (s.start, s.end)).collect();
        let above = self.above.take().filter(|_| !escaped);
        if let Some(above) = &above {
            let both = above.clone() + text;
            let mut found = self.always.find(&both, false, Care::Mask);
            found.extend(arguments(&both, false));
            let below = found.into_iter().filter(|place| place.start >= above.len());
            let below = below.map(|place| place.start - above.len()..place.end - above.len());
            add(&mut secrets, below);
        }
        if !escaped {
            let command = unfinished(&(above.unwrap_or_default() + text)).map(str::to_owned);
            self.above = command.or_else(|| self.always.announced(text));
        }
        for (&start, &end) in &secrets {
            let value = &text[start..end];
            // Those without a digit could be ordinary words elsewhere.
            let odd = value.len() >= RARE
                && value.bytes().any(|b| b.is_ascii_digit())
                && pieces(value, false).first() != Some(&(0..value.len()));
            if self.seen.insert(value.to_owned()) && odd {
                self.look_for(value);
            }
        }
        // What was a secret next to its name still is one where it stands alone.
        if !self.seen.is_empty() || !self.odd.is_empty() {
            let mut again: Vec<_> = pieces(text, escaped);
            again.retain(|piece| self.seen.contains(&text[piece.clone()]));
            for value in &self.odd {
                let quoted = escaped.then(|| value.replace('\\', "\\\\").replace('"', "\\\""));
                let value = quoted.as_ref().unwrap_or(value);
                // The first letter could belong to an escape such as `\n`.
                let places = (text.match_indices(value.as_str()))
                    .filter(|(start, _)| !escaped || !is_escaped(text, *start));
                again.extend(places.map(|(start, _)| start..start + value.len()));
            }
            add(&mut secrets, again);
        }
        let mut inside = starts_inside(text, escaped);
        for (start, end) in secrets {
            let value = &text[start..end];
            let before = &text[done..start];
            inside ^= quotes(before) % 2 == 1;
            out += before;
            // In JSON, a number becomes a string.
            let quote = if escaped && !inside { "\"" } else { "" };
            out += &format!("{quote}{}{quote}", name(value));
            inside ^= quotes(value) % 2 == 1;
            self.seen.insert(value.to_owned());
            done = end;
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
        let expected = "redis://:[secret]@cache failed: wrong password [secret]";
        assert_eq!(Cleaner::default().clean(text, false), expected);
    }

    #[test]
    fn names_stay_the_same_and_have_a_fixed_length() {
        assert_eq!(name(KEY), name(KEY));
        assert_ne!(name(KEY), name("something else entirely"));
        assert_eq!(name(KEY).len(), "[secret-0000]".len());
        // Ten thousand of them could be tried out.
        assert_eq!(name("4711"), name("4712"));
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

    /// With a list of what is always secret, and a variable.
    fn with(list: &str, variable: (&str, &str)) -> Cleaner {
        let mut always = Always::parse(list).0;
        let (name, value) = variable;
        always.look_up([(name.to_owned(), value.to_owned())].into_iter());
        Cleaner::new(CAREFUL, Guesser::default(), always)
    }

    #[test]
    fn what_is_on_the_list_goes_with_or_without_its_name() {
        let mut cleaner = with("PIN =\ntoken id =", ("DOOR_PIN", "sword\"fish"));
        let uuid = "6f9619ff-8b86-d011-b42d-00c04fc964ff";
        assert_eq!(cleaner.clean(uuid, false), uuid);
        let text = format!("PIN=4711 token_id={uuid}, then {uuid} and sword\"fish");
        let expected = format!(
            "PIN=[secret] token_id={0}, then {0} and [secret]",
            name(uuid)
        );
        assert_eq!(cleaner.clean(&text, false), expected);
        // Four digits could be anything elsewhere.
        assert_eq!(cleaner.clean("room 4711", false), "room 4711");
        assert_eq!(cleaner.different(), 3);
        // As in Kubernetes, one line after the other.
        assert_eq!(cleaner.clean("- name: PIN\n", false), "- name: PIN\n");
        let value = cleaner.clean("  value: \"4711\"\n", false);
        assert_eq!(value, "  value: \"[secret]\"\n");
        assert_eq!(cleaner.clean("value: 4711\n", false), "value: 4711\n");
    }

    #[test]
    fn a_command_goes_on_in_the_next_line() {
        let mut cleaner = Cleaner::default();
        for (line, expected) in [
            ("curl \\\n", "curl \\\n"),
            ("  --silent \\\n", "  --silent \\\n"),
            ("  -u app:kw7tz4mn \\\n", "  -u app:[secret] \\\n"),
            ("  https://example.com\n", "  https://example.com\n"),
            ("  -u app:tz4mnkw7\n", "  -u app:tz4mnkw7\n"),
            ("  - redis-cli\n", "  - redis-cli\n"),
            ("  - -a\n", "  - -a\n"),
            ("  - \"mn4tz7kw\"\n", "  - \"[secret]\"\n"),
        ] {
            assert_eq!(cleaner.clean(line, false), expected);
        }
    }

    #[test]
    fn json_stays_json() {
        let mut cleaner = with("PIN =", ("MY_PIN", "n1234567"));
        for (json, expected) in [
            (r#"{"pin":4711,"a":[1]}"#, r#"{"pin":"[secret]","a":[1]}"#),
            (r#"{"pin": "4711"}"#, r#"{"pin": "[secret]"}"#),
            (
                r#"{"a":"pin=4711","b":"\"'"}"#,
                r#"{"a":"pin=[secret]","b":"\"'"}"#,
            ),
            (
                r#"{"a":"b\n1234567 n1234567"}"#,
                r#"{"a":"b\n1234567 [secret]"}"#,
            ),
            (r#"b\nPIN=4711\n"#, r#"b\nPIN=[secret]\n"#),
        ] {
            assert_eq!(cleaner.clean(json, true), expected);
        }
    }
}
