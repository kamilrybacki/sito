//! `sito`: takes secrets out of whatever flows through it.

use std::error::Error;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

use sito::clean::{CAREFUL, Cleaner, SURE, find};
use sito::hook::{Answer, answer, count};

const HELP: &str = "\
Usage: kubectl logs my-pod | sito
       sito scan [path ...]
       sito scan --staged | --since <commit> [path ...]
       sito hook

  (nothing)   Copies stdin to stdout, line by line, with secrets replaced by names like [secret-1a2b]
  scan        Lists secrets in files and folders. Exits with 1 if there are any, with 2 if it can't look
  hook        Speaks to Claude Code, for PreToolUse, PostToolUse and UserPromptSubmit

  --staged    Only what is about to be committed, for a Git hook
  --since     Only what was added after a commit
  --skip      A file or folder to leave out. Can be given more than once
  --github    Also marks the lines in GitHub Actions
  --careful   Finds as much as the other two do, with more false alarms

A line with the comment `sito:allow` is skipped by `scan`.
";
/// In a line of a file, for strings that only look like a secret.
const ALLOW: &str = "sito:allow";
/// Folders nobody wrote by hand.
const SKIPPED: [&str; 5] = [".git", "node_modules", "target", ".venv", "__pycache__"];
/// Larger files are data.
const LARGEST: u64 = 5_000_000;
/// Lines to wait for the end of a private key.
const LONGEST_KEY: usize = 200;

/// Lines are passed on right away, except for keys and certificates, which have to be complete.
fn filter(cleaner: &mut Cleaner) -> io::Result<()> {
    let (mut input, mut output) = (io::stdin().lock(), io::stdout().lock());
    let mut waiting = String::new();
    let mut bytes = Vec::new();
    while input.read_until(b'\n', &mut bytes)? > 0 {
        waiting += &String::from_utf8_lossy(&bytes);
        bytes.clear();
        let begun = waiting.rfind("-----BEGIN ");
        let begun = begun.filter(|&at| !waiting[at..].contains("-----END "));
        if begun.is_some() && waiting.lines().count() < LONGEST_KEY {
            continue;
        }
        output.write_all(cleaner.clean(&waiting, false).as_bytes())?;
        output.flush()?;
        waiting.clear();
    }
    output.write_all(cleaner.clean(&waiting, false).as_bytes())
}

fn files(path: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    if !path.is_dir() {
        found.push(path.to_owned());
        return Ok(());
    }
    let mut entries = fs::read_dir(path)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name();
        let skipped = SKIPPED.iter().any(|skipped| name == *skipped);
        // Links could lead in circles.
        if skipped || entry.file_type()?.is_symlink() || entry.metadata()?.len() > LARGEST {
            continue;
        }
        files(&entry.path(), found)?;
    }
    Ok(())
}

/// What to scan, and how to talk about it.
#[derive(Debug, Default, PartialEq)]
struct Scan<'a> {
    paths: Vec<&'a str>,
    skipped: Vec<&'a str>,
    staged: bool,
    since: Option<&'a str>,
    careful: bool,
    github: bool,
}

impl<'a> Scan<'a> {
    fn parse(arguments: &[&'a str]) -> Result<Self, String> {
        let mut scan = Self::default();
        let mut arguments = arguments.iter();
        while let Some(argument) = arguments.next() {
            let mut value = || {
                let value = arguments.next().copied();
                value.ok_or_else(|| format!("`{argument}` needs a value, try `sito help`"))
            };
            match *argument {
                "--staged" => scan.staged = true,
                "--since" => scan.since = Some(value()?),
                "--skip" => scan.skipped.push(value()?),
                "--careful" => scan.careful = true,
                "--github" => scan.github = true,
                option if option.starts_with("--") => {
                    return Err(format!("`{option}` isn't known, try `sito help`"));
                }
                path => scan.paths.push(path),
            }
        }
        if scan.staged && scan.since.is_some() {
            return Err("`--staged` and `--since` don't go together".to_owned());
        }
        Ok(scan)
    }

    /// Returns how many secrets there are.
    fn run(&self) -> Result<usize, Box<dyn Error>> {
        match self.since {
            // Without the check, it could be taken for an option of Git.
            Some(commit) if commit.starts_with('-') => {
                Err(format!("`{commit}` is no commit").into())
            }
            Some(commit) => self.changes(&[commit, "HEAD"]),
            None if self.staged => self.changes(&["--cached"]),
            None => self.files(),
        }
    }

    fn skips(&self, path: &Path) -> bool {
        let clean = |path: &Path| {
            path.components()
                .filter(|c| *c != Component::CurDir)
                .collect()
        };
        let path: PathBuf = clean(path);
        let by_hand = |skipped: &&str| path.starts_with::<PathBuf>(clean(Path::new(skipped)));
        self.skipped.iter().any(by_hand)
            || path
                .components()
                .any(|c| SKIPPED.iter().any(|skipped| c.as_os_str() == *skipped))
    }

    fn files(&self) -> Result<usize, Box<dyn Error>> {
        let mut found = Vec::new();
        for path in if self.paths.is_empty() {
            &["."][..]
        } else {
            &self.paths
        } {
            files(Path::new(path), &mut found).map_err(|error| format!("{path}: {error}"))?;
        }
        let mut secrets = 0;
        for file in found.iter().filter(|file| !self.skips(file)) {
            let bytes = fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
            if !bytes.contains(&0) {
                let text = String::from_utf8_lossy(&bytes);
                secrets += self.report(&file.display().to_string(), &text, |line| line + 1);
            }
        }
        Ok(secrets)
    }

    /// Looks at the lines that were added.
    fn changes(&self, range: &[&str]) -> Result<usize, Box<dyn Error>> {
        let git = Command::new("git")
            .args([
                "-c",
                "core.quotepath=off",
                "diff",
                "--unified=0",
                "--relative",
            ])
            .args([
                "--no-color",
                "--no-ext-diff",
                "--no-prefix",
                "--diff-filter=d",
            ])
            .args(range)
            .arg("--")
            .args(&self.paths)
            .output()
            .map_err(|error| format!("git: {error}"))?;
        if !git.status.success() {
            return Err(String::from_utf8_lossy(&git.stderr)
                .trim()
                .to_owned()
                .into());
        }
        let mut secrets = 0;
        let diff = String::from_utf8_lossy(&git.stdout);
        for (name, added) in added_lines(&diff) {
            if !self.skips(Path::new(name)) {
                let text: Vec<_> = added.iter().map(|(_, line)| *line).collect();
                secrets += self.report(name, &text.join("\n"), |line| added[line].0);
            }
        }
        Ok(secrets)
    }

    /// Prints the secrets in a file and returns how many there are. `line_of` turns lines of the text
    /// into lines of the file.
    fn report(&self, name: &str, text: &str, line_of: impl Fn(usize) -> usize) -> usize {
        let name = name.strip_prefix("./").unwrap_or(name);
        let mut secrets = 0;
        for secret in find(text, false, if self.careful { CAREFUL } else { SURE }) {
            let start = text[..secret.start].rfind('\n').map_or(0, |at| at + 1);
            if text[start..]
                .lines()
                .next()
                .is_some_and(|line| line.contains(ALLOW))
            {
                continue;
            }
            let line = line_of(text[..secret.start].matches('\n').count());
            // Enough to recognize it, not enough to use it.
            let beginning: String = text[secret.clone()].chars().take(4).collect();
            let what = format!("{beginning}… ({} characters)", secret.len());
            if !self.github {
                println!("{name}:{line}: {what}");
            } else {
                // GitHub leaves the place out of the log. At the start of a line, a file name could be
                // taken for a command.
                println!(
                    "Found in {}:{line}: {what}",
                    escaped(name).replace("%3A", ":")
                );
                println!(
                    "::error file={},line={line},title=This looks like a secret::{what}. If it's real, \
                     replace it with a new one, because it stays in the history. If not, add the \
                     comment {ALLOW} to the line.",
                    escaped(name)
                );
            }
            secrets += 1;
        }
        secrets
    }
}

/// A file name as GitHub Actions wants it. Names in a pull request can be anything.
fn escaped(name: &str) -> String {
    let mut escaped = String::new();
    for character in name.chars() {
        match character {
            '%' | '\r' | '\n' | ':' | ',' => {
                escaped += &format!("%{:02X}", u32::from(character));
            }
            other => escaped.push(other),
        }
    }
    escaped
}

/// The files of a diff without context, with the numbers and texts of their new lines.
fn added_lines(diff: &str) -> Vec<(&str, Vec<(usize, &str)>)> {
    let mut files: Vec<(&str, Vec<(usize, &str)>)> = Vec::new();
    // Lines that still belong to the current hunk. Before that, `+++` is a title and not a line.
    let (mut removed, mut added, mut number) = (0, 0, 0);
    for line in diff.lines() {
        if removed > 0 && line.starts_with('-') {
            removed -= 1;
        } else if added > 0 && line.starts_with('+') {
            if let Some((_, lines)) = files.last_mut() {
                lines.push((number, &line[1..]));
            }
            number += 1;
            added -= 1;
        } else if let Some(name) = line.strip_prefix("+++ ") {
            files.push((name.trim_end_matches('\t'), Vec::new()));
        } else if let Some(hunk) = line.strip_prefix("@@ -") {
            // `@@ -12,3 +15,2 @@`, where `,1` is left out.
            let mut ranges = hunk.split(' ').map(|range| {
                let (start, count) = range
                    .trim_start_matches('+')
                    .split_once(',')
                    .unwrap_or((range.trim_start_matches('+'), "1"));
                (start.parse().unwrap_or(1), count.parse().unwrap_or(0))
            });
            (_, removed) = ranges.next().unwrap_or((0, 0));
            (number, added) = ranges.next().unwrap_or((0, 0));
        }
    }
    files
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    let mut cleaner = Cleaner::default();
    match arguments[..] {
        [] => {
            filter(&mut cleaner)?;
            if cleaner.replaced > 0 {
                eprintln!("sito: replaced {}", count(cleaner.different()));
            }
        }
        ["scan", ref arguments @ ..] => {
            // 1 means secrets, so anything that goes wrong needs another code.
            return Ok(
                match Scan::parse(arguments)
                    .map_err(Into::into)
                    .and_then(|s| s.run())
                {
                    Ok(secrets) => {
                        eprintln!("{} found", count(secrets));
                        ExitCode::from(u8::from(secrets > 0))
                    }
                    Err(error) => {
                        eprintln!("sito: {error}");
                        ExitCode::from(2)
                    }
                },
            );
        }
        ["hook"] => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input)?;
            match answer(&input, &mut cleaner)? {
                Answer::Fine => {}
                Answer::Replace(json) => println!("{json}"),
                Answer::Stop(reason) => {
                    eprintln!("{reason}");
                    return Ok(ExitCode::from(2));
                }
            }
        }
        ["--version"] => println!("sito {}", env!("CARGO_PKG_VERSION")),
        ["help" | "-h" | "--help"] => print!("{HELP}"),
        [unknown, ..] => return Err(format!("`{unknown}` isn't known, try `sito help`").into()),
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    run().unwrap_or_else(|error| {
        // Whoever reads the output may stop early, as `head` does.
        let closed = |error: &io::Error| error.kind() == io::ErrorKind::BrokenPipe;
        if error.downcast_ref::<io::Error>().is_some_and(closed) {
            return ExitCode::SUCCESS;
        }
        eprintln!("sito: {error}");
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_lines_of_a_diff_keep_their_numbers() {
        let diff = "\
diff --git a.txt a.txt
--- a.txt
+++ a.txt
@@ -3 +3,2 @@ fn x()
-old
+new
++++ not a title
@@ -9,2 +11,0 @@
-gone
--- gone, too
diff --git b c.txt b c.txt
new file mode 100644
--- /dev/null
+++ b c.txt\t
@@ -0,0 +1 @@
+only
";
        let expected = [
            ("a.txt", vec![(3, "new"), (4, "+++ not a title")]),
            ("b c.txt", vec![(1, "only")]),
        ];
        assert_eq!(added_lines(diff), expected);
    }

    #[test]
    fn skipped_folders_are_compared_by_name() {
        let scan = Scan::parse(&["--skip", "./tests/data/", "src", "--careful"]).unwrap();
        assert_eq!((&scan.paths[..], scan.careful), (&["src"][..], true));
        assert!(scan.skips(Path::new("tests/data/a.txt")));
        assert!(scan.skips(Path::new("./tests/data")));
        assert!(scan.skips(Path::new("web/node_modules/a.js")));
        assert!(!scan.skips(Path::new("tests/database.txt")));
        assert!(Scan::parse(&["--skip"]).is_err());
        assert!(Scan::parse(&["--sinse", "HEAD"]).is_err());
    }

    #[test]
    fn file_names_cant_give_commands_to_github() {
        assert_eq!(escaped("a,b\n::x"), "a%2Cb%0A%3A%3Ax");
    }
}
