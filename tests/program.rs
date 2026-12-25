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
    let expected = "\
commit 3f786850e387550fdab836ed7e6dc881de23001b
API_KEY=[secret-1]
retry with API_KEY=[secret-1], zażółć
password: \"[secret-2]\"
[secret-3]
done";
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
    let cleaned = r#""updatedToolOutput":{"stdout":"MODE=dev\nAPI_KEY=[secret-1]\nport=80","stderr":"","interrupted":false,"isImage":false}"#;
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

#[test]
fn nonsense_is_an_error() {
    assert_eq!(sito(&["hook"], "hello").status.code(), Some(1));
    assert_eq!(sito(&["scna"], "").status.code(), Some(1));
}
