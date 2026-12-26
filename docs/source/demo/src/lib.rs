//! The sieve on the start page. It is sito itself, compiled for the browser.
//!
//! The page writes a text into memory, calls [`sift`] and reads JSON back. The text stays in the tab.
//! `AGENTS.md` says how to build it.

use std::cell::RefCell;
use std::ops::Range;

use serde_json::{Value, json};
use sito::always::Always;
use sito::clean::{CAREFUL, Cleaner, find, name, questions};
use sito::command::arguments;
use sito::known::{blocks, known};
use sito::piece::{Look, pieces};
use sito::public::is_public;
use sito::weights::Guesser;

thread_local! {
    static TEXT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static ANSWER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Makes room for a text of this many bytes and says where it goes.
#[unsafe(no_mangle)]
pub extern "C" fn room(length: usize) -> *mut u8 {
    TEXT.with_borrow_mut(|text| {
        text.clear();
        text.resize(length, 0);
        text.as_mut_ptr()
    })
}

/// Looks at the text and returns the length of the answer, which [`answer`] points to.
#[unsafe(no_mangle)]
pub extern "C" fn sift() -> usize {
    let text = TEXT.with_borrow(|text| String::from_utf8_lossy(text).into_owned());
    let bytes = report(&text).to_string().into_bytes();
    ANSWER.with_borrow_mut(|answer| {
        *answer = bytes;
        answer.len()
    })
}

/// Where the answer is.
#[unsafe(no_mangle)]
pub extern "C" fn answer() -> *const u8 {
    ANSWER.with_borrow(|answer| answer.as_ptr())
}

/// What the pipe and the hook leave of a text, in parts. A part is plain text, or a string that somebody
/// could take for a secret together with what became of it and why.
pub fn report(text: &str) -> Value {
    let cleaned = Cleaner::default().clean(text, false);
    let mut marks = strings(text);
    marks.sort_by_key(|mark| mark.place.start);

    let (mut parts, mut done) = (Vec::new(), 0);
    let plain = |from: usize, to: usize, parts: &mut Vec<Value>| {
        if from < to {
            parts.push(json!({ "text": text[from..to] }));
        }
    };
    for mark in marks {
        if mark.place.start < done {
            continue;
        }
        plain(done, mark.place.start, &mut parts);
        done = mark.place.end;
        let value = &text[mark.place.clone()];
        parts.push(json!({
            "text": value,
            "name": mark.secret.then(|| name(value)),
            "why": mark.why,
            "chance": mark.chance,
            "look": mark.look.map(numbers),
        }));
    }
    plain(done, text.len(), &mut parts);
    json!({ "parts": parts, "cleaned": cleaned, "limit": CAREFUL })
}

struct Mark {
    place: Range<usize>,
    secret: bool,
    why: &'static str,
    chance: Option<f32>,
    look: Option<Look>,
}

fn strings(text: &str) -> Vec<Mark> {
    let guesser = Guesser::default();
    let settled = |place: Range<usize>, secret, why| Mark {
        place,
        secret,
        why,
        chance: None,
        look: None,
    };
    let blocks = blocks(text);
    let mut marks: Vec<_> = (blocks.iter().filter(|block| !block.private))
        .map(|block| settled(block.place.clone(), false, "certificate"))
        .collect();
    let (known, asked) = (known(text, false), questions(text, false));
    let touches = |a: &Range<usize>, b: &Range<usize>| a.start < b.end && b.start < a.end;
    let found = find(text, false, CAREFUL, &guesser, &Always::default());
    for place in &found {
        let network = (asked.iter().filter(|(piece, _)| touches(piece, place)))
            .map(|(_, look)| (*look, guesser.chance(*look)))
            .find(|(look, chance)| look.is_credential() || *chance >= CAREFUL);
        let mut mark = settled(place.clone(), true, "name");
        if blocks.iter().any(|block| block.place == *place) {
            mark.why = "private key";
        } else if known.iter().any(|known| touches(known, place)) {
            let address = text[place.end..].starts_with('@');
            let command = arguments(text, false);
            let command = command.iter().any(|known| touches(known, place));
            mark.why = match (address, command) {
                (_, true) => "command",
                (true, false) => "password",
                (false, false) => "format",
            };
        } else if let Some((look, chance)) = network {
            let header = look.is_credential();
            mark.why = if header { "header" } else { "network" };
            mark.chance = (!header).then_some(chance);
            mark.look = Some(look);
        }
        marks.push(mark);
    }
    for (place, look) in asked {
        if !found.iter().any(|found| touches(found, &place)) {
            marks.push(Mark {
                place,
                secret: false,
                why: "network",
                chance: Some(guesser.chance(look)),
                look: Some(look),
            });
        }
    }
    // What neither ordinary code nor the network was asked about.
    let free = |place: &Range<usize>, marks: &[Mark]| {
        let apart = |mark: &Mark| mark.place.end <= place.start || place.end <= mark.place.start;
        marks.iter().all(apart)
    };
    for place in pieces(text, false) {
        if free(&place, &marks) {
            let look = Look::at(text, &place);
            let why = match (is_public(text, &place), look.is_identifier()) {
                (true, _) => "public",
                (_, true) => "identifier",
                _ => "checksum",
            };
            marks.push(settled(place, false, why));
        }
    }
    // A secret is one wherever it stands, also where nothing around it says so.
    let seen: Vec<_> = (marks.iter().filter(|mark| mark.secret))
        .map(|mark| text[mark.place.clone()].to_owned())
        .collect();
    for mark in marks.iter_mut().filter(|mark| !mark.secret) {
        if seen
            .iter()
            .any(|secret| *secret == text[mark.place.clone()])
        {
            (mark.secret, mark.why, mark.chance) = (true, "again", None);
        }
    }
    let short = |secret: &&String| {
        (7..sito::piece::SHORTEST).contains(&secret.len())
            && secret.bytes().any(|byte| byte.is_ascii_digit())
    };
    for secret in seen.iter().filter(short) {
        for (start, _) in text.match_indices(secret.as_str()) {
            let place = start..start + secret.len();
            if free(&place, &marks) {
                marks.push(settled(place, true, "again"));
            }
        }
    }
    marks
}

/// The 16 numbers that the network gets, in its order.
fn numbers(look: Look) -> Value {
    json!({
        "length": look.length,
        "digits": look.digits,
        "capitals": look.capitals,
        "hex": look.hex,
        "dashes": look.dashes,
        "slashes": look.slashes,
        "wordy": look.wordy,
        "turns": look.turns,
        "variety": look.variety,
        "longest_word": look.longest_word,
        "steps": look.steps,
        "written": look.written,
        "called_secret": look.called_secret,
        "called_public": look.called_public,
        "quoted": look.quoted,
        "assigned": look.assigned,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts put together again, with names in place of secrets.
    fn joined(report: &Value) -> String {
        let parts = report["parts"].as_array().unwrap().iter();
        parts
            .map(|part| part["name"].as_str().or(part["text"].as_str()).unwrap())
            .collect()
    }

    #[test]
    fn the_parts_say_the_same_as_sito() {
        let text = "\
commit 3f786850e387550fdab836ed7e6dc881de23001b
7c1e5b0d9a3f4826be71d05c94f3a8e2 came before its name
api_key=7c1e5b0d9a3f4826be71d05c94f3a8e2
redis://:hunter2@cache failed: wrong password hunter2, zażółć
DB_PASSWORD=kitten-7
Authorization: Bearer 9fKq2LxT7vRb0WmZ3nYc
-----BEGIN PRIVATE KEY-----
MIIEvQIBADANBgkqhkiG9w0BAQ
-----END PRIVATE KEY-----
worker-node-europe-west-12 is up";
        let report = report(text);
        assert_eq!(joined(&report), report["cleaned"]);
        let whys: Vec<_> = (report["parts"].as_array().unwrap().iter())
            .filter_map(|part| part["why"].as_str())
            .collect();
        let expected = [
            "checksum",
            "again",
            "network",
            "password",
            "again",
            "name",
            "header",
            "private key",
            "identifier",
        ];
        assert_eq!(whys, expected);
    }

    #[test]
    fn the_tests_of_sito_agree_too() {
        for text in [
            include_str!("../../../../README.md"),
            include_str!("../../../../src/known.rs"),
            include_str!("../../../../src/guess.rs"),
            include_str!("../../../../src/piece.rs"),
            include_str!("../../../../Cargo.lock"),
            include_str!("../../../../examples/test_vectors.txt"),
        ] {
            let report = report(text);
            assert_eq!(joined(&report), report["cleaned"]);
        }
    }
}
