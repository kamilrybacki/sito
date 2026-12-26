//! `sito`: takes secrets out of whatever flows through it.

use std::error::Error;
use std::ffi::OsString;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use sito::clean::{CAREFUL, Cleaner};
use sito::hook::{Answer, answer, count};
use sito::judge::Judge;
use sito::learn::{Learning, WEIGHTS};
use sito::scan::Scan;
use sito::weights::Guesser;

const HELP: &str = "\
Usage: kubectl logs my-pod | sito
       sito scan [path ...]
       sito scan --staged | --since <commit> [path ...]
       sito hook
       sito learn [--secret | --harmless | path ...]

  (nothing)   Copies stdin to stdout, line by line, with secrets replaced by names like [secret-1a2b]
  scan        Lists secrets in files and folders. Exits with 1 if there are any, with 2 if it can't look
  hook        Speaks to Claude Code, for PreToolUse, PostToolUse and UserPromptSubmit
  learn       Learns from mistakes and stores what it learned in .sito/, see below

  --staged    Only what is about to be committed, for a Git hook
  --since     Only what was added after a commit
  --skip      A file or folder to leave out. Can be given more than once
  --github    Also marks the lines in GitHub Actions
  --careful   Finds as much as the other two do, with more false alarms

A line with the comment `sito:allow` is skipped by `scan`.

Learning:
  sito learn                              From all `sito:allow` comments. If SITO_JUDGE_URL and
                                          SITO_JUDGE_MODEL are set, also asks that language model about
                                          unclear strings, without showing them to it
  echo 'pin: 4f...' | sito learn --secret     This was missed
  echo 'ref: 9a...' | sito learn --harmless   This was a false alarm

`scan` uses .sito/weights.bin if it's there. The pipe and `hook` only use what SITO_WEIGHTS names, because
a folder that somebody else made could contain weights that let secrets through.
";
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

/// Where weights are if nobody says anything else.
const FOLDER: &str = ".sito";

/// The network with the weights that `SITO_WEIGHTS` names. If it's set but empty, the ones in the program
/// are used, and `otherwise` if it isn't set.
fn guesser(otherwise: Option<PathBuf>) -> Result<Guesser, String> {
    let file = match std::env::var_os("SITO_WEIGHTS") {
        Some(file) => Some(file)
            .filter(|file| *file != OsString::new())
            .map(PathBuf::from),
        None => otherwise.filter(|file| file.exists()),
    };
    let Some(file) = file else {
        return Ok(Guesser::default());
    };
    let loaded = Guesser::load(&file).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(loaded.unwrap_or_else(|| {
        // An update must not stop anybody's work.
        eprintln!(
            "sito: {} has no weights that this version can use. Run `sito learn` again.",
            file.display()
        );
        Guesser::default()
    }))
}

fn scan(arguments: &[&str]) -> Result<usize, Box<dyn Error>> {
    let scan = Scan::parse(arguments)?;
    scan.run(&guesser(Some(Path::new(FOLDER).join(WEIGHTS)))?)
}

fn learn(arguments: &[&str]) -> Result<String, Box<dyn Error>> {
    let (told, arguments) = match arguments {
        ["--secret"] => (Some(true), &[][..]),
        ["--harmless"] => (Some(false), &[][..]),
        arguments => (None, arguments),
    };
    let told = match told {
        Some(secret) => {
            let mut lines = String::new();
            io::stdin().read_to_string(&mut lines)?;
            Some((lines, secret))
        }
        None => None,
    };
    let learning = Learning {
        folder: Path::new(FOLDER),
        scan: Scan::parse(arguments)?,
        judge: Judge::from(|name| std::env::var(name).ok())?,
        told,
    };
    learning.run()
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        [] => {
            let mut cleaner = Cleaner::new(CAREFUL, guesser(None)?);
            filter(&mut cleaner)?;
            if cleaner.replaced > 0 {
                eprintln!("sito: replaced {}", count(cleaner.different()));
            }
        }
        ["scan", ref arguments @ ..] => {
            // 1 means secrets, so anything that goes wrong needs another code.
            return Ok(match scan(arguments) {
                Ok(secrets) => {
                    eprintln!("{} found", count(secrets));
                    ExitCode::from(u8::from(secrets > 0))
                }
                Err(error) => {
                    eprintln!("sito: {error}");
                    ExitCode::from(2)
                }
            });
        }
        ["learn", ref arguments @ ..] => print!("{}", learn(arguments)?),
        ["hook"] => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input)?;
            let mut cleaner = Cleaner::new(CAREFUL, guesser(None)?);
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
