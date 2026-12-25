//! `sito`: takes secrets out of whatever flows through it.

use std::error::Error;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use sito::clean::{Cleaner, SURE, find};
use sito::hook::{Answer, answer, count};

const HELP: &str = "\
Usage: kubectl logs my-pod | sito
       sito scan [path ...]
       sito hook

  (nothing)   Copies stdin to stdout, line by line, with secrets replaced by [secret-1], [secret-2] ...
  scan        Lists secrets in files and folders. Exits with 1 if there are any
  hook        Speaks to Claude Code, for PostToolUse and UserPromptSubmit

  --careful   Finds more, with more false alarms
";
/// The network has to be this sure with `--careful`.
const CAREFUL: f32 = 0.25;
/// Folders nobody wrote by hand.
const SKIPPED: [&str; 5] = [".git", "node_modules", "target", ".venv", "__pycache__"];
/// Larger files are data.
const LARGEST: u64 = 5_000_000;
/// Lines to wait for the end of a private key.
const LONGEST_KEY: usize = 200;

/// Lines are passed on right away, except for private keys, which have to be complete.
fn filter(cleaner: &mut Cleaner) -> io::Result<()> {
    let (mut input, mut output) = (io::stdin().lock(), io::stdout().lock());
    let mut waiting = String::new();
    let mut bytes = Vec::new();
    while input.read_until(b'\n', &mut bytes)? > 0 {
        waiting += &String::from_utf8_lossy(&bytes);
        bytes.clear();
        let begun = waiting.rfind("-----BEGIN ").filter(|&at| {
            waiting[at..].contains("PRIVATE KEY-----") && !waiting[at..].contains("-----END ")
        });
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

fn scan(paths: &[&str], sure: f32) -> Result<usize, Box<dyn Error>> {
    let mut found = Vec::new();
    for path in if paths.is_empty() { &["."] } else { paths } {
        files(Path::new(path), &mut found).map_err(|error| format!("{path}: {error}"))?;
    }
    let mut secrets = 0;
    for file in found {
        let bytes = fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        if bytes.contains(&0) {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        for secret in find(&text, false, sure) {
            let line = 1 + text[..secret.start].matches('\n').count();
            // Enough to recognize it, not enough to use it.
            let start: String = text[secret.clone()].chars().take(4).collect();
            println!(
                "{}:{line}: {start}… ({} characters)",
                file.display(),
                secret.len()
            );
            secrets += 1;
        }
    }
    Ok(secrets)
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let mut arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    let all = arguments.len();
    arguments.retain(|argument| *argument != "--careful");
    let sure = if arguments.len() < all { CAREFUL } else { SURE };
    let mut cleaner = Cleaner::new(sure);
    match arguments[..] {
        [] => {
            filter(&mut cleaner)?;
            if cleaner.replaced > 0 {
                eprintln!("sito: replaced {}", count(cleaner.different()));
            }
        }
        ["scan", ref paths @ ..] => {
            let secrets = scan(paths, sure)?;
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
