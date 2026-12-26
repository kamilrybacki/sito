//! Passwords on a command line, where no name stands in front of them: `curl -u app:…`, `sshpass -p …`, `mysql -p…`.
//!
//! What an option means depends on the program. `-p` is a port for `docker run` and a password for `docker login`. So there is
//! a list of programs, and it only has what their own documentation says.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::LazyLock;

use crate::always::{is_escaped, is_value};

/// Where a program expects its secret. Options are separated by spaces.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// The next argument behind one of these options.
    Next(&'static str),
    /// The same, or right behind the option without a space.
    Near(&'static str),
    /// Only right behind it. With a space, `mysql` asks for the password, and what follows is a database.
    Stuck(&'static str),
    /// The argument with this number that is no option.
    Number(usize),
    /// The last argument, if there is an option with this letter: `htpasswd -nb admin …`.
    Last(char),
    /// Behind the `=` of all arguments that have one, or only behind such an option.
    Pairs(&'static str),
    /// It goes to another program, which reads it from there: `echo … | sudo -S`.
    Piped,
    /// `net user backup … /add`
    Added,
}

/// Which part of the argument is secret.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    All,
    /// Only if it looks random. Otherwise it could be a word in a sentence about the program.
    Random,
    /// What stands behind a name of a user and this sign.
    Behind(char),
    /// What stands behind this word. Without it, the argument says where the password is.
    Told(&'static str),
}

use Part::{All, Behind, Random, Told};
use Place::{Added, Last, Near, Next, Number, Pairs, Piped, Stuck};

/// Programs, the words that have to follow (with `|` between them if there's a choice), where the secret is, and
/// which part of it.
const COMMANDS: &[(&str, &str, Place, Part)] = &[
    // The web
    ("curl", "", Near("-u -U --user --proxy-user"), Behind(':')),
    (
        "http https xh xhs miniserve",
        "",
        Near("-a --auth"),
        Behind(':'),
    ),
    ("ab", "", Near("-A -P"), Behind(':')),
    ("gotty", "", Near("-c --credential"), Behind(':')),
    ("chisel", "", Near("--auth"), Behind(':')),
    ("lftp", "", Near("-u --user"), Behind(',')),
    ("ncftp ncftpget ncftpput", "", Next("-p"), All),
    // Databases
    (
        "mysql mysqladmin mysqlbinlog mysqlcheck mysqldump mysqlimport mysqlpump mysqlsh mysqlshow mysqlslap mysql_upgrade \
         mariadb mariadb-admin mariadb-backup mariadb-binlog mariadb-check mariadb-dump mariadb-import mariadb-show \
         mariadb-slap mariadb-upgrade",
        "",
        Stuck("-p"),
        All,
    ),
    (
        "redis-cli redis-benchmark valkey-cli valkey-benchmark keydb-cli",
        "",
        Next("-a"),
        All,
    ),
    (
        "mongo mongosh mongodump mongorestore mongoexport mongoimport mongostat mongotop mongofiles",
        "",
        Near("-p"),
        All,
    ),
    ("mycli", "", Near("-p"), All),
    ("sqlcmd bcp osql tsql", "", Near("-P"), All),
    ("sqlplus sqlldr expdp impdp", "", Number(1), Behind('/')),
    ("cqlsh cypher-shell beeline", "", Next("-p"), All),
    ("nodetool", "", Next("-pw"), All),
    ("neo4j-admin", "set-initial-password", Number(1), All),
    // Accounts on servers
    ("sshpass", "", Near("-p"), All),
    ("ssh-keygen", "", Near("-N -P"), All),
    (
        "ldapsearch ldapadd ldapmodify ldapdelete ldapwhoami ldapcompare ldapmodrdn ldapexop ldappasswd",
        "",
        Near("-w"),
        All,
    ),
    ("ldappasswd", "", Near("-a -s"), All),
    ("htpasswd mosquitto_passwd", "", Last('b'), All),
    (
        "mosquitto_pub mosquitto_sub mosquitto_rr ipmitool",
        "",
        Near("-P"),
        All,
    ),
    (
        "rabbitmqctl",
        "add_user|change_password|authenticate_user",
        Number(2),
        All,
    ),
    (
        "grafana grafana-cli",
        "admin reset-admin-password",
        Number(1),
        All,
    ),
    (
        "snmpget snmpgetnext snmpwalk snmpbulkget snmpbulkwalk snmpset snmptable snmptrap snmpstatus",
        "",
        Near("-A -X -c"),
        All,
    ),
    (
        "smbclient smbget smbcacls rpcclient winexe",
        "",
        Near("-U --user"),
        Behind('%'),
    ),
    ("rdesktop", "", Next("-p"), All),
    ("xfreerdp xfreerdp3 wlfreerdp", "", Stuck("/p:"), All),
    ("psexec psexec64", "", Next("-p"), All),
    ("net", "user", Added, All),
    ("nmcli", "", Next("password"), All),
    ("wpa_passphrase", "", Number(2), All),
    // Files and keys
    ("zip unzip", "", Near("-P"), All),
    ("7z 7za 7zr 7zz", "", Stuck("-p"), All),
    ("rar unrar", "", Stuck("-hp -p"), All),
    ("openssl", "", Next("-pass -passin -passout"), Told("pass:")),
    ("openssl", "", Next("-k -hmac"), All),
    (
        "keytool jarsigner",
        "",
        Next("-storepass -keypass -srcstorepass -srckeypass -deststorepass -destkeypass"),
        All,
    ),
    (
        "security",
        "create-keychain|unlock-keychain|import",
        Near("-p -P"),
        All,
    ),
    ("security", "set-key-partition-list", Near("-k"), All),
    // Containers, clouds and packages
    (
        "docker podman nerdctl helm skopeo buildah crane gcrane oras regctl ko apptainer singularity az oc cf ibmcloud",
        "login",
        Near("-p"),
        All,
    ),
    (
        "kubectl oc k",
        "create secret",
        Pairs("--from-literal"),
        All,
    ),
    ("vault bao", "login", Number(1), Random),
    ("vault bao", "kv put|kv patch", Pairs(""), All),
    ("fly flyctl supabase", "secrets set", Pairs(""), All),
    ("gh", "secret set", Near("-b --body"), All),
    ("aws", "", Next("--secret-string"), All),
    ("az", "keyvault secret set", Next("--value"), All),
    ("mc mcli", "alias set|config host add", Number(4), All),
    ("twine poetry uv", "upload|publish", Near("-p"), All),
    // Everywhere
    ("echo printf yes", "", Piped, All),
];

/// Behind a `|`: who reads a password from there.
const READERS: [&str; 9] = [
    "sudo -S",
    "chpasswd",
    "--password-stdin",
    "passwd --stdin",
    "kinit",
    "cryptsetup",
    "--passphrase-fd 0",
    "secret create",
    "secret set",
];
/// Names in front of a `=` that say it's no secret.
const HARMLESS: [&str; 14] = [
    "user", "username", "name", "login", "email", "host", "hostname", "port", "url", "uri",
    "region", "database", "bucket", "id",
];
/// Options of curl that take nothing and are often written together with another one, as in `-sSu`.
const CURL: &str = "0123468BGIJLNOSZafgijklnpqRsv#";
/// Longer commands are data.
const LONG: usize = 2000;
/// The same for what has to be read again with each new line.
const LONG_ABOVE: usize = 1000;
/// More arguments of a program aren't looked at.
const MOST: usize = 100;
/// In a command, there can be another one: `sh -c "mysql …"`. More of them inside of one aren't looked at.
const NESTED: usize = 10;
/// Shorter names of users aren't keys, and neither is a word behind `vault login`.
const KEY: usize = 16;

type Entry = &'static (&'static str, &'static str, Place, Part);

/// The list, sorted by program.
struct Entries {
    programs: HashMap<&'static str, Vec<Entry>>,
    /// The first letters of all names with this length, one bit for each. Most words in a text begin differently.
    first: [u128; LONGEST + 1],
    /// The same for the last letters.
    last: [u128; LONGEST + 1],
}

/// No name of a program is longer.
const LONGEST: usize = 17;

/// The entries for a program.
fn entries(program: &str) -> &'static [Entry] {
    static ENTRIES: LazyLock<Entries> = LazyLock::new(|| {
        let mut entries = Entries {
            programs: HashMap::new(),
            first: [0; LONGEST + 1],
            last: [0; LONGEST + 1],
        };
        for entry in COMMANDS {
            for program in entry.0.split_whitespace() {
                let (first, last) = ends(program);
                entries.first[program.len()] |= first;
                entries.last[program.len()] |= last;
                entries.programs.entry(program).or_default().push(entry);
            }
        }
        entries
    });
    let entries = &*ENTRIES;
    let (first, last) = ends(program);
    let length = program.len();
    if length > LONGEST || entries.first[length] & first == 0 || entries.last[length] & last == 0 {
        return &[];
    }
    entries.programs.get(program).map_or(&[], Vec::as_slice)
}

/// A bit for the first letter of a word, and one for the last. All words are in ASCII here.
fn ends(word: &str) -> (u128, u128) {
    let bit = |byte: Option<&u8>| byte.map_or(0, |byte| 1 << (byte & 127));
    (bit(word.as_bytes().first()), bit(word.as_bytes().last()))
}

/// The programs that this knows.
pub fn programs() -> impl Iterator<Item = &'static str> {
    COMMANDS.iter().flat_map(|entry| entry.0.split_whitespace())
}

/// All secrets that are arguments of a program, in order. `escaped` is for JSON.
pub fn arguments(text: &str, escaped: bool) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut last: Option<Line> = None;
    let mut nested = 0;
    for (word, entries) in words(text) {
        // In `docker exec db mysql -p…`, the second program is an argument of the first. A line can have thousands of
        // them, so it's only read once.
        let inside = last.as_ref().and_then(|line| line.position(&word));
        if inside.is_none() {
            let is_nested = last.as_ref().is_some_and(|last| word.start < last.end);
            nested = if is_nested { nested + 1 } else { 0 };
            if nested > NESTED {
                continue;
            }
            let line = Line::read(text, &word, escaped);
            // The one that goes further is more useful for the next program.
            if last.as_ref().is_none_or(|last| last.end <= line.end) {
                last = Some(line);
            } else {
                line.behind(&word, 0).secrets(entries, &mut found);
                continue;
            }
        }
        if let Some(line) = &last {
            let first = inside.map_or(0, |index| index + 1);
            line.behind(&word, first).secrets(entries, &mut found);
        }
    }
    found.sort_by_key(|range| range.start);
    found.dedup();
    found
}

/// The last command of a text, if it goes on in the next line.
pub fn unfinished(text: &str) -> Option<&str> {
    let line = text.trim_end_matches(['\r', '\n']).rsplit('\n').next()?;
    // Everything else is a line of its own, and this is asked for each one.
    if !line.ends_with(['\\', ',']) && !line.trim_start().starts_with("- ") {
        return None;
    }
    let (word, _) = words(text).find(|(word, _)| Line::read(text, word, false).open)?;
    let start = text[..word.start].rfind('\n').map_or(0, |at| at + 1);
    (text.len() - start <= LONG_ABOVE).then(|| &text[start..])
}

/// All names of programs in a text.
fn words(text: &str) -> impl Iterator<Item = (Range<usize>, &'static [Entry])> {
    let bytes = text.as_bytes();
    let is_part = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.');
    let mut at = 0;
    std::iter::from_fn(move || {
        while at < bytes.len() {
            if !is_part(bytes[at]) {
                at += 1;
                continue;
            }
            let start = at;
            while at < bytes.len() && is_part(bytes[at]) {
                at += 1;
            }
            // Arguments follow after a space, or after the quote in `["curl", "-u", …]`.
            let next = bytes.get(at).copied().unwrap_or(b' ');
            if !matches!(next, b' ' | b'\t' | b'\n' | b'\r' | b'"' | b'\'' | b'\\') {
                continue;
            }
            // In JSON, `\n` would stick to the front.
            let mut word = start..at;
            if start > 0 && bytes[start - 1] == b'\\' && b"nrt".contains(&bytes[start]) {
                word.start += 1;
            }
            let name = &text[word.clone()];
            let entries = entries(name.strip_suffix(".exe").unwrap_or(name));
            if !entries.is_empty() {
                return Some((word, entries));
            }
        }
        None
    })
}

/// What stands behind the name of a program.
struct Line<'a> {
    text: &'a str,
    /// Without the quotes around them, in order.
    arguments: Vec<Range<usize>>,
    /// Where the last one ends.
    end: usize,
    /// The next line belongs to it.
    open: bool,
}

/// The quote that a text begins with: `"`, `'`, or `\"` in JSON.
fn quote(text: &str, escaped: bool) -> Option<&'static str> {
    let double = if escaped { "\\\"" } else { "\"" };
    [double, "'"]
        .into_iter()
        .find(|quote| text.starts_with(quote))
}

/// The quote that is open at the end of a line, as in `sh -c "curl …`. The one in `don't` is none.
fn open_quote(before: &str, escaped: bool) -> Option<&'static str> {
    let (mut open, mut last, mut at) = (None, ' ', 0);
    while let Some(letter) = before[at..].chars().next() {
        match quote(&before[at..], escaped) {
            Some(quote) => {
                if open == Some(quote) {
                    open = None;
                } else if open.is_none() && !last.is_alphanumeric() {
                    open = Some(quote);
                }
                at += quote.len();
            }
            None => {
                // The string of JSON begins here.
                if escaped && letter == '"' {
                    open = None;
                }
                at += letter.len_utf8();
            }
        }
        last = letter;
    }
    open
}

/// How long the argument is that a text begins with, or 0 if the command ends here.
fn argument(text: &str, outer: Option<&str>, escaped: bool) -> usize {
    let mut at = 0;
    while let Some(letter) = text[at..].chars().next() {
        let rest = &text[at..];
        if let Some(quote) = quote(rest, escaped) {
            if outer == Some(quote) {
                break;
            }
            let content = &rest[quote.len()..];
            let mut ends = content.match_indices(quote).map(|(end, _)| end);
            // In single quotes, a backslash is only a backslash.
            let is_end = |end: &usize| quote != "\"" || !is_escaped(content, *end);
            let Some(end) = ends.find(is_end) else {
                return 0;
            };
            if content[..end].contains('\n') {
                return 0;
            }
            at += end + 2 * quote.len();
            continue;
        }
        // What comes out of `$(cat file)` or `{{ password }}` can have spaces in it.
        let inserted = [("$(", ")"), ("{{", "}}"), ("${", "}")]
            .into_iter()
            .find(|(begin, _)| rest.starts_with(begin));
        if let Some((begin, end)) = inserted
            && let Some(length) = rest[..rest.floor_char_boundary(200)].find(end)
        {
            at += length.max(begin.len()) + end.len();
            continue;
        }
        if letter == '\\' {
            let next = rest[1..].chars().next();
            if next.is_none_or(|next| "\r\n".contains(next)) || escaped && next == Some('n') {
                break;
            }
            // In JSON, a backslash is two of them.
            if escaped && rest.starts_with("\\\\\\n") {
                break;
            }
            at += 1 + next.map_or(0, char::len_utf8);
            continue;
        }
        if letter.is_whitespace() || "|;&<>)`".contains(letter) || escaped && letter == '"' {
            break;
        }
        at += letter.len_utf8();
    }
    at
}

/// Without the quotes around it.
fn unquoted(text: &str, part: Range<usize>) -> Range<usize> {
    let content = &text[part.clone()];
    let quoted = ["\\\"", "\"", "'"].into_iter().find(|quote| {
        content.len() >= 2 * quote.len()
            && content.starts_with(quote)
            && content.ends_with(quote)
            && !content[quote.len()..content.len() - quote.len()].contains(quote)
    });
    let length = quoted.map_or(0, str::len);
    part.start + length..part.end - length
}

/// `-sSu` ends with `-u`.
fn is_cluster(option: &str, known: &str) -> bool {
    let letters = option.strip_prefix('-').unwrap_or_default();
    let known = known.strip_prefix('-').unwrap_or_default();
    known.len() == 1
        && letters.strip_suffix(known).is_some_and(|others| {
            !others.is_empty() && others.chars().all(|letter| CURL.contains(letter))
        })
}

/// Where the value begins in `--auth=app:…`, or in `-p…` if the program allows that.
fn sticks(argument: &str, option: &str, near: bool) -> Option<usize> {
    let rest = argument.strip_prefix(option)?;
    if option.starts_with("--") {
        rest.starts_with('=').then(|| option.len() + 1)
    } else {
        (near && !rest.is_empty()).then_some(option.len())
    }
}

/// The secrets in an argument.
fn secrets(text: &str, argument: Range<usize>, part: Part) -> Vec<Range<usize>> {
    let content = &text[argument.clone()];
    let mut found = Vec::new();
    let value = match part {
        Random if argument.len() < KEY => None,
        All | Random => Some(argument),
        Told(word) => {
            (content.starts_with(word)).then(|| argument.start + word.len()..argument.end)
        }
        Behind(sign) => {
            let at = content.find(sign);
            // Some services want a key as the name of the user.
            let user = &content[..at.unwrap_or(content.len())];
            if sign == ':' && user.len() >= KEY && is_value(user, true) {
                found.push(argument.start..argument.start + user.len());
            }
            at.map(|at| {
                let start = argument.start + at + sign.len_utf8();
                // `user/password@server`
                let server = text[start..argument.end].find('@').filter(|_| sign == '/');
                unquoted(text, start..server.map_or(argument.end, |at| start + at))
            })
        }
    };
    found.extend(value.filter(|value| is_value(&text[value.clone()], part == Random)));
    found
}

impl<'a> Line<'a> {
    fn read(text: &'a str, word: &Range<usize>, escaped: bool) -> Self {
        let limit = text.floor_char_boundary(word.end.saturating_add(LONG).min(text.len()));
        let mut line = Self {
            text,
            arguments: Vec::new(),
            end: word.end,
            open: false,
        };
        let start = text.ceil_char_boundary(word.start.saturating_sub(300));
        let before = &text[start..word.start];
        let before = &before[before.rfind('\n').map_or(0, |at| at + 1)..];
        let path =
            before.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || "_-./".contains(c));
        let behind = &text[word.end..limit];
        if !escaped && line.items(path, behind) {
            return line;
        }
        // `["curl", "-u", …]`
        let listed = ["\\\"", "\"", "'"]
            .into_iter()
            .find(|quote| path.ends_with(quote) && behind.starts_with(quote));
        let limit = if escaped && listed != Some("\"") {
            // Not further than the string of JSON.
            let mut quotes = behind.match_indices('"').map(|(at, _)| at);
            let end = quotes.find(|at| !is_escaped(behind, *at));
            end.map_or(limit, |end| word.end + end)
        } else {
            limit
        };
        match listed {
            Some(quote) => line.strings(quote, limit),
            None => line.shell(open_quote(path, escaped), limit, escaped),
        }
        line
    }

    /// A list in YAML with one argument in each line. Returns whether it's one.
    fn items(&mut self, before: &str, behind: &str) -> bool {
        let item = |line: &str| Some(line.trim_start().strip_prefix("- ")?.len());
        let first = behind.split('\n').next().unwrap_or_default();
        let alone = first.trim_matches(['"', '\'', ' ', '\r']).is_empty();
        if !alone || item(before).is_none_or(|rest| rest > 1) {
            return false;
        }
        let mut at = self.end + first.len() + 1;
        let limit = self.end + LONG;
        while let Some(rest) = self.text.get(at..).filter(|rest| !rest.is_empty()) {
            if at > limit {
                return true;
            }
            let line = rest.split('\n').next().unwrap_or_default();
            let Some(length) = item(line) else {
                return true;
            };
            let start = at + line.len() - length;
            self.push(start..at + line.trim_end().len().max(line.len() - length));
            at += line.len() + 1;
        }
        self.open = true;
        true
    }

    /// Strings with a comma between them.
    fn strings(&mut self, quote: &str, limit: usize) {
        let mut at = self.end + quote.len();
        loop {
            let rest = &self.text[at..limit];
            let gap = rest.len() - rest.trim_start_matches([',', ' ', '\t', '\r', '\n']).len();
            let rest = &rest[gap..];
            if !rest.starts_with(quote) || gap == 0 {
                self.open = rest.is_empty() && at + gap == self.text.len() && gap > 0;
                return;
            }
            let start = at + gap + quote.len();
            let content = &self.text[start..limit];
            let mut ends = content.match_indices(quote).map(|(end, _)| end);
            let Some(end) = ends.find(|end| !is_escaped(content, *end)) else {
                return;
            };
            self.arguments.push(start..start + end);
            at = start + end + quote.len();
            self.end = at;
        }
    }

    /// As in a shell. `outer` is the quote around all of it.
    fn shell(&mut self, outer: Option<&str>, limit: usize, escaped: bool) {
        let mut at = self.end;
        loop {
            let rest = &self.text[at..limit];
            // A line that ends with a backslash goes on.
            let more = if escaped { "\\\\\\n" } else { "\\\n" };
            if rest.starts_with([' ', '\t']) {
                at += 1;
            } else if let Some(more) = [more, "\\\r\n"]
                .iter()
                .find(|more| rest.starts_with(**more))
            {
                at += more.len();
                self.open = at == self.text.len();
            } else {
                let length = argument(rest, outer, escaped);
                if length == 0 {
                    self.end = at;
                    return;
                }
                self.push(at..at + length);
                at += length;
            }
        }
    }

    /// Adds an argument without the quotes around it.
    fn push(&mut self, argument: Range<usize>) {
        self.end = argument.end;
        self.arguments.push(unquoted(self.text, argument));
    }

    /// Which argument this word is, or the end of one, as in `/usr/bin/curl`.
    fn position(&self, word: &Range<usize>) -> Option<usize> {
        let index = self.arguments.partition_point(|place| place.end < word.end);
        let place = self.arguments.get(index)?;
        let is_path = |path: &str| path.is_empty() || path.ends_with('/') && !path.contains(' ');
        (place.end == word.end
            && place.start <= word.start
            && is_path(&self.text[place.start..word.start]))
        .then_some(index)
    }

    /// The command that begins with this word, and with this argument behind it.
    fn behind(&self, word: &Range<usize>, first: usize) -> Command<'_> {
        let last = self.arguments.len().min(first + MOST);
        Command {
            text: self.text,
            program: &self.text[word.clone()],
            arguments: &self.arguments[first..last],
            end: self.end,
        }
    }
}

/// A program and its arguments.
struct Command<'a> {
    text: &'a str,
    program: &'a str,
    arguments: &'a [Range<usize>],
    /// Where the last one ends.
    end: usize,
}

impl<'a> Command<'a> {
    fn argument(&self, index: usize) -> &'a str {
        self.arguments
            .get(index)
            .map_or("", |place| &self.text[place.clone()])
    }

    /// Where the arguments begin that count, if these words are among them.
    fn after(&self, words: &str) -> Option<usize> {
        if words.is_empty() {
            return Some(0);
        }
        words.split('|').find_map(|words| {
            let count = words.split(' ').count();
            let is_it = |start: &usize| {
                (words.split(' ').zip(*start..)).all(|(word, index)| self.argument(index) == word)
            };
            (0..self.arguments.len())
                .find(is_it)
                .map(|start| start + count)
        })
    }

    fn secrets(&self, entries: &[Entry], found: &mut Vec<Range<usize>>) {
        for entry in entries {
            self.find(entry, found);
        }
    }

    fn find(&self, entry: Entry, found: &mut Vec<Range<usize>>) {
        let (_, words, place, part) = *entry;
        let Some(first) = self.after(words) else {
            return;
        };
        let mut add = |argument: Range<usize>| found.extend(secrets(self.text, argument, part));
        let is_option = |index: &usize| self.argument(*index).starts_with(['-', '+']);
        let indices = first..self.arguments.len();
        match place {
            Next(options) | Near(options) => {
                for index in indices {
                    let option = self.argument(index);
                    let is_it = |known| {
                        option == known || self.program == "curl" && is_cluster(option, known)
                    };
                    let mut known = options.split(' ');
                    if options.split(' ').any(is_it) {
                        // Without a value, the program asks for it.
                        if index + 1 < self.arguments.len() && !is_option(&(index + 1)) {
                            add(self.arguments[index + 1].clone());
                        }
                    } else if let Some(length) =
                        known.find_map(|known| sticks(option, known, matches!(place, Near(_))))
                    {
                        let Range { start, end } = self.arguments[index];
                        add(unquoted(self.text, start + length..end));
                    }
                }
            }
            Stuck(options) => {
                for index in indices {
                    let option = self.argument(index);
                    let known = options.split(' ').find(|known| option.starts_with(known));
                    // With `-password`, somebody mixed it up with `--password`.
                    if let Some(known) = known.filter(|_| !option.starts_with("-password")) {
                        let Range { start, end } = self.arguments[index];
                        add(unquoted(self.text, start + known.len()..end));
                    }
                }
            }
            Number(number) => {
                let index = indices.filter(|index| !is_option(index)).nth(number - 1);
                index
                    .into_iter()
                    .for_each(|index| add(self.arguments[index].clone()));
            }
            Last(letter) => {
                let told = |index: usize| {
                    let option = self.argument(index);
                    is_option(&index) && !option.starts_with("--") && option.contains(letter)
                };
                let plain = indices.clone().filter(|index| !is_option(index)).count();
                if indices.clone().any(told) && plain >= 2 {
                    add(self.arguments[indices.end - 1].clone());
                }
            }
            Pairs(option) => {
                for index in indices {
                    let (argument, start) = (self.argument(index), self.arguments[index].start);
                    let Some(pair) = argument.strip_prefix(option) else {
                        continue;
                    };
                    let (pair, start) = match (option, pair.strip_prefix('=')) {
                        ("", _) if !is_option(&index) => (pair, start),
                        ("", _) => continue,
                        (_, Some(pair)) => (pair, start + option.len() + 1),
                        (_, None) => (self.argument(index + 1), {
                            let next = self.arguments.get(index + 1);
                            next.map_or(0, |next| next.start)
                        }),
                    };
                    let whole = unquoted(self.text, start..start + pair.len());
                    let pair = &self.text[whole.clone()];
                    // With an `@`, Vault takes it from a file.
                    if let Some((name, value)) = pair.split_once('=')
                        && !value.starts_with('@')
                        && !HARMLESS.iter().any(|end| {
                            let rest = name.len().checked_sub(end.len());
                            rest.and_then(|at| name.get(at..))
                                .is_some_and(|name| name.eq_ignore_ascii_case(end))
                        })
                    {
                        add(unquoted(self.text, whole.end - value.len()..whole.end));
                    }
                }
            }
            Piped => {
                let rest = &self.text[self.end..];
                let rest = &rest[..rest.floor_char_boundary(300)];
                let rest = rest.split('\n').next().unwrap_or_default();
                let Some(reader) = rest.trim_start().strip_prefix('|') else {
                    return;
                };
                let last = self.arguments.last().filter(|_| !reader.starts_with('|'));
                if let Some(last) = last
                    && let Some(reader) = READERS.iter().find(|known| reader.contains(**known))
                {
                    let end = self.text[last.clone()].trim_end_matches("\\n").len();
                    let last = last.start..last.start + end;
                    let part = if *reader == "chpasswd" {
                        Behind(':')
                    } else {
                        All
                    };
                    found.extend(secrets(self.text, last, part));
                }
            }
            Added => {
                let mut plain = indices
                    .clone()
                    .filter(|index| !self.argument(*index).starts_with('/'));
                let is_new = |index: usize| self.argument(index).eq_ignore_ascii_case("/add");
                if indices.clone().any(is_new)
                    && let Some(index) = plain.nth(1)
                {
                    add(self.arguments[index].clone());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, escaped: bool) -> Vec<&str> {
        let places = arguments(text, escaped).into_iter();
        places.map(|place| &text[place]).collect()
    }

    /// Made up. In the lines below, `*` stands for it, so that other scanners don't complain about this file.
    const PASSWORD: &str = "kw7tz4mn";
    const KEY: &str = "q7zrk2mw9xtb4lpv";

    #[test]
    fn every_program_has_its_own_option() {
        for line in [
            "curl -u app:* https://example.com",
            "/usr/bin/curl -sSLu app:* https://example.com",
            "curl.exe --user 'app:*' https://example.com",
            "curl --proxy-user app:\"*\" https://example.com",
            "http --auth=app:* GET example.com",
            "lftp -u app,* sftp://example.com",
            "sshpass -p * ssh app@host",
            "sshpass -p'*' ssh app@host",
            "mysql -u root -p* shop",
            "mysqldump -uroot -p\"*\" shop > shop.sql",
            "docker exec db sh -c \"mysql -p* shop\" && echo done",
            "redis-cli -h cache -a * ping",
            "mongosh -u root -p * shop",
            "sqlplus -s app/*@//db:1521/shop",
            "ldapsearch -x -D cn=admin -w * -b dc=example",
            "htpasswd -nbB admin *",
            "rabbitmqctl add_user app *",
            "smbclient -U 'OFFICE\\app%*' //files/shop",
            "xfreerdp /v:host /u:app /p:*",
            "net user app * /add",
            "7z a -p* shop.7z shop",
            "unzip -P * shop.zip",
            "openssl pkcs12 -in a.p12 -passin pass:* -passout file:out",
            "keytool -list -keystore a.jks -storepass *",
            "security unlock-keychain -p * login.keychain",
            "docker login -u app -p * ghcr.io",
            "kubectl create secret generic shop --from-literal=pin=* --from-literal=username=app4711",
            "kubectl -n shop create secret generic shop --from-literal pin='*'",
            "vault kv put secret/shop pin=* cert=@shop.pem",
            "gh secret set PIN --body *",
            "mc alias set local http://minio:9000 app4711 *",
            "echo \"*\" | docker login -u app --password-stdin",
            "echo '*' | sudo -S apt-get update",
            "echo 'app:*' | chpasswd",
            "I don't know why curl -u app:'*' fails",
            "subprocess.run([\"curl\", \"-u\", \"app:*\", url])",
            "CMD ['redis-cli', '-a', '*', 'ping']",
            "command:\n  - redis-cli\n  - -a\n  - *\n  - ping\nports: []",
            "curl \\\n  --silent \\\n  --user app:* \\\n  https://example.com",
        ] {
            let line = line.replace('*', PASSWORD);
            assert_eq!(found(&line, false), [PASSWORD], "{line}");
        }
    }

    #[test]
    fn a_key_can_be_the_name_of_the_user() {
        let line = format!("curl -u {KEY}: https://api.example.com");
        assert_eq!(found(&line, false), [KEY]);
        let line = format!("curl -u {KEY}:{PASSWORD} https://api.example.com");
        assert_eq!(found(&line, false), [KEY, PASSWORD]);
        assert_eq!(found(&format!("vault login {KEY}"), false), [KEY]);
    }

    #[test]
    fn everything_else_stays() {
        for line in [
            "curl -u \"$USER:$PASSWORD\" https://example.com",
            "curl -u \"$(cat user):$(cat password)\" https://example.com",
            "curl -u {{ user }}:{{ password }} https://example.com",
            "curl -u <user>:<password> https://example.com",
            "curl -u user:password https://example.com",
            "curl -u app https://example.com",
            "curl -o app:kw7tz4mn https://example.com",
            "mysql -u root -p shop2026",
            "mysql -u root -P3307 shop",
            "mongodump -p --authenticationDatabase=admin2",
            "docker run -p 8080:80 nginx",
            "docker run --name shop -p 127.0.0.1:8080:80 nginx",
            "ssh -p 2222 app@host",
            "openssl req -keyout server2.key -keyform PEM8",
            "openssl rsa -passin env:SHOP_PASS2 -in a.pem",
            "htpasswd -c /etc/nginx/htpasswd2 app",
            "echo kw7tz4mn | grep kw7",
            "echo kw7tz4mn || sudo -S true",
            "ldapsearch -x -W -D cn=admin2",
            "vault login failed for role2",
            "net user interface stories2",
            "my-curl -u app:kw7tz4mn",
            "see `curl -u`: app:kw7tz4mn",
            "\"curl\": \"app:kw7tz4mn\"",
        ] {
            assert_eq!(found(line, false), [""; 0], "{line}");
        }
    }

    #[test]
    fn json_has_other_quotes_and_lines() {
        for json in [
            r#"{"cmd":"curl -u app:* https://example.com"}"#,
            r#"{"cmd":"sh -c \"mysql -p* shop\"\nls"}"#,
            r#"{"cmd":"cd x\ncurl -u \"app:*\" y"}"#,
            r#"{"cmd":"curl \\\n  -u app:* y"}"#,
            r#"{"cmd":["redis-cli","-a","*"]}"#,
            r#"{"cmd":"[\"redis-cli\", \"-a\", \"*\"]"}"#,
        ] {
            let json = json.replace('*', PASSWORD);
            assert_eq!(found(&json, true), [PASSWORD], "{json}");
        }
        let two = r#"{"cmd":"mysql -u root -p","note":"kw7tz4mn"}"#;
        assert_eq!(found(two, true), [""; 0]);
    }

    #[test]
    fn a_command_can_go_on() {
        assert_eq!(unfinished("ls\ncurl -s \\\n"), Some("curl -s \\\n"));
        assert_eq!(unfinished("  - redis-cli\n"), Some("  - redis-cli\n"));
        assert_eq!(unfinished("run([\"curl\",\n"), Some("run([\"curl\",\n"));
        for complete in ["curl -s x\n", "ls \\\n", "- curl is a program\n", ""] {
            assert_eq!(unfinished(complete), None, "{complete}");
        }
    }

    #[test]
    fn the_list_makes_sense() {
        for program in programs() {
            assert!(program.len() <= LONGEST && program.is_ascii(), "{program}");
            assert!(!entries(program).is_empty(), "{program}");
        }
    }
}
