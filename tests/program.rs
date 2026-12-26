//! Runs the program the way a shell or an agent does. All secrets are made up.

use std::io::Write;
use std::process::{Command, Output, Stdio};

fn sito(arguments: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sito"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

/// What stands in for the made-up secrets.
const KEY: &str = "[secret-781f]";
const PASSWORD: &str = "[secret-0cea]";
const BLOCK: &str = "[secret-c8a4]";

const LOG: &str = "\
commit 3f786850e387550fdab836ed7e6dc881de23001b
API_KEY=9fKq2LxT7vRb0WmZ3nYc
retry with API_KEY=9fKq2LxT7vRb0WmZ3nYc, zażółć
password: \"x7Kq9mPz2Wv4Tn8R\"
-----BEGIN PRIVATE KEY-----
MIIEvQIBADANBgkqhkiG9w0BAQ
-----END PRIVATE KEY-----
done";

#[test]
fn a_log_flows_through_without_its_secrets() {
    let output = sito(&[], LOG);
    let expected = format!(
        "\
commit 3f786850e387550fdab836ed7e6dc881de23001b
API_KEY={KEY}
retry with API_KEY={KEY}, zażółć
password: \"{PASSWORD}\"
{BLOCK}
done"
    );
    assert_eq!(text(&output.stdout), expected);
    assert_eq!(text(&output.stderr), "sito: replaced 3 secrets\n");
}

#[test]
fn the_agent_gets_the_output_of_a_tool_without_secrets() {
    let output = sito(
        &["hook"],
        r#"{"session_id":"1","hook_event_name":"PostToolUse","tool_name":"Bash","tool_input":{"command":"cat .env"},
        "tool_response":{"stdout":"MODE=dev\nAPI_KEY=9fKq2LxT7vRb0WmZ3nYc\nport=80","stderr":"","interrupted":false,"isImage":false}}"#,
    );
    let answer = text(&output.stdout);
    let cleaned = r#""updatedToolOutput":{"stdout":"MODE=dev\nAPI_KEY=[secret-781f]\nport=80","stderr":"","interrupted":false,"isImage":false}"#;
    assert!(answer.contains(cleaned), "{answer}");
    assert!(
        answer.contains(r#""hookEventName":"PostToolUse""#),
        "{answer}"
    );
    assert!(output.status.success());
}

#[test]
fn harmless_output_is_left_alone() {
    let input = r#"{"hook_event_name":"PostToolUse","tool_response":"nothing to see"}"#;
    let output = sito(&["hook"], input);
    assert!(output.status.success());
    assert_eq!(text(&output.stdout), "");
}

#[test]
fn a_prompt_with_a_secret_is_stopped_without_repeating_it() {
    let input = r#"{"hook_event_name":"UserPromptSubmit","prompt":"use token: 9fKq2LxT7vRb0WmZ3nYc please"}"#;
    let output = sito(&["hook"], input);
    assert_eq!(output.status.code(), Some(2));
    let reason = text(&output.stderr);
    assert!(reason.starts_with("sito found 1 secret"), "{reason}");
    assert!(!reason.contains("9fKq2LxT7vRb0WmZ3nYc"));
}

#[test]
fn a_scan_shows_where_and_only_the_beginning() {
    let folder = std::env::temp_dir().join(format!("sito-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("node_modules")).unwrap();
    std::fs::write(folder.join("a.log"), LOG).unwrap();
    std::fs::write(folder.join("node_modules/b.log"), LOG).unwrap();
    let output = sito(&["scan", folder.to_str().unwrap()], "");
    std::fs::remove_dir_all(&folder).unwrap();
    let list = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(list.lines().count(), 4, "{list}");
    assert!(list.contains("a.log:2: 9fKq… (20 characters)"), "{list}");
    assert!(!list.contains("9fKq2"), "{list}");
}

/// Runs it in a folder with a list of what is always secret.
fn with_list(name: &str, list: &str, arguments: &[&str], input: &str) -> Output {
    let folder = std::env::temp_dir().join(format!("sito-{name}-{}", std::process::id()));
    std::fs::create_dir_all(folder.join(".sito")).unwrap();
    std::fs::write(folder.join(".sito/always.txt"), list).unwrap();
    std::fs::write(folder.join("more.txt"), "gate_*\n").unwrap();
    std::fs::write(
        folder.join("a.txt"),
        "a gate_x7b, PIN: 4711\nPIN: 0815 # sito:allow",
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_sito"))
        .args(arguments)
        .current_dir(&folder)
        .env("SITO_ALWAYS_SECRET_FILE", "more.txt")
        .env("DOOR_PIN", "open sesame")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let output = child.wait_with_output().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    output
}

#[test]
fn what_is_marked_counts_everywhere() {
    let list = "# ours\nPIN =\n";
    let log = "PIN=4711\n- name: PIN\n  value: 12345\nsaid open sesame to gate_x7b\n";
    let output = with_list("log", list, &[], log);
    let expected = "PIN=[secret]\n- name: PIN\n  value: [secret]\nsaid [secret] to [secret]\n";
    assert_eq!(text(&output.stdout), expected);

    let input = r#"{"hook_event_name":"PostToolUse","tool_response":{"pin":4711,"out":"PIN=\"47 11\"\nx"}}"#;
    let output = with_list("hook", list, &["hook"], input);
    let cleaned = r#""updatedToolOutput":{"pin":"[secret]","out":"PIN=\"[secret]\"\nx"}"#;
    assert!(
        text(&output.stdout).contains(cleaned),
        "{}",
        text(&output.stdout)
    );

    let output = with_list("scan", list, &["scan"], "");
    let expected = "a.txt:1: ga… (8 characters)\na.txt:1: 4… (4 characters)\n";
    assert_eq!(text(&output.stdout), expected);
}

/// Sito knows what passwords are called, and that `PWD` is something else. Only `off` changes that.
#[test]
fn passwords_are_known_by_their_name() {
    let run = |names: &str, arguments: &[&str], input: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_sito"))
            .args(arguments)
            .env("SITO_BUILT_IN_SECRET_NAMES", names)
            .env("PWD", r"C:\work\shop")
            .env("PGPASSWORD", "sunrise-over-gdynia")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        child.wait_with_output().unwrap()
    };
    let log = "DB_PASSWORD=kitten-7\nhasło: \"kotek7\"\npassword=changeme\nin C:\\work\\shop\n\
               psql: sunrise-over-gdynia\n";
    let expected = "DB_PASSWORD=[secret]\nhasło: \"[secret]\"\npassword=changeme\nin C:\\work\\shop\n\
                    psql: [secret-";
    let output = run("", &[], log);
    assert!(
        text(&output.stdout).starts_with(expected),
        "{}",
        text(&output.stdout)
    );
    assert_eq!(text(&run("off", &[], log).stdout), log);
    // A typing mistake stops a scan. Masking goes on, because a leak would be worse.
    let output = run("no", &[], log);
    assert!(text(&output.stdout).starts_with(expected));
    assert!(text(&output.stderr).contains("SITO_BUILT_IN_SECRET_NAMES"));
    assert_eq!(
        run("no", &["scan", "Cargo.toml"], "").status.code(),
        Some(2)
    );
}

/// Up to version 1.4, the variables had shorter names. Nobody's setup may stop working because of that.
#[test]
fn old_names_of_variables_still_count() {
    let folder = std::env::temp_dir().join(format!("sito-old-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("list.txt"), "PIN =\n").unwrap();
    std::fs::write(folder.join("broken.bin"), "nothing").unwrap();
    let run = |variables: &[(&str, &str)]| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_sito"))
            .current_dir(&folder)
            .envs(variables.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // It doesn't read stdin if something is wrong with the weights.
        let input = b"PIN=4711 DB_PASSWORD=kitten-7";
        let _ = child.stdin.take().unwrap().write_all(input);
        let output = child.wait_with_output().unwrap();
        String::from_utf8(output.stdout).unwrap()
    };
    let (none, all) = (
        "PIN=4711 DB_PASSWORD=[secret]",
        "PIN=[secret] DB_PASSWORD=[secret]",
    );
    assert_eq!(run(&[("SITO_ALWAYS", "list.txt")]), all);
    assert_eq!(run(&[("SITO_ALWAYS_SECRET_FILE", "list.txt")]), all);
    assert_eq!(
        run(&[("SITO_NAMES", "off")]),
        "PIN=4711 DB_PASSWORD=kitten-7"
    );
    assert_eq!(run(&[("SITO_WEIGHTS", "broken.bin")]), "");
    // The new name counts, even if it's empty. The action relies on that for pull requests.
    for (old, value, new) in [
        ("SITO_ALWAYS", "list.txt", "SITO_ALWAYS_SECRET_FILE"),
        ("SITO_NAMES", "off", "SITO_BUILT_IN_SECRET_NAMES"),
        ("SITO_WEIGHTS", "broken.bin", "SITO_LEARNED_WEIGHTS_FILE"),
    ] {
        assert_eq!(run(&[(old, value), (new, "")]), none, "{old}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_broken_list_stops_a_scan_but_not_masking() {
    // Somebody took it for a list of secrets.
    let list = "PIN =\nhunter2\n";
    let output = with_list("broken", list, &[], "PIN=4711");
    assert_eq!(text(&output.stdout), "PIN=[secret]");
    let why = text(&output.stderr);
    assert!(why.contains("always.txt: line 2 makes no sense"), "{why}");
    let output = with_list("strict", list, &["scan"], "");
    assert_eq!(output.status.code(), Some(2));
    assert!(!text(&output.stderr).contains("hunter2"));
}

#[test]
fn nonsense_is_an_error() {
    assert_eq!(sito(&["hook"], "hello").status.code(), Some(1));
    assert_eq!(sito(&["scna"], "").status.code(), Some(1));
}

/// Runs a command the way Claude Code would after the hook has changed it, but with `name` as the
/// shell. Returns its output, and the exit code and folder after it.
fn wrapped(name: &str, command: &str) -> Option<String> {
    let shell = |script: &str| {
        let shell = Command::new(name).args(["-c", script]).output();
        Some(text(&shell.ok()?.stdout).to_owned())
    };
    shell("true")?;
    let json = command
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    let input = format!(
        r#"{{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{{"command":"{json}","timeout":5}}}}"#
    );
    let output = sito(&["hook"], &input);
    let answer = text(&output.stdout);
    assert!(answer.contains(r#"","timeout":5}"#), "{answer}");
    let command = answer
        .split_once(r#""command":""#)
        .unwrap()
        .1
        .rsplit_once(r#"","timeout"#);
    let command = command
        .unwrap()
        .0
        .replace("\\n", "\n")
        .replace("\\\"", "\"")
        .replace("\\\\", "\\");
    shell(&format!("{command}\necho \"exit $? in $PWD\""))
}

#[test]
fn a_command_that_fails_keeps_its_exit_code_but_not_its_secrets() {
    for shell in ["bash", "zsh"] {
        // Not everybody has both.
        let Some(output) = wrapped(
            shell,
            "cd /\necho \"API_KEY=9fKq2LxT7vRb0WmZ3nYc\" >&2 # hm\nfalse",
        ) else {
            continue;
        };
        let lines: Vec<_> = output.lines().collect();
        assert!(
            lines.contains(&format!("API_KEY={KEY}").as_str()),
            "{shell}: {output}"
        );
        assert!(lines.contains(&"exit 1 in /"), "{shell}: {output}");
        assert!(
            !output.contains("9fKq2LxT7vRb0WmZ3nYc"),
            "{shell}: {output}"
        );
    }
}

#[test]
fn commands_are_wrapped_once_and_other_tools_are_left_alone() {
    let input =
        r#"{"hook_event_name":"PreToolUse","tool_name":"Read","tool_input":{"file_path":"a"}}"#;
    assert_eq!(text(&sito(&["hook"], input).stdout), "");
    let input =
        r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"ls"}}"#;
    let output = sito(&["hook"], input);
    let changed = text(&output.stdout)
        .split_once(r#""updatedInput":"#)
        .unwrap()
        .1;
    let changed = changed.trim_end().strip_suffix("}}").unwrap();
    let again =
        format!(r#"{{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{changed}}}"#);
    assert_eq!(text(&sito(&["hook"], &again).stdout), "");
}

#[test]
fn only_staged_lines_count_before_a_commit() {
    let folder = std::env::temp_dir().join(format!("sito-git-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let run = |program: &str, arguments: &[&str]| {
        let output = Command::new(program)
            .args(arguments)
            .current_dir(&folder)
            .output();
        output.unwrap()
    };
    let git = |arguments: &[&str]| assert!(run("git", arguments).status.success());
    git(&["init", "-q"]);
    std::fs::write(folder.join("a.env"), "MODE=dev\n").unwrap();
    git(&["add", "."]);
    let scan = || run(env!("CARGO_BIN_EXE_sito"), &["scan", "--staged"]);
    assert_eq!(scan().status.code(), Some(0));

    let line = "API_KEY=9fKq2LxT7vRb0WmZ3nYc";
    std::fs::write(
        folder.join("a.env"),
        format!("MODE=dev\n{line} # sito:allow\n{line}\n"),
    )
    .unwrap();
    assert_eq!(scan().status.code(), Some(0));
    git(&["add", "."]);
    let output = scan();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(text(&output.stdout), "a.env:3: 9fKq… (20 characters)\n");
}

#[test]
fn a_scan_can_start_at_a_commit_and_mark_lines_on_github() {
    let folder = std::env::temp_dir().join(format!("sito-since-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("fixtures")).unwrap();
    let run = |program: &str, arguments: &[&str]| {
        let output = Command::new(program)
            .args(arguments)
            .current_dir(&folder)
            .output();
        output.unwrap()
    };
    let commit = || {
        assert!(run("git", &["add", "."]).status.success());
        let who = ["-c", "user.name=a", "-c", "user.email=a@b"];
        let commit = [&who[..], &["commit", "-qm", "x"]].concat();
        assert!(run("git", &commit).status.success());
    };
    assert!(run("git", &["init", "-q"]).status.success());
    let line = "API_KEY=9fKq2LxT7vRb0WmZ3nYc\n";
    std::fs::write(folder.join("old.env"), line).unwrap();
    commit();
    std::fs::write(folder.join("new.env"), format!("A=1\n{line}")).unwrap();
    std::fs::write(folder.join("fixtures/b.env"), line).unwrap();
    commit();
    let scan = |arguments: &[&str]| {
        let output = run(env!("CARGO_BIN_EXE_sito"), &[&["scan"], arguments].concat());
        (output.status.code(), text(&output.stdout).to_owned())
    };
    let (code, list) = scan(&["--since", "HEAD~1", "--skip", "fixtures", "--github"]);
    let (missing, _) = scan(&["--since", "nothing"]);
    let (outside, _) = scan(&["no-such-folder"]);
    let (everything, all) = scan(&[]);
    std::fs::remove_dir_all(&folder).unwrap();

    assert_eq!(code, Some(1));
    let lines: Vec<_> = list.lines().collect();
    assert_eq!(lines.len(), 2, "{list}");
    assert_eq!(lines[0], "Found in new.env:2: 9fKq… (20 characters)");
    assert!(
        lines[1].starts_with("::error file=new.env,line=2,title="),
        "{list}"
    );
    assert_eq!((missing, outside), (Some(2), Some(2)));
    assert_eq!((everything, all.lines().count()), (Some(1), 3), "{all}");
}
