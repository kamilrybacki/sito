//! `sito`: takes secrets out of whatever flows through it.

use std::error::Error;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use sito::clean::{CAREFUL, Cleaner, SURE, find};
use sito::hook::{Answer, answer, count};

const HELP: &str = "\
Usage: kubectl logs my-pod | sito
       sito scan [path ...]
       sito scan --staged
       sito hook

  (nothing)   Copies stdin to stdout, line by line, with secrets replaced by names like [secret-1a2b]
  scan        Lists secrets in files and folders. Exits with 1 if there are any
  hook        Speaks to Claude Code, for PreToolUse, PostToolUse and UserPromptSubmit

  --staged    Only what is about to be committed, for a Git hook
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

/// Prints the secrets in a file and returns how many there are. `line_of` turns lines of the text into
/// lines of the file.
fn report(name: &str, text: &str, sure: f32, line_of: impl Fn(usize) -> usize) -> usize {
    let mut secrets = 0;
    for secret in find(text, false, sure) {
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
        println!("{name}:{line}: {beginning}… ({} characters)", secret.len());
        secrets += 1;
    }
    secrets
}

fn scan(paths: &[&str], sure: f32) -> Result<usize, Box<dyn Error>> {
    let mut found = Vec::new();
    for path in if paths.is_empty() { &["."] } else { paths } {
        files(Path::new(path), &mut found).map_err(|error| format!("{path}: {error}"))?;
    }
    let mut secrets = 0;
    for file in found {
        let bytes = fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        if !bytes.contains(&0) {
            let text = String::from_utf8_lossy(&bytes);
            secrets += report(&file.display().to_string(), &text, sure, |line| line + 1);
        }
    }
    Ok(secrets)
}

/// Looks at the lines that the next commit adds.
fn scan_staged(sure: f32) -> Result<usize, Box<dyn Error>> {
    let git = Command::new("git")
        .args([
            "-c",
            "core.quotepath=off",
            "diff",
            "--cached",
            "--unified=0",
        ])
        .args([
            "--no-color",
            "--no-ext-diff",
            "--no-prefix",
            "--diff-filter=d",
        ])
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
        let text: Vec<_> = added.iter().map(|(_, line)| *line).collect();
        secrets += report(name, &text.join("\n"), sure, |line| added[line].0);
    }
    Ok(secrets)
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
    let mut arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    let all = arguments.len();
    arguments.retain(|argument| *argument != "--careful");
    let sure = if arguments.len() < all { CAREFUL } else { SURE };
    let mut cleaner = Cleaner::default();
    match arguments[..] {
        [] => {
            filter(&mut cleaner)?;
            if cleaner.replaced > 0 {
                eprintln!("sito: replaced {}", count(cleaner.different()));
            }
        }
        ["scan", ref paths @ ..] => {
            let secrets = match paths {
                ["--staged"] => scan_staged(sure)?,
                paths => scan(paths, sure)?,
            };
            eprintln!("{} found", count(secrets));
            return Ok(ExitCode::from(u8::from(secrets > 0)));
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
}
