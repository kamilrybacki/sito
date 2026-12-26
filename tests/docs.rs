//! Keeps the documentation true: runs its examples and compares its tables with the code.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use sito::known::{addresses, formats};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
    let text = fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    text.replace("\r\n", "\n")
}

fn pages() -> Vec<(String, String)> {
    let mut pages: Vec<PathBuf> = (fs::read_dir(root().join("docs/pages")).unwrap())
        .map(|entry| entry.unwrap().path())
        .collect();
    pages.sort();
    let name = |path: &PathBuf| path.file_name().unwrap().to_str().unwrap().to_owned();
    (pages.iter())
        .map(|path| (name(path), read(&format!("docs/pages/{}", name(path)))))
        .collect()
}

/// A fenced block: what stands behind the backticks, and what is inside.
struct Block {
    info: String,
    text: String,
}

fn blocks(page: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut open: Option<Block> = None;
    for line in page.lines() {
        // Some stand in a list and are indented.
        let fence = line.trim_start().strip_prefix("```");
        match (&mut open, fence) {
            (Some(_), Some(_)) => blocks.extend(open.take()),
            (Some(block), None) => block.text += &format!("{line}\n"),
            (None, Some(info)) => {
                open = Some(Block {
                    info: info.to_owned(),
                    text: String::new(),
                });
            }
            (None, None) => {
                // `<!-- run: … -->` prepares something that readers don't have to see.
                let hidden = line.strip_prefix("<!-- run: ");
                if let Some(command) = hidden.and_then(|line| line.strip_suffix(" -->")) {
                    blocks.push(Block {
                        info: "console".to_owned(),
                        text: format!("$ {command}\n"),
                    });
                }
            }
        }
    }
    assert!(open.is_none(), "a block has no end");
    blocks
}

/// Blocks with a title become files, and commands behind `$` have to print what stands below them.
#[cfg(unix)]
#[test]
fn examples_print_what_the_pages_say() {
    use std::process::Command;

    /// Something that no example prints.
    const NEXT: &str = "=== next ===";

    let program = Path::new(env!("CARGO_BIN_EXE_sito")).parent().unwrap();
    let path = format!("{}:{}", program.display(), std::env::var("PATH").unwrap());
    let mut commands = 0;
    for (name, page) in pages() {
        let folder = std::env::temp_dir().join(format!("sito-docs-{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for block in blocks(&page) {
            if let Some((_, title)) = block.info.split_once("title=\"") {
                let file = folder.join(title.trim_end_matches('"'));
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, &block.text).unwrap();
            }
            if block.info != "console" {
                continue;
            }
            // Each command with the lines below it.
            let mut examples: Vec<(&str, String)> = Vec::new();
            for line in block.text.lines() {
                match line.strip_prefix("$ ") {
                    Some(command) => examples.push((command, String::new())),
                    None => examples.last_mut().unwrap().1 += &format!("{line}\n"),
                }
            }
            // The exit code of one is there for the next, for `echo $?`.
            let script: String = (examples.iter())
                .map(|(command, _)| format!("(exit $code); {command}\ncode=$?; echo '{NEXT}'\n"))
                .collect();
            let output = Command::new("bash")
                .args(["-c", &format!("exec 2>&1; code=0\n{script}")])
                .current_dir(&folder)
                .env("PATH", &path)
                .env("HOME", &folder)
                .env_remove("SITO_LEARNED_WEIGHTS_FILE")
                .envs(["GIT_AUTHOR_NAME", "GIT_COMMITTER_NAME"].map(|name| (name, "Somebody")))
                .envs(["GIT_AUTHOR_EMAIL", "GIT_COMMITTER_EMAIL"].map(|name| (name, "a@b.example")))
                .output()
                .unwrap();
            let printed = String::from_utf8(output.stdout).unwrap();
            for ((command, expected), printed) in examples.iter().zip(printed.split(NEXT)) {
                assert_eq!(printed.trim(), expected.trim(), "{name}: {command}");
                commands += 1;
            }
        }
        fs::remove_dir_all(&folder).unwrap();
    }
    assert!(commands >= 15, "only {commands} commands were found");
}

/// Everything in backticks.
fn code(page: &str) -> BTreeSet<&str> {
    page.split('`').skip(1).step_by(2).collect()
}

#[test]
fn every_known_format_is_listed() {
    let formats: Vec<_> = formats().chain(addresses()).collect();
    assert!(formats.len() > 200);
    let page = read("docs/pages/what-it-finds.md");
    let listed = code(&page);
    let missing: Vec<_> = (formats.iter())
        .filter(|format| !listed.contains(**format))
        .collect();
    assert!(
        missing.is_empty(),
        "missing in what-it-finds.md: {missing:?}"
    );
}

#[test]
fn every_known_program_is_listed() {
    let page = read("docs/pages/what-it-finds.md");
    let section = page
        .split("\n## ")
        .find(|part| part.starts_with("Commands"));
    let rows = section
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("| `"));
    let listed: BTreeSet<_> = rows
        .flat_map(|row| code(row.split(" | ").next().unwrap()))
        .collect();
    let known: BTreeSet<_> = sito::command::programs().collect();
    assert_eq!(listed, known);
}

#[test]
fn every_known_name_is_listed() {
    let page = read("docs/pages/always.md");
    let listed = code(&page);
    for name in sito::common::PASSWORDS.iter().chain(sito::common::KEYS) {
        let name = name.trim_start_matches('*');
        assert!(listed.contains(name), "missing in always.md: {name}");
    }
}

/// So that nobody counts wrong when a program is added.
#[test]
fn the_number_of_programs_is_right() {
    let programs: BTreeSet<_> = sito::command::programs().collect();
    let page = read("docs/pages/benchmark.md");
    let count = format!("where {} programs expect them", programs.len());
    assert!(page.contains(&count), "{count}");
}

/// So that nobody counts wrong when a format is added.
#[test]
fn the_number_of_beginnings_is_right() {
    let count = formats().count();
    let page = read("docs/pages/benchmark.md");
    assert!(
        page.contains(&format!("it knows {count} beginnings of keys")),
        "{count}"
    );
}

#[test]
fn every_option_variable_and_event_is_listed() {
    let page = read("docs/pages/reference.md");
    let words = |file: &str, start: &str| -> BTreeSet<String> {
        let text = read(file);
        let of_a_word = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        (text.split(|c| !of_a_word(c)))
            .filter(|word| word.starts_with(start) && word.len() > start.len())
            .map(str::to_owned)
            .collect()
    };
    let main = read("src/main.rs");
    let help = &main[main.find("const HELP").unwrap()..main.find("fn filter").unwrap()];
    let options = (help.split(|c: char| !c.is_ascii_alphanumeric() && c != '-'))
        .filter(|word| word.starts_with("--") && word.len() > 2)
        .map(str::to_owned);
    let mut all: BTreeSet<_> = options.collect();
    all.extend(words("src/main.rs", "SITO_"));
    all.extend(words("src/judge.rs", "SITO_"));
    all.extend(["PreToolUse", "PostToolUse", "UserPromptSubmit"].map(str::to_owned));
    let missing: Vec<_> = all.iter().filter(|word| !page.contains(*word)).collect();
    assert!(missing.is_empty(), "missing in reference.md: {missing:?}");
}

/// Compares the table of settings with `action.yml`: the same names in the same order, and the same
/// defaults.
#[test]
fn settings_of_the_actions_are_right() {
    for (action, page, others) in [
        (
            "action.yml",
            "docs/pages/github-action.md",
            &["path", "skip"][..],
        ),
        (
            "learn/action.yml",
            "docs/pages/learning.md",
            &["path", "skip", "token"],
        ),
    ] {
        let source = read(action);
        let inputs = &source[source.find("\ninputs:").unwrap()..source.find("\noutputs:").unwrap()];
        let mut settings: Vec<(String, String)> = Vec::new();
        for line in inputs.lines() {
            if let Some(name) = line.strip_prefix("  ").filter(|l| !l.starts_with(' ')) {
                settings.push((name.trim_end_matches(':').to_owned(), String::new()));
            } else if let Some(default) = line.trim().strip_prefix("default: ") {
                settings.last_mut().unwrap().1 = default.trim_matches('"').to_owned();
            }
        }
        let text = read(page);
        let table = &text[text.find("| Setting |").unwrap()..];
        let rows: Vec<_> = (table.lines().skip(2))
            .take_while(|line| line.starts_with('|'))
            .map(|line| line.split('|').map(str::trim).collect::<Vec<_>>())
            .collect();
        assert_eq!(rows.len(), settings.len(), "{page}");
        for (row, (name, default)) in rows.iter().zip(&settings) {
            assert_eq!(row[1], format!("`{name}`"), "{page}");
            // These have words in place of an empty value.
            if !others.contains(&name.as_str()) {
                assert_eq!(row[2], format!("`{default}`"), "{page}: {name}");
            }
        }
    }
}

/// People copy these, so they have to be whole.
#[test]
fn settings_in_json_can_be_read() {
    let mut read = 0;
    for (name, page) in pages() {
        for block in blocks(&page).iter().filter(|b| b.info.starts_with("json")) {
            // Some show only a part of an object.
            let text = match block.text.starts_with('{') {
                true => block.text.clone(),
                false => format!("{{{}}}", block.text),
            };
            if let Err(error) = serde_json::from_str::<serde_json::Value>(&text) {
                panic!("{name}: {error}:\n{text}");
            }
            read += 1;
        }
    }
    assert!(read >= 3);
}

/// The 16 numbers, in the order of the network.
#[test]
fn the_numbers_of_the_network_are_right() {
    use kintsugi::encoding::FeatureEncode;
    let page = read("docs/pages/how-it-works.md");
    let table = &page[page.find("| Number |").unwrap()..];
    let names: Vec<_> = (table.lines().skip(2))
        .map_while(|line| line.strip_prefix("| `")?.split('`').next())
        .collect();
    let features = sito::piece::Look::FEATURES
        .iter()
        .map(|feature| feature.name);
    assert_eq!(names, features.collect::<Vec<_>>());
}

/// The headings of a page as GitHub and the website address them.
fn anchors(page: &str) -> BTreeSet<String> {
    let mut inside = false;
    let headings = page.lines().filter(|line| {
        inside ^= line.trim_start().starts_with("```");
        !inside && line.starts_with('#')
    });
    let anchor = |line: &str| -> String {
        let title = line.trim_start_matches('#').trim().to_lowercase();
        let kept = title
            .chars()
            .filter(|c| c.is_alphanumeric() || " -_".contains(*c));
        kept.map(|c| if c == ' ' { '-' } else { c }).collect()
    };
    headings.map(anchor).collect()
}

#[test]
fn links_lead_somewhere() {
    let mut files: Vec<_> = (pages().into_iter())
        .map(|(name, text)| (format!("docs/pages/{name}"), text))
        .collect();
    files.push(("README.md".to_owned(), read("README.md")));
    files.push(("AGENTS.md".to_owned(), read("AGENTS.md")));
    let mut links = 0;
    for (file, text) in &files {
        for link in text.split("](").skip(1) {
            let link = link.split(')').next().unwrap();
            if link.contains("://") {
                continue;
            }
            links += 1;
            let (path, anchor) = link.split_once('#').unwrap_or((link, ""));
            let target = match path {
                "" => root().join(file),
                path => root().join(file).parent().unwrap().join(path),
            };
            assert!(target.exists(), "{file}: {link}");
            if !anchor.is_empty() {
                let text = fs::read_to_string(&target).unwrap();
                assert!(anchors(&text).contains(anchor), "{file}: {link}");
            }
        }
    }
    assert!(links > 50, "only {links} links were found");
}
