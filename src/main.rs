//! `sito`: takes secrets out of whatever flows through it.

use std::error::Error;
use std::ffi::OsString;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use sito::always::{Always, FILE};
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

  (nothing)   Masks secrets: copies stdin to stdout with names like [secret-1a2b] in their place
  scan        Says where secrets are in files and folders. Exits with 1 if there are any, with 2 if it can't look
  hook        Masks for Claude Code, for PreToolUse, PostToolUse and UserPromptSubmit
  learn       Learns from mistakes and stores what it learned in .sito/, see below

  --staged    Only what is about to be committed, for a Git hook
  --since     Only what was added after a commit
  --skip      A file or folder to leave out. Can be given more than once
  --github    Also marks the lines in GitHub Actions
  --careful   Finds as much as masking does, with more false alarms

Comments in a line:
  sito:allow    This only looks like a secret. `scan` skips the line
  sito:secret   This is a secret, whatever it looks like. Counts for everything

Learning:
  sito learn                              From all of these comments. If SITO_JUDGE_URL and
                                          SITO_JUDGE_MODEL are set, also asks that language model about
                                          unclear strings, without showing them to it
  echo 'pin: 4711' | sito learn --secret      This was missed
  echo 'ref: 9a...' | sito learn --harmless   This was a false alarm

`scan` uses .sito/weights.bin if it's there. Masking doesn't, because a folder that somebody else made
could contain weights that let secrets through.

What is always secret stands in .sito/always.txt, one per line:
  DOOR_CODE =     whatever stands behind this name
  acme_live_*     whatever begins like this

Environment:
  SITO_LEARNED_WEIGHTS_FILE        Weights to use, also for masking
  SITO_ALWAYS_SECRET_FILE          One more list of what is always secret
  SITO_BUILT_IN_SECRET_NAMES=off   Forgets what passwords and keys are usually called, such as DB_PASSWORD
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

/// A variable by its name, or by the one that it had up to version 1.4. The new one counts even if it's empty.
fn setting(name: &str, old: &str) -> Option<OsString> {
    std::env::var_os(name).or_else(|| std::env::var_os(old))
}

/// The network with the weights that `SITO_LEARNED_WEIGHTS_FILE` names. If it's set but empty, the ones in the program
/// are used, and `otherwise` if it isn't set.
fn guesser(otherwise: Option<PathBuf>) -> Result<Guesser, String> {
    let file = match setting("SITO_LEARNED_WEIGHTS_FILE", "SITO_WEIGHTS") {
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

/// What is always secret, by the names that sito knows, by the list in the current folder and by the file that
/// `SITO_ALWAYS_SECRET_FILE` names. `complain` gets what is wrong, unless it's with that file.
fn always(mut complain: impl FnMut(String) -> Result<(), String>) -> Result<Always, String> {
    let file = Path::new(FOLDER).join(FILE);
    let name = |file: &Path, why: &str| format!("{}: {why}", file.display());
    let names = setting("SITO_BUILT_IN_SECRET_NAMES", "SITO_NAMES").unwrap_or_default();
    let mut always = match names.to_str() {
        Some("off") => Always::empty(),
        Some("") => Always::default(),
        _ => {
            complain("SITO_BUILT_IN_SECRET_NAMES can only be `off`".to_owned())?;
            Always::default()
        }
    };
    match Always::load(&file) {
        Ok((list, wrong)) => {
            if let Some(why) = wrong.first() {
                complain(name(&file, why))?;
            }
            always.extend(list);
        }
        Err(why) => complain(name(&file, &why))?,
    }
    let file = setting("SITO_ALWAYS_SECRET_FILE", "SITO_ALWAYS");
    if let Some(file) = file.filter(|file| !file.is_empty()) {
        let file = PathBuf::from(file);
        let text =
            std::fs::read_to_string(&file).map_err(|error| name(&file, &error.to_string()))?;
        let (more, wrong) = Always::parse(&text);
        if let Some(why) = wrong.first() {
            return Err(name(&file, why));
        }
        always.extend(more);
    }
    Ok(always)
}

/// Takes out secrets, with everything that's known about them here.
fn cleaner() -> Result<Cleaner, String> {
    // The folder can be from somebody else. A broken list in it must not keep sito from masking.
    let mut always = always(|why| {
        eprintln!("sito: {why}");
        Ok(())
    })?;
    let variables = std::env::vars_os();
    always.look_up(
        variables.filter_map(|(name, value)| {
            Some((name.into_string().ok()?, value.into_string().ok()?))
        }),
    );
    Ok(Cleaner::new(CAREFUL, guesser(None)?, always))
}

fn scan(arguments: &[&str]) -> Result<usize, Box<dyn Error>> {
    let scan = Scan::parse(arguments)?;
    scan.run(
        &guesser(Some(Path::new(FOLDER).join(WEIGHTS)))?,
        &always(Err)?,
    )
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
        always: always(Err)?,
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
            let mut cleaner = cleaner()?;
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
            let mut cleaner = cleaner()?;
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
