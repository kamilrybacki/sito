//! What is always secret, because somebody said so: a line with a comment, whatever stands behind a name,
//! or whatever begins like a certain kind of key.
//!
//! The network only looks at strings that are long and mixed enough. A PIN, a short password or a UUID is
//! nothing it could learn. But a person can say that whatever stands behind `DOOR_CODE` is secret, and that
//! takes no network. The file with the names never has a secret in it, so it can be committed.
//!
//! The list can only add secrets. So it does no harm if it comes from a folder that somebody else made.

use std::fs;
use std::io::Read;
use std::ops::Range;
use std::path::Path;

use crate::common::{KEYS, PASSWORDS, is_harmless};
use crate::piece::{Look, SECRET_WORDS};

/// In a line of a file, for a secret that sito doesn't recognize.
pub const COMMENT: &str = "sito:secret";
/// The name of the list, in the folder `.sito`.
pub const FILE: &str = "always.txt";
/// What a new file begins with.
pub const HEADER: &str = "\
# What is secret here, one per line. Never write a secret into this file.
#   DOOR_CODE =     whatever stands behind this name
#   acme_live_*     whatever begins like this
";

/// Larger files are no list of names.
const LARGEST: u64 = 100_000;
/// Every name is compared with every `=` and `:`.
const MOST: usize = 1000;
/// Shorter values are more likely a number or a letter from code.
const SHORTEST: usize = 3;
/// Few values are longer. Without a limit, a file with a single line and many names would take minutes.
const LONG: usize = 1000;
/// From here on, a value from the environment is taken out wherever it stands.
const RARE: usize = 7;

/// How much has to speak for a value without quotes, because in code it can be the name of something else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Care {
    /// For a scan, where a false alarm can stop a commit.
    Scan,
    /// For masking, where a leak is worse than a word too many.
    Mask,
    /// Somebody said that there's a secret in this very line.
    Told,
}

/// Who says that a name is one for secrets, and so how much is believed about the value behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    /// Somebody who knows this project.
    List,
    /// [`PASSWORDS`]. Values that everybody knows are none.
    Passwords,
    /// [`KEYS`]. The value has to look random, too.
    Keys,
}

impl Origin {
    /// Names that sito knows by itself stand in every kind of code. There, an agent would see too many
    /// names of values as secrets, so masking takes no more than a scan reports.
    fn care(self, care: Care) -> Care {
        match self {
            Self::List => care,
            Self::Passwords | Self::Keys => Care::Scan,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Name {
    /// Only letters and digits, in small letters.
    letters: Vec<char>,
    /// Counts for `PGPASSWORD`, too, where no new word begins.
    anywhere: bool,
    origin: Origin,
}

impl Name {
    fn new(name: &str, origin: Origin) -> Self {
        let anywhere = name.trim_start().starts_with('*');
        let letters = folded(name);
        Self {
            letters,
            anywhere,
            origin,
        }
    }

    /// A bit for its last letter. All that aren't ASCII share one.
    fn last(&self) -> u128 {
        self.letters.last().map_or(0, |letter| bit(*letter))
    }

    /// Whether there's enough to it.
    fn fits(&self) -> bool {
        self.letters.len() >= SHORTEST && self.letters.iter().any(|c| c.is_alphabetic())
    }
}

/// Names and beginnings that people have written down, and the names that sito knows by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Always {
    names: Vec<Name>,
    /// The last letters of all names, one bit for each in ASCII. Most names in a text end differently.
    last: u128,
    beginnings: Vec<String>,
    /// Values of variables with such a name.
    values: Vec<String>,
}

impl Default for Always {
    /// The names that sito knows by itself.
    fn default() -> Self {
        let mut always = Self::empty();
        let names = |names: &[&str], origin| -> Vec<_> {
            names.iter().map(|name| Name::new(name, origin)).collect()
        };
        always.names.extend(names(PASSWORDS, Origin::Passwords));
        always.names.extend(names(KEYS, Origin::Keys));
        always.last = always
            .names
            .iter()
            .map(Name::last)
            .fold(0, |all, one| all | one);
        always
    }
}

impl Always {
    /// Nothing is secret by its name.
    pub fn empty() -> Self {
        Self {
            names: Vec::new(),
            last: 0,
            beginnings: Vec::new(),
            values: Vec::new(),
        }
    }

    /// Reads the list. Lines that make no sense are left out, and the second part says which ones they are,
    /// but not what's in them, because it could be a secret.
    pub fn parse(text: &str) -> (Self, Vec<String>) {
        let (mut always, mut wrong) = (Self::empty(), Vec::new());
        for (line, number) in text.lines().zip(1..) {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if always.names.len() + always.beginnings.len() == MOST {
                wrong.push(format!("line {number} is one too many, {MOST} are enough"));
                break;
            }
            let fits = match (line.strip_suffix('='), line.strip_suffix('*')) {
                (Some(name), _) => {
                    always.add(name);
                    Name::new(name, Origin::List).fits()
                }
                (_, Some(beginning)) => {
                    let fits = beginning.len() >= SHORTEST && beginning.bytes().all(is_part);
                    if fits {
                        always.beginnings.push(beginning.to_owned());
                    }
                    fits
                }
                _ => false,
            };
            if !fits {
                wrong.push(format!(
                    "line {number} makes no sense. A name ends with `=`, the beginning of a key with `*`"
                ));
            }
        }
        (always, wrong)
    }

    /// Reads a file. Without one, there's nothing on the list.
    pub fn load(file: &Path) -> Result<(Self, Vec<String>), String> {
        // Not what a link leads to. In a folder from somebody else, that could be anything.
        let Ok(about) = fs::symlink_metadata(file) else {
            return Ok((Self::empty(), Vec::new()));
        };
        if !about.is_file() || about.len() > LARGEST {
            return Err("this isn't a list of names".to_owned());
        }
        let mut bytes = Vec::new();
        let read = fs::File::open(file).and_then(|f| f.take(LARGEST).read_to_end(&mut bytes));
        read.map_err(|error| error.to_string())?;
        Ok(Self::parse(&String::from_utf8_lossy(&bytes)))
    }

    /// Adds a name. Returns whether that's news, and not too short.
    pub fn add(&mut self, name: &str) -> bool {
        let name = Name::new(name, Origin::List);
        let news = name.fits() && !self.names.contains(&name);
        if news {
            self.last |= name.last();
            self.names.push(name);
        }
        news
    }

    /// Adds everything from another list. What it says counts for more.
    pub fn extend(&mut self, other: Self) {
        self.last |= other.last;
        self.names.splice(0..0, other.names);
        self.beginnings.extend(other.beginnings);
        self.values.extend(other.values);
    }

    /// Looks for names on the list among variables. What they contain is a secret even where no name stands.
    pub fn look_up(&mut self, variables: impl Iterator<Item = (String, String)>) {
        for (name, value) in variables {
            let origin = self.name(&name);
            if origin.is_some_and(|origin| believes(origin, value.trim())) {
                let lines = value.lines().map(str::trim);
                let rare = lines.filter(|line| line.chars().count() >= RARE);
                self.values.extend(rare.map(str::to_owned));
            }
        }
    }

    /// Values to take out wherever they stand.
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// Whether this text ends with a name for secrets, and who says so.
    fn name(&self, before: &str) -> Option<Origin> {
        // `DOOR_CODE_2` is one more of them.
        let digits = before
            .bytes()
            .next_back()
            .is_some_and(|byte| byte.is_ascii_digit());
        let plain = if digits {
            let plain = before.trim_end_matches(|c: char| c.is_ascii_digit());
            plain.trim_end_matches(['_', '-'])
        } else {
            before
        };
        let last = |text: &str| {
            text.chars()
                .next_back()
                .map_or(0, |letter| bit(small(letter)))
        };
        let (whole, less) = (last(before), if digits { last(plain) } else { 0 });
        if self.last & (whole | less) == 0 {
            return None;
        }
        let ends = |name: &&Name| {
            let end = name.last();
            end & whole != 0 && ends_with(before, name) || end & less != 0 && ends_with(plain, name)
        };
        self.names.iter().find(ends).map(|name| name.origin)
    }

    /// The last line of a text, if it says what the next one is about: `name: DOOR_CODE`.
    pub fn announced(&self, text: &str) -> Option<String> {
        let line = text.trim_end().rsplit('\n').next()?;
        let name = line.trim_end_matches(['"', '\'', ',', ' ']);
        self.name(name).map(|_| format!("{line}\n"))
    }

    /// Everything in a text that is on the list or has the comment. `escaped` is for JSON.
    pub fn find(&self, text: &str, escaped: bool, care: Care) -> Vec<Range<usize>> {
        let comments = text.contains(COMMENT);
        let mut found = Vec::new();
        if comments || !self.names.is_empty() {
            let places = places(text, escaped);
            if comments {
                for line in lines(text, escaped) {
                    found.extend(commented(text, line, &places, escaped));
                }
            }
            let mut done = 0;
            for place in &places {
                let before = &text[..place.name];
                if place.from >= done
                    && let Some(origin) = (self.name(before))
                        .or_else(|| owner(before).and_then(|owner| self.name(owner)))
                    && let Some(value) = place.value(text, origin.care(care))
                    && believes(origin, &text[value.clone()])
                {
                    done = value.end;
                    found.push(value);
                }
            }
        }
        if !self.beginnings.is_empty() {
            found.extend(words(text, escaped).filter(|word| self.begins(&text[word.clone()])));
        }
        found
    }

    fn begins(&self, word: &str) -> bool {
        let rest = |beginning: &String| Some(word.strip_prefix(beginning.as_str())?.len());
        (self.beginnings.iter()).any(|beginning| rest(beginning) >= Some(SHORTEST))
    }
}

/// `DOOR_CODE`, `door-code`, `doorCode` and `door code` are the same.
fn folded(name: &str) -> Vec<char> {
    let letters = name.chars().filter(|c| c.is_alphanumeric());
    letters.map(small).collect()
}

fn bit(letter: char) -> u128 {
    1 << u32::from(letter).min(127)
}

fn small(letter: char) -> char {
    letter.to_lowercase().next().unwrap_or(letter)
}

/// Whether a value can be a secret, if the name in front of it comes from there.
fn believes(origin: Origin, value: &str) -> bool {
    !is_filled_in(value) && (origin == Origin::List || !is_harmless(value, origin == Origin::Keys))
}

/// The same for a value that stands behind an option such as `-p`. With `random`, it also has to look like a key.
pub fn is_value(value: &str, random: bool) -> bool {
    let origin = if random {
        Origin::Keys
    } else {
        Origin::Passwords
    };
    believes(origin, value) && fits(value, "", Care::Scan)
}

/// Whether `before` ends with a name, and the name starts where a word starts.
fn ends_with(before: &str, name: &Name) -> bool {
    let mut letters = before.char_indices().rev();
    let (mut start, mut first) = (before.len(), ' ');
    for wanted in name.letters.iter().rev() {
        loop {
            match letters.next() {
                Some((at, letter)) if letter.is_alphanumeric() => {
                    if small(letter) != *wanted {
                        return false;
                    }
                    (start, first) = (at, letter);
                    break;
                }
                Some((_, '_' | '-' | ' ' | '.')) if start < before.len() => {}
                _ => return false,
            }
        }
    }
    let Some(last) = before[..start].chars().next_back() else {
        return true;
    };
    // `prodDoorCode`, or the letter of an escape such as `\n`.
    name.anywhere
        || !last.is_alphanumeric()
        || first.is_uppercase() && !last.is_uppercase()
        || "nrt".contains(last) && is_escaped(before, start - 1)
}

/// Whether an odd number of backslashes stands in front.
pub fn is_escaped(text: &str, at: usize) -> bool {
    let before = text.as_bytes()[..at].iter().rev();
    before.take_while(|byte| **byte == b'\\').count() % 2 == 1
}

/// In Kubernetes, the name of a variable stands above its `value`. This is that name for a value that begins
/// at the end of a text.
pub fn name_above(before: &str) -> Option<String> {
    let before = before.trim_end_matches([' ', '"', '\'', ':', '=']);
    name_before(owner(before)?, false)
}

/// For `name: DOOR_CODE` with `value: …` behind it, as in Kubernetes: what stands in front of `value`.
fn owner(before: &str) -> Option<&str> {
    let at = before.len().checked_sub("value".len())?;
    let word = before.get(at..)?;
    let mut rest = &before[..at];
    if !word.eq_ignore_ascii_case("value") || rest.ends_with(char::is_alphanumeric) {
        return None;
    }
    loop {
        let less = rest.trim_end_matches([' ', '\t', '\r', '\n', '"', '\'', ',', '-', ';']);
        let less = less.strip_suffix("\\n").unwrap_or(less);
        let less = less.trim_end_matches('\\');
        if less.len() == rest.len() {
            return Some(rest);
        }
        rest = less;
    }
}

/// A sign with a name in front and a value behind it.
#[derive(Debug)]
struct Place {
    /// Where the name ends.
    name: usize,
    /// Where something other than the sign begins.
    from: usize,
    sign: u8,
    /// The text is JSON.
    escaped: bool,
    /// In a string of JSON, not between two of them.
    inside: bool,
}

impl Place {
    /// Where the line ends, or the string of JSON that it's in, but not much more than `most` bytes away.
    fn end(&self, text: &str, most: usize) -> usize {
        end(text, self.from, self.escaped, self.inside, most)
    }

    /// The value behind the name.
    fn value(&self, text: &str, care: Care) -> Option<Range<usize>> {
        let end = self.end(text, LONG);
        let found = value(text, self, end, care)?;
        if end - self.from < LONG || found.end + 2 < end {
            return Some(found);
        }
        value(text, self, self.end(text, usize::MAX), care)
    }
}

/// Text in JSON is either all of it, or something from inside of a string.
pub fn starts_inside(text: &str, escaped: bool) -> bool {
    escaped && !text.trim_start().starts_with(['"', '{', '['])
}

/// Signs that say more than a bracket or a space: `=`, `:`, `>` of a tag, and `-` for `--name value`.
const STRONG: &[u8] = b"=:>-";

/// All `=`, `:`, `<name>` and `--name` in a text, and brackets and spaces with a quote behind them.
fn places(text: &str, escaped: bool) -> Vec<Place> {
    let bytes = text.as_bytes();
    let mut places: Vec<Place> = Vec::new();
    let mut inside = starts_inside(text, escaped);
    let mut at = 0;
    while at < bytes.len() {
        let mut sign = bytes[at];
        let last = at.checked_sub(1).map_or(b'\n', |at| bytes[at]);
        let next = bytes.get(at + 1).copied().unwrap_or(b'\n');
        let mut name = None;
        match sign {
            b'\\' if escaped => {
                at += 2;
                continue;
            }
            b'"' if escaped => inside = !inside,
            b':' if last != b':' && next != b':' && !bytes[at + 1..].starts_with(b"//") => {
                name = Some(at);
            }
            b'=' if !b"=<>:".contains(&last) => name = Some(at),
            // `<name>`, but not `</name>`.
            b'>' => {
                let tag = text[..at].rfind(|c: char| !c.is_alphanumeric() && !"_-.".contains(c));
                name = tag.filter(|tag| bytes[*tag] == b'<').map(|_| at);
            }
            // `setPassword("…")`, `PASSWORD '…'`
            b'(' if last.is_ascii_alphanumeric() && is_quote(&bytes[at + 1..]) => name = Some(at),
            b' ' if last.is_ascii_alphanumeric() && !b" -=:".contains(&next) => {
                let is_part = |c: char| !c.is_whitespace() && !"\"'`".contains(c);
                let word = text[..at].trim_end_matches(is_part).len();
                if text[word..at].starts_with("--") {
                    sign = b'-';
                    name = Some(at);
                } else if is_quote(&bytes[at + 1..]) {
                    name = Some(at);
                }
            }
            _ => {}
        }
        at += 1;
        if let Some(name) = name {
            let around = [' ', '\t', '"', '\'', '`', '\\', ']', '?', '!'];
            let from = at + bytes[at..].iter().take_while(|b| b"=>".contains(b)).count();
            places.push(Place {
                name: text[..name].trim_end_matches(around).len(),
                from,
                sign,
                escaped,
                inside,
            });
        }
    }
    places
}

fn is_quote(bytes: &[u8]) -> bool {
    matches!(bytes, [b'"' | b'\'' | b'`', ..] | [b'\\', b'"', ..])
}

/// Where the line ends, or the string of JSON that it's in. Stops earlier after `most` bytes, but never in an
/// escape.
fn end(text: &str, from: usize, escaped: bool, inside: bool, most: usize) -> usize {
    let bytes = text.as_bytes();
    let mut at = from;
    while at < bytes.len() && (at - from < most || !text.is_char_boundary(at)) {
        match bytes[at] {
            b'\n' => break,
            b'"' if inside => break,
            b'\\' if escaped => {
                if inside && matches!(bytes.get(at + 1), Some(b'n' | b'r')) {
                    break;
                }
                at += 1;
            }
            _ => {}
        }
        at += 1;
    }
    at.min(bytes.len())
}

/// The lines of a text. In JSON, those of each string.
fn lines(text: &str, escaped: bool) -> Vec<Range<usize>> {
    let (mut lines, mut at) = (Vec::new(), 0);
    let inside = starts_inside(text, escaped);
    while at < text.len() {
        let end = end(text, at, escaped, inside || escaped, usize::MAX);
        lines.push(at..end);
        let escape = escaped && text.as_bytes().get(end) == Some(&b'\\');
        at = end + if escape { 2 } else { 1 };
    }
    lines
}

/// Everything between two signs that can't be a part of a key.
fn words(text: &str, escaped: bool) -> impl Iterator<Item = Range<usize>> {
    let bytes = text.as_bytes();
    let mut at = 0;
    std::iter::from_fn(move || {
        while at < bytes.len() && !is_part(bytes[at]) {
            at += if escaped && bytes[at] == b'\\' { 2 } else { 1 };
        }
        let start = at.min(bytes.len());
        while at < bytes.len() && is_part(bytes[at]) {
            at += 1;
        }
        let word = text[start..at.min(bytes.len())].trim_end_matches('.');
        (!word.is_empty()).then(|| start..start + word.len())
    })
}

fn is_part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.')
}

/// The value behind a name, if there is one and not only a hint where it comes from.
fn value(text: &str, place: &Place, end: usize, care: Care) -> Option<Range<usize>> {
    let from = after_space(text, place.from, end);
    let name = last_word(&text[..place.name]);
    let checked = |value: Range<usize>| fits(&text[value.clone()], name, care).then_some(value);
    let strong = STRONG.contains(&place.sign);
    // "Pass `x2` in the second argument" is no password, and `pass("it starts")` is a test.
    if b" (".contains(&place.sign) && name.eq_ignore_ascii_case("pass") {
        return None;
    }
    if place.sign == b'>' {
        let length = text[from..end].find('<')?;
        let closed = text[from + length..].starts_with("</");
        return checked(from..from + length).filter(|_| closed);
    }
    if let Some(quoted) = quoted(text, from, end) {
        // `get_cookie("user")` asks for something, but `PASSWORD 'fish'` is SQL.
        let sql = place.sign == b' ' && name.chars().all(|c| c.is_ascii_uppercase());
        let sure = strong || sql || care != Care::Scan || has_digit(&text[quoted.clone()]);
        return checked(quoted).filter(|_| sure);
    }
    if !strong {
        return None;
    }
    if let Some(bare) = bare(text, place, from..end, care) {
        return Some(bare);
    }
    // `DOOR_CODE: &str = "…"`
    let rest = &text[from..end];
    let kind = rest.find('=').filter(|_| place.sign == b':')?;
    let is_kind = |c: char| c.is_alphanumeric() || " _&<>[].,|?'".contains(c);
    let quoted = quoted(text, after_space(text, from + kind + 1, end), end)?;
    checked(quoted).filter(|_| rest[..kind].chars().all(is_kind))
}

/// Whether a value is one that somebody could use.
fn fits(value: &str, name: &str, care: Care) -> bool {
    let long = value.chars().count() >= SHORTEST || care == Care::Told && !value.is_empty();
    // `"password": "Enter your password"` is what a program says to people.
    let talks = || {
        value.contains(char::is_whitespace) && !has_digit(value)
            || value.to_ascii_lowercase().contains("password")
            || value.ends_with(':')
            || is_kind(value)
    };
    long && !is_filled_in(value)
        && (value.len() > 100 || folded(value) != folded(name))
        && (care != Care::Scan || !talks())
}

fn has_digit(text: &str) -> bool {
    text.bytes().any(|byte| byte.is_ascii_digit())
}

fn after_space(text: &str, from: usize, end: usize) -> usize {
    let rest = &text[from..end];
    end - rest.trim_start_matches([' ', '\t']).len()
}

/// What stands in quotes, also in quotes with backslashes in front as in JSON. If the second quote is
/// missing, it goes to the end of the line.
fn quoted(text: &str, from: usize, end: usize) -> Option<Range<usize>> {
    let rest = &text[from..end];
    // Python, Rust and C have letters in front of some quotes.
    let letters = rest
        .bytes()
        .take_while(|b| b"bBfFrRuUL".contains(b))
        .count();
    let letters = if letters <= 2 { letters } else { 0 };
    let slashes = rest[letters..].bytes().take_while(|b| *b == b'\\').count();
    let open = letters + slashes;
    let quote = rest[open..]
        .chars()
        .next()
        .filter(|c| "\"'`".contains(*c))?;
    let start = from + open + 1;
    let quote = "\\".repeat(slashes) + &quote.to_string();
    let content = &text[start..end];
    let mut ends = content.match_indices(&quote).map(|(at, _)| at);
    let close = ends.find(|at| match slashes {
        0 => !is_escaped(content, *at),
        _ => !content[..*at].ends_with('\\'),
    });
    Some(start..start + close.unwrap_or(content.len()))
}

/// What stands there without quotes. In code, that's often the name of something else.
fn bare(text: &str, place: &Place, part: Range<usize>, care: Care) -> Option<Range<usize>> {
    let Range { start: from, end } = part;
    let name = &text[..place.name];
    // Some files have only one line, with a million characters.
    let near = text.ceil_char_boundary(place.name.saturating_sub(200));
    let line = if place.escaped {
        name[near..]
            .rfind("\\n")
            .map(|at| at + 2)
            .max(name[near..].rfind('"').map(|at| at + 1))
    } else {
        name[near..].rfind('\n').map(|at| at + 1)
    };
    let before = name[near + line.unwrap_or(0)..].trim_start();
    let tight = place.sign == b'=' && from == place.from && !text[place.name..from].contains(' ');
    // A line of a file such as `.env` has nothing but a name and the value, whatever signs are in it.
    let word = before.strip_prefix("- ").unwrap_or(before);
    let word = word.strip_prefix("export ").unwrap_or(word);
    let is_part = |c: char| c.is_alphanumeric() || "_-.".contains(c);
    let simple = tight && (line.is_some() || near == 0) && word.chars().all(is_part);
    let between = place.escaped && !place.inside;

    let rest = &text[from..end];
    let ends = |c: char| {
        c.is_whitespace()
            || (place.escaped || !simple) && "\\\"".contains(c)
            || !simple && "'`<".contains(c)
            || tight && before.contains('?') && c == '&'
            || between && ",}]".contains(c)
    };
    let length = rest.find(ends).unwrap_or(rest.len());
    let value = rest[..length].trim_end_matches(|c| !simple && ",;)]}.:>".contains(c));
    // `WRONG_PASSWORD: WIN32_ERROR = 86`
    let behind = rest[length..].trim_start();
    let typed = place.sign == b':' && behind.starts_with('=') && !behind.starts_with("==");
    let code = is_code(value) || rest[length..].starts_with('<') || typed;
    if !fits(value, last_word(name), care) || is_kind(value) || code && !simple {
        return None;
    }
    let whole = value.len() == length;
    // Nothing else in the line, as in YAML. In code there would be a comma or a semicolon.
    let item = word.trim_start_matches(['-', ' ', '"', '\'', '#']);
    let alone = place.sign == b':'
        && whole
        && rest[length..].trim().is_empty()
        && item.chars().all(is_part);
    let literal = match care {
        Care::Told => true,
        Care::Mask => has_digit(value) || !value.contains('.'),
        Care::Scan => has_digit(value) && !is_path(value),
    };
    (literal || simple || alone || tight && whole).then(|| from..from + value.len())
}

/// `${DOOR_CODE}`, `<your code>`, `***`: somebody took care of it, or has yet to fill it in.
fn is_filled_in(value: &str) -> bool {
    let nothing = |c: char| "*xX.#-_•…? ".contains(c);
    // In a script that writes a script, it's `\$DOOR_CODE`.
    value
        .trim_start_matches('\\')
        .starts_with(['$', '<', '%', '{'])
        || ["${", "{{", "$(", "#{", "[secret", "%("]
            .iter()
            .any(|sign| value.contains(sign))
        || value.chars().all(nothing)
        || ["null", "none", "nil", "undefined", "true", "false"]
            .iter()
            .any(|word| value.eq_ignore_ascii_case(word))
}

/// `str`, `Option`, `i32`: what kind of value it is, and not the value.
fn is_kind(value: &str) -> bool {
    const KINDS: &str = "any async auto await bool boolean byte bytes char chars default double float \
                         function int integer lambda new not number object optional option password \
                         required return secret secretstr self str string text this typeof value values varchar";
    // C has `__u32`.
    let value = value.trim_matches(['?', '!']).trim_start_matches('_');
    let number = value.trim_end_matches(|c: char| c.is_ascii_digit());
    let sized = ["i", "u", "f", "int", "uint", "float"];
    KINDS
        .split(' ')
        .any(|kind| value.eq_ignore_ascii_case(kind))
        || number.len() < value.len() && sized.iter().any(|kind| number.eq_ignore_ascii_case(kind))
}

/// `read(…)`, `codes[0]`, `vec![…]`, `&code`, `Code::new`, `config.code`
fn is_code(value: &str) -> bool {
    let rest = value.trim_start_matches(|c: char| c.is_alphanumeric() || "_.:".contains(c));
    let named = value.starts_with(|c: char| c.is_alphabetic() || c == '_');
    named
        && (rest.starts_with(['(', '[', '{', '<'])
            || rest.starts_with("![")
            || rest.starts_with("->")
            || value.contains("::"))
        || value.starts_with(['&', '*', '(', '[', '|', '!'])
}

/// `config.server2.code`
fn is_path(value: &str) -> bool {
    let is_name = |part: &str| {
        part.starts_with(|c: char| c.is_alphabetic() || c == '_')
            && part.chars().all(|c| c.is_alphanumeric() || c == '_')
    };
    value.contains('.') && value.split('.').all(is_name)
}

/// The word that a text ends with.
fn last_word(text: &str) -> &str {
    let is_part = |c: char| c.is_alphanumeric() || "_-".contains(c);
    &text[text.trim_end_matches(is_part).len()..]
}

/// What a comment in a line is about: the value behind the name, or all of it if there's no name.
fn commented(text: &str, line: Range<usize>, places: &[Place], escaped: bool) -> Vec<Range<usize>> {
    let Some(length) = before_comment(&text[line.clone()]) else {
        return Vec::new();
    };
    let content = line.start..line.start + length;
    let first = places.partition_point(|place| place.from < content.start);
    let last = places.partition_point(|place| place.from <= content.end);
    let places = &places[first..last];
    let mut values = values(text, &content, places);
    if let [(_, value, false)] = &mut values[..] {
        // A comment makes clear where it ends, so there may be spaces in it.
        let rest = text[value.start..content.end].trim_end_matches([' ', '\t', ';', ',']);
        value.end = value.start + rest.len();
    }
    let named = |place: &Place| {
        content.contains(&place.name)
            && name_before(&text[content.start..place.name], false).is_some()
    };
    if values.is_empty() && !places.iter().any(named) {
        let around = trimmed(text, content, escaped);
        return (!around.is_empty()).then_some(around).into_iter().collect();
    }
    values.into_iter().map(|(_, value, _)| value).collect()
}

/// Leaves out spaces, quotes and the like at both ends.
fn trimmed(text: &str, part: Range<usize>, escaped: bool) -> Range<usize> {
    let Range { mut start, mut end } = part;
    let signs = ["\\\"", "\\t", " ", "\t", "\"", "'", "`", ",", ";"];
    let signs = &signs[if escaped { 0 } else { 2 }..];
    while let Some(sign) = signs
        .iter()
        .find(|sign| text[start..end].starts_with(**sign))
    {
        start += sign.len();
    }
    while let Some(sign) = signs.iter().find(|sign| text[start..end].ends_with(**sign)) {
        end -= sign.len();
    }
    start..end
}

/// How much of a line stands in front of the comment `sito:secret`, if it has one.
pub fn before_comment(line: &str) -> Option<usize> {
    // In quotes, or between the tags of a page, somebody only writes about it.
    let quotes = ['"', '\'', '`'];
    let about = |at: usize| {
        let after = line[at + COMMENT.len()..].trim_start_matches('\\');
        let before = &line[..at];
        before.ends_with(quotes)
            || after.starts_with(quotes)
            || before.ends_with('>') && after.starts_with('<')
    };
    let at = line
        .match_indices(COMMENT)
        .map(|(at, _)| at)
        .find(|at| !about(*at))?;
    let before = &line[..at];
    let signs = ["#", "//", "--", "/*", "<!--", ";", "%"];
    let starts = signs.iter().filter_map(|sign| {
        let mut places = before.rmatch_indices(sign).map(|(at, _)| at);
        places.find(|at| {
            before[..*at]
                .chars()
                .next_back()
                .is_none_or(char::is_whitespace)
        })
    });
    Some(starts.max().unwrap_or(at))
}

/// A name, the place of its value, and whether that has quotes.
type Named = (String, Range<usize>, bool);

/// Names with their values in a part of a text. If it's clear which of them are secret, only those.
fn values(text: &str, part: &Range<usize>, places: &[Place]) -> Vec<Named> {
    let within = |place: &&Place| part.start <= place.name && place.from <= part.end;
    let (strong, weak): (Vec<_>, Vec<_>) =
        (places.iter().filter(within)).partition(|place| STRONG.contains(&place.sign));
    let is_named = |place: &&Place| name_before(&text[part.start..place.name], false).is_some();
    let mut found = named(text, part, &strong);
    // In `pin = read("…")`, it's not `read` that has a value.
    if !strong.iter().any(is_named) {
        found = named(text, part, &weak);
    }
    let clear = |(_, value, quoted): &Named| *quoted || has_digit(&text[value.clone()]);
    if found.iter().any(|(name, ..)| says_secret(name)) {
        found.retain(|(name, ..)| says_secret(name));
    } else if found.iter().any(clear) {
        found.retain(clear);
    }
    found
}

fn named(text: &str, part: &Range<usize>, places: &[&Place]) -> Vec<Named> {
    let mut found: Vec<Named> = Vec::new();
    let mut done = 0;
    for place in places {
        // What stands in a value is no name, but maybe a part of the secret: `password: c2l0bw==`.
        // And `a: b = "c"` is one value with two signs in front. But there's `"…&password=…"`, too.
        if place.name <= done && !says_secret(last_word(&text[..place.name])) {
            continue;
        }
        let end = place.end(text, usize::MAX).min(part.end);
        let Some(value) = value(text, place, end, Care::Told) else {
            continue;
        };
        done = done.max(value.end);
        let quoted = text[..value.start].ends_with(['"', '\'', '`']);
        let clear = quoted || has_digit(&text[value.clone()]);
        if let Some(name) = name_before(&text[part.start..place.name], clear) {
            found.push((name, value, quoted));
        }
    }
    found
}

/// `DB_PASSWORD` does, `auth_user` and `token_id` don't.
fn says_secret(name: &str) -> bool {
    let name: String = folded(name).into_iter().collect();
    let harmless = ["user", "name", "id", "type", "url", "email", "host"];
    SECRET_WORDS.iter().any(|word| name.contains(word))
        && !harmless.iter().any(|word| name.ends_with(word))
}

/// The name at the end of a text, as people write it. It ends up in a file for everybody, so it must not
/// be a secret itself. `clear` says that the value behind it surely is the secret.
fn name_before(before: &str, clear: bool) -> Option<String> {
    const OTHERS: &str = "a and as assert auto by case char const declare def elif env export final for \
                         if in is let local mut my not of or our private public readonly return set \
                         static str string the to val var when where while with your";
    // `DOOR_CODE: &str`
    let kind = before
        .split_once(": ")
        .filter(|(_, kind)| is_kind(kind) || is_code(kind));
    let before = kind.map_or(before, |(name, _)| name);
    let word = last_word(before).trim_matches(['-', '_']);
    if !is_written(word) {
        return None;
    }
    // Alone, the second word of `door code` would say too little.
    let joined = word.contains(['_', '-']) || word.chars().skip(1).any(char::is_uppercase);
    let rest = before[..before.rfind(word)?].strip_suffix(' ');
    let front = rest.map(last_word).filter(|front| {
        // In `user=bob pin=4711`, it's the value of something else.
        let assigned =
            rest.is_some_and(|rest| rest[..rest.len() - front.len()].ends_with(['=', ':']));
        clear
            && !joined
            && !assigned
            && front.chars().count() >= 2
            && front.chars().all(char::is_alphabetic)
            && !OTHERS
                .split(' ')
                .any(|other| front.eq_ignore_ascii_case(other))
    });
    Some(front.map_or_else(|| word.to_owned(), |front| format!("{front} {word}")))
}

/// Names that stand in front of anything. On the list, they would find half of a project.
pub fn says_nothing(name: &str) -> bool {
    const NOTHING: &str = "arg args body content data default example field href id input item key link name \
                           object output param path result src string text type uri url val value values";
    let name: String = folded(name).into_iter().collect();
    NOTHING.split(' ').any(|word| word == name)
}

/// Whether people would write a name like this. A random string looks different.
fn is_written(word: &str) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum Kind {
        Between,
        Digit,
        Capital,
        Small,
    }
    let (mut parts, mut numbers, mut length, mut last) = (0, 0, 0, Kind::Between);
    for letter in word.chars() {
        let kind = match letter {
            _ if letter.is_ascii_digit() => Kind::Digit,
            _ if letter.is_uppercase() => Kind::Capital,
            _ if letter.is_alphabetic() => Kind::Small,
            _ => Kind::Between,
        };
        // One capital letter can begin a word.
        let goes_on = kind == last || length == 1 && (last, kind) == (Kind::Capital, Kind::Small);
        if !goes_on {
            length = 0;
            match kind {
                Kind::Between => {}
                Kind::Digit => numbers += 1,
                _ => parts += 1,
            }
        }
        length += 1;
        last = kind;
    }
    let count = |is: fn(&char) -> bool| word.chars().filter(is).count();
    let letters = count(|c| c.is_alphabetic());
    if !(2..=60).contains(&letters) {
        return false;
    }
    let digits = count(char::is_ascii_digit);
    let mixed = digits > 0 || count(|c| c.is_uppercase()).min(count(|c| c.is_lowercase())) > 0;
    let wordy = Look::at(word, &(0..word.len())).wordy;
    let common = match (mixed, letters >= 8 * parts) {
        (true, _) => wordy >= 0.4,
        (false, long) => !long || wordy >= 0.25,
    };
    letters >= 2 * parts && letters >= 2 * digits && numbers <= 2 && (common || says_secret(word))
}

/// The secrets of a line that somebody pointed out, and the names in front of them.
#[derive(Clone, Debug, PartialEq)]
pub enum Pointed {
    /// Names and where their values are. More than one if all of them say that they are secret.
    Named(Vec<(String, Range<usize>)>),
    /// Several names with values, so it isn't clear which one is meant.
    Unclear(Vec<String>),
    /// A name without a value, such as `DOOR_CODE=` in an example.
    Empty(String),
    /// Nothing that could be called a name.
    Nameless,
}

impl Pointed {
    /// Looks at a line without its comment.
    pub fn at(line: &str) -> Self {
        let values = values(line, &(0..line.len()), &places(line, false));
        let Some((first, ..)) = values.first() else {
            return Self::empty(line).map_or(Self::Nameless, Self::Empty);
        };
        let same = |(name, ..): &Named| says_secret(name) || folded(name) == folded(first);
        if values.iter().all(same) {
            let all = values.into_iter().map(|(name, value, _)| (name, value));
            Self::Named(all.collect())
        } else {
            Self::Unclear(values.into_iter().map(|(name, ..)| name).collect())
        }
    }

    fn empty(line: &str) -> Option<String> {
        let line = line.trim().trim_end_matches(['"', '\'', ',', ';', ' ']);
        let name = line.strip_suffix(['=', ':'])?;
        let name = name_before(name.trim_end_matches([' ', '"', '\'']), false)?;
        // Base64 can end with `=`, too.
        let mixed = name.chars().any(char::is_lowercase)
            && name.chars().any(|c| c.is_uppercase() || c.is_ascii_digit());
        let encoded = line.ends_with('=')
            && mixed
            && line.len().is_multiple_of(4)
            && !name.contains(['_', '-']);
        (!encoded).then_some(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn always(list: &str) -> Always {
        let (always, wrong) = Always::parse(list);
        assert!(wrong.is_empty(), "{wrong:?}");
        always
    }

    fn found<'a>(always: &Always, text: &'a str, escaped: bool, careful: bool) -> Vec<&'a str> {
        let care = if careful { Care::Mask } else { Care::Scan };
        let found = always.find(text, escaped, care);
        found.into_iter().map(|place| &text[place]).collect()
    }

    #[test]
    fn a_name_counts_however_it_is_written() {
        let always = always("door code =");
        for text in [
            "DOOR_CODE=4711",
            "door-code: 4711",
            "the door code: 4711, thanks",
            "export PROD_DOOR_CODE=4711",
            "DOOR_CODE_2=4711",
            "let doorCode = \"4711\";",
            "const DOOR_CODE: &str = \"4711\";",
            "door_code: Optional[str] = '4711'",
            "config[\"door_code\"] = b'4711'",
            "{\"prodDoorCode\": \"4711\", \"open\": true}",
            "{\"door_code\":4711,\"open\":true}",
            "if door_code != \"4711\" {",
            "open --door-code 4711 --now",
            "open --door-code=4711",
            "https://example.com/open?door_code=4711&now=1",
            "<doorCode>4711</doorCode>",
            "door.code=4711",
            "setDoorCode(\"4711\")",
            "wrong door code '4711'",
            "  - name: DOOR_CODE\n    value: \"4711\"",
            "{\"name\": \"DOOR_CODE\", \"value\": \"4711\"}",
        ] {
            assert_eq!(found(&always, text, false, false), ["4711"], "{text}");
        }
    }

    #[test]
    fn what_only_says_where_the_value_comes_from_stays() {
        let always = always("door code =");
        for text in [
            "DOOR_CODE=",
            "DOOR_CODE=${DOOR_CODE}",
            "DOOR_CODE=$(cat code)",
            "door_code: {{ .Values.doorCode }}",
            "door_code: \"<your code>\"",
            "door_code=\"****\"",
            "door_code: str",
            "door_code: String,",
            "door_code: u32,",
            "door_code: Option<String>,",
            "door_code = os.environ[\"DOOR_CODE\"]",
            "door_code = read_code(3)",
            "door_code = codes[0]",
            "door_code = Code::new(12)",
            "door_code = None",
            "door_code = &other",
            "\"door_code\": \"DOOR_CODE\"",
            "open(door_code=door_code)",
            "outdoor_code=4711",
            "door_codes=4711",
            "DOOR_CODE=[secret]",
            "door::code::X",
            "door_code = new Code(12)",
            "List<DoorCode> other = 4711",
            "door_code = open->codes[0]",
            "a list of door_code=value pairs",
        ] {
            for careful in [false, true] {
                assert!(found(&always, text, false, careful).is_empty(), "{text}");
            }
        }
    }

    #[test]
    fn what_passwords_and_keys_are_called_is_known() {
        let always = Always::default();
        for text in [
            "db_password = \"kitten-7\"",
            "PGPASSWORD=kitten-7 psql shop",
            "smtp-passwd: kitten-7",
            "{\"rootPass\": \"kitten-7\"}",
            "CREATE USER shop PASSWORD 'kitten-7'",
            "hasło: kitten-7",
            "パスワード=kitten-7",
        ] {
            for careful in [false, true] {
                assert_eq!(found(&always, text, false, careful), ["kitten-7"], "{text}");
            }
        }
        for text in [
            "api_key: 6f9619ff-8b86-d011-b42d-00c04fc964ff",
            "SECRET_KEY = 'x7kq9mpz2wv4'",
        ] {
            assert_eq!(found(&always, text, false, false).len(), 1, "{text}");
        }
        for text in [
            "PWD=/home/me/shop",
            "password: changeme",
            "password = input(\"Password: \")",
            "\"password\": \"Enter your password\"",
            "\"password\": \"Hasło\"",
            "secret: my-secret",
            "secret: SecP256r1MLKEM768Secret",
            "    pub log_passwd: __u32,",
            "pub const ERROR_WRONG_PASSWORD: WIN32_ERROR = 1323u32;",
            "let secret = vec![42u8; $length];",
            "// Pass `val2` in the last argument.",
            "the secret key `sk=(rho, K, s1, s2)`",
            "compass=north7",
            "token=kitten-7",
        ] {
            for careful in [false, true] {
                assert!(found(&always, text, false, careful).is_empty(), "{text}");
            }
        }
    }

    #[test]
    fn a_star_in_front_stands_for_anything() {
        let text = "outdoor_code=4711";
        assert!(found(&always("door_code ="), text, false, false).is_empty());
        assert_eq!(found(&always("*door_code ="), text, false, false), ["4711"]);
    }

    #[test]
    fn a_word_could_be_code_so_it_takes_more_care() {
        let always = always("door code =");
        for (text, value) in [
            ("{ door_code: swordfish }", "swordfish"),
            ("door_code = swordfish", "swordfish"),
            ("door_code = config.door2.code", "config.door2.code"),
            ("\"door_code\": \"Open the door\"", "Open the door"),
            ("\"door_code\": \"some-password\"", "some-password"),
            ("get_door_code(\"front\")", "front"),
        ] {
            assert!(found(&always, text, false, false).is_empty(), "{text}");
            assert_eq!(found(&always, text, false, true), [value], "{text}");
        }
        for (text, value) in [
            ("  - door_code: swordfish", "swordfish"),
            ("  - DOOR_CODE=!fish!", "!fish!"),
        ] {
            assert_eq!(found(&always, text, false, false), [value], "{text}");
        }
        assert_eq!(
            found(&always, "DOOR_CODE=swordfish", false, false),
            ["swordfish"]
        );
        assert_eq!(
            found(&always, "DOOR_CODE=a'b)&\"c;", false, false),
            ["a'b)&\"c;"]
        );
        assert!(found(&always, "open(door_code=code)", false, false).is_empty());
    }

    #[test]
    fn a_beginning_counts_wherever_it_stands() {
        let always = always("acme_live_*\n");
        assert_eq!(
            found(&always, "got acme_live_x.7-b.", false, false),
            ["acme_live_x.7-b"]
        );
        assert_eq!(
            found(&always, r"a\nacme_live_x7b\n", true, false),
            ["acme_live_x7b"]
        );
        assert!(found(&always, "acme_live_* or my_acme_live_x7b", false, false).is_empty());
    }

    #[test]
    fn a_comment_marks_the_value_in_its_line() {
        for (text, secret) in [
            ("PIN=4711 # sito:secret", "4711"),
            ("let pin = \"4711\"; // the door, sito:secret", "4711"),
            (
                "pass: correct horse battery # sito:secret",
                "correct horse battery",
            ),
            ("  hunter2  # sito:secret", "hunter2"),
            ("url: https://a.b/c # sito:secret", "https://a.b/c"),
            (
                "{ user: \"bob\", pin: 4711 }, // sito:secret\nuser: \"bob\"",
                "bob",
            ),
        ] {
            assert_eq!(
                found(&Always::default(), text, false, false)[0],
                secret,
                "{text}"
            );
        }
        for text in [
            "Put `sito:secret` into the line.",
            "Put <code>sito:secret</code> into the line.",
            "pub const COMMENT: &str = \"sito:secret\";",
            "PIN= # sito:secret",
            "PIN=$PIN # sito:secret",
        ] {
            assert!(
                found(&Always::default(), text, false, true).is_empty(),
                "{text}"
            );
        }
    }

    #[test]
    fn in_json_no_value_goes_beyond_its_string() {
        let always = always("pin =");
        for (text, secret) in [
            (r#"{"out":"a\nPIN=4711\nb"}"#, "4711"),
            (r#"{"out":"\tPIN=\"47 11\"\n"}"#, "47 11"),
            (r#"{"out":"pin: '47","b":"'"}"#, ""),
            (r#"{"pin":4711}"#, "4711"),
            (r#"{"pin":"47\"11","b":1}"#, r#"47\"11"#),
            (r#"{"out":"{\"pin\": \"4711\"}"}"#, "4711"),
            (r#"{"out":"- name: PIN\n  value: 4711\n"}"#, "4711"),
            (r#"{"out":"PIN=","b":"c, d"}"#, ""),
            (r#"PIN=4711\nb"#, "4711"),
        ] {
            let found = found(&always, text, true, true);
            assert_eq!(found.first().copied().unwrap_or_default(), secret, "{text}");
        }
        let text = r#"{"out":"\thunter2 # sito:secret\nb"}"#;
        assert_eq!(found(&Always::default(), text, true, true), ["hunter2"]);
    }

    #[test]
    fn the_list_never_repeats_what_makes_no_sense() {
        let (always, wrong) = Always::parse("# x\n\nPIN =\nhunter2\nab*\n=\n12345 =\n");
        assert_eq!(always, self::always("PIN="));
        assert_eq!(wrong.len(), 4);
        assert!(wrong[0].starts_with("line 4 makes no sense"));
        assert!(wrong.iter().all(|line| !line.contains("hunter2")));
    }

    #[test]
    fn variables_with_such_a_name_have_secrets() {
        let mut always = always("DOOR_CODE=");
        let variables = [
            ("PROD_DOOR_CODE", "swordfish"),
            ("DOOR_CODE", "4711"),
            ("HOME", "/home/me"),
        ];
        always.look_up(
            variables
                .map(|(a, b)| (a.to_owned(), b.to_owned()))
                .into_iter(),
        );
        assert_eq!(always.values(), ["swordfish"]);
    }

    #[test]
    fn a_line_says_what_to_remember() {
        let name = |line: &str| match Pointed::at(line) {
            Pointed::Named(all) => {
                let all = all.into_iter();
                let all = all.map(|(name, value)| format!("{name}|{}", &line[value]));
                all.collect::<Vec<_>>().join(" ")
            }
            other => format!("{other:?}"),
        };
        for (line, expected) in [
            ("door code = 4711", "door code|4711"),
            ("export DOOR_CODE=4711", "DOOR_CODE|4711"),
            ("let pin = \"4711\";", "pin|4711"),
            ("const DOOR_CODE: &str = \"4711\";", "DOOR_CODE|4711"),
            (
                "2026-01-02T10:11:12 INFO door code: 4711 ok",
                "door code|4711",
            ),
            ("{\"hasło\": \"kot\"}", "hasło|kot"),
            (
                "{\"user\": \"bob\", \"pin\": \"4711\"}",
                "Unclear([\"user\", \"pin\"])",
            ),
            ("user=bob pin=4711", "pin|4711"),
            (r#"{"user": "bob", "password": "4711"}"#, "password|4711"),
            (
                "run -e DB_USER=bob -e DB_PASSWORD=x1 mysql:5.7",
                "DB_PASSWORD|x1",
            ),
            (
                r#"password: "a1", password_again: "b2""#,
                "password|a1 password_again|b2",
            ),
            (r#"if pin != "12" and pin != "34" {"#, "pin|12 pin|34"),
            (r#"db.setPassword("4711");"#, "setPassword|4711"),
            ("ALTER USER bob WITH PASSWORD 'fish'", "PASSWORD|fish"),
            (r#"let door = new Guid("4711")"#, "Nameless"),
            ("Map<String> pin", "Nameless"),
            ("pin = Some(\"fish\")", "Nameless"),
            ("= \"fish\"", "Nameless"),
            ("run A_FLAG=1 SECRET_KEY=fish", "SECRET_KEY|fish"),
            ("open('db://x?user=bob&password=fish')", "password|fish"),
            ("DOOR_CODE= ", r#"Empty("DOOR_CODE")"#),
            ("hasło:", r#"Empty("hasło")"#),
            ("nothing", "Nameless"),
            ("hunter2", "Nameless"),
        ] {
            assert_eq!(name(line), expected);
        }
    }

    #[test]
    fn a_secret_is_never_taken_for_a_name() {
        for line in [
            "zHPmb7dpjiC=",
            "c2l0byBrbm93cw==",
            "aGVsbG8gdGhlcmU=",
            "password: zHPmb7dpjiC=",
            "password: c2l0bw==",
            "'Authorization' => 'Basic Ic0rNcPlyy=='",
            "got 9fKq2LxT7vRb0WmZ3nYc: 4711",
            "swordfish pin: bob",
            "{\"N886HQU480=5y211e5c3iy78q37\"}",
            "kpvlwzudncwbwxi: 4711",
        ] {
            let names = match Pointed::at(line) {
                Pointed::Named(all) => all.into_iter().map(|(name, _)| name).collect(),
                Pointed::Unclear(names) => names,
                Pointed::Empty(name) => vec![name],
                Pointed::Nameless => Vec::new(),
            };
            let known = ["password", "Authorization", "pin"];
            let fine = names.iter().all(|name| known.contains(&name.as_str()));
            assert!(fine, "{line}: {names:?}");
        }
    }
}
