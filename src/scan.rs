//! Looks for secrets in files, or in what is new in them.

use std::error::Error;
use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::always::{Always, before_comment};
use crate::clean::{CAREFUL, SURE, find};
use crate::weights::Guesser;

/// In a line of a file, for strings that only look like a secret.
pub const ALLOW: &str = "sito:allow";
/// Folders nobody wrote by hand.
const SKIPPED: [&str; 6] = [
    ".git",
    ".sito",
    "node_modules",
    "target",
    ".venv",
    "__pycache__",
];
/// Larger files are data.
const LARGEST: u64 = 5_000_000;

/// What to scan, and how to talk about it.
#[derive(Debug, Default, PartialEq)]
pub struct Scan<'a> {
    /// Files and folders. None means the current folder.
    pub paths: Vec<&'a str>,
    /// Files and folders to leave out.
    pub skipped: Vec<&'a str>,
    staged: bool,
    since: Option<&'a str>,
    careful: bool,
    github: bool,
}

impl<'a> Scan<'a> {
    /// Reads what stands behind `sito scan`.
    pub fn parse(arguments: &[&'a str]) -> Result<Self, String> {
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
    pub fn run(&self, guesser: &Guesser, always: &Always) -> Result<usize, Box<dyn Error>> {
        let sure = if self.careful { CAREFUL } else { SURE };
        let see = |text: &str| find(text, false, sure, guesser, always);
        match self.since {
            // Without the check, it could be taken for an option of Git.
            Some(commit) if commit.starts_with('-') => {
                Err(format!("`{commit}` is no commit").into())
            }
            Some(commit) => self.changes(see, &[commit, "HEAD"]),
            None if self.staged => self.changes(see, &["--cached"]),
            None => self.files(see),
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

    /// Calls `see` with the name and text of every file.
    pub fn texts(&self, mut see: impl FnMut(&str, &str)) -> Result<(), Box<dyn Error>> {
        let mut found = Vec::new();
        for path in if self.paths.is_empty() {
            &["."][..]
        } else {
            &self.paths
        } {
            files(Path::new(path), &mut found).map_err(|error| format!("{path}: {error}"))?;
        }
        for file in found.iter().filter(|file| !self.skips(file)) {
            let bytes = fs::read(file).map_err(|error| format!("{}: {error}", file.display()))?;
            if !bytes.contains(&0) {
                let name = file.strip_prefix(".").unwrap_or(file).display().to_string();
                see(&name, &String::from_utf8_lossy(&bytes));
            }
        }
        Ok(())
    }

    fn files(&self, see: impl Fn(&str) -> Vec<Range<usize>>) -> Result<usize, Box<dyn Error>> {
        let mut secrets = 0;
        self.texts(|name, text| secrets += self.report(see(text), name, text, |line| line + 1))?;
        Ok(secrets)
    }

    /// Looks at the lines that were added.
    fn changes(
        &self,
        see: impl Fn(&str) -> Vec<Range<usize>>,
        range: &[&str],
    ) -> Result<usize, Box<dyn Error>> {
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
                let text = text.join("\n");
                secrets += self.report(see(&text), name, &text, |line| added[line].0);
            }
        }
        Ok(secrets)
    }

    /// Prints the secrets in a file and returns how many there are. `line_of` turns lines of the text
    /// into lines of the file.
    fn report(
        &self,
        found: Vec<Range<usize>>,
        name: &str,
        text: &str,
        line_of: impl Fn(usize) -> usize,
    ) -> usize {
        let (mut secrets, mut number, mut done) = (0, 0, 0);
        let is_allowed = |start: usize| {
            let line = text[start..].lines().next().unwrap_or_default();
            line.contains(ALLOW) && before_comment(line).is_none()
        };
        let mut allowed = is_allowed(0);
        for secret in found {
            // Each part of the text is looked at once, because there can be thousands of secrets.
            let passed = &text[done..secret.start];
            if let Some(last) = passed.rfind('\n') {
                number += passed.matches('\n').count();
                allowed = is_allowed(done + last + 1);
            }
            done = secret.start;
            if allowed {
                continue;
            }
            let line = line_of(number);
            // Enough to recognize it, not enough to use it.
            let enough = (secret.len() / 4).min(4);
            let beginning: String = text[secret.clone()].chars().take(enough).collect();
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
