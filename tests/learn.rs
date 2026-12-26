//! Teaches the program in a folder of its own. All secrets are made up.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;

/// Nothing gives away that this is a key, so the network needs to be told.
const MISSED: &str = "door code = kx93mfhq20vbz71p";
const SIMILAR: &str = "gate code = r8t2wqzn51xhc64b";
/// Names that look like keys, but not exactly.
const HARMLESS: [&str; 3] = [
    "fn from(key: PrivatePkcs8KeyDer",
    "let key = RsaPkcs1KeyParserV2",
    "let secret: SecP256r1MLKEM768Secret",
];
/// Test vectors, which nobody can tell from keys.
const VECTORS: [&str; 3] = [
    "//   KEY: 5a19f3173586b4c42f8412f4d5a786531b3231753e9e00998aec12fda8df10e4",
    "//   KEY: \"2993a340b9b3c589c7481df3f4183aa2\"",
    "//   KEY: \"3fd8d7efd88503f78b8ed1c8e9ba2fd6\"",
];
const KEY: &str = "API_KEY=9fKq2LxT7vRb0WmZ3nYc";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("sito-{name}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }

    fn sito(&self, arguments: &[&str], variables: &[(&str, &str)], input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_sito"))
            .args(arguments)
            .envs(variables.iter().copied())
            .env("NO_PROXY", "127.0.0.1")
            .current_dir(&self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // It doesn't read stdin if something is wrong with the weights.
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        child.wait_with_output().unwrap()
    }

    fn scan(&self) -> Option<i32> {
        self.sito(&["scan"], &[], "").status.code()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn it_learns_from_comments() {
    let folder = Folder::new("comments");
    folder.write("a.rs", &HARMLESS.join("\n"));
    assert_eq!(folder.scan(), Some(1));
    folder.write(
        "a.rs",
        &HARMLESS.map(|line| format!("{line} sito:allow")).join("\n"),
    );
    let output = folder.sito(&["learn"], &[], "");
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(text(&output.stdout).contains("New weights get 3 of 3 right"));

    // From now on it works without the comments, and real keys are still found.
    folder.write("a.rs", &HARMLESS.join("\n"));
    assert_eq!(folder.scan(), Some(0));
    folder.write("b.env", KEY);
    assert_eq!(folder.scan(), Some(1));

    let labels = folder.read(".sito/labels.csv");
    assert!(labels.contains("\nno,comment,a.rs:1,"));
    for line in HARMLESS {
        let string = line.rsplit(' ').next().unwrap();
        assert!(!labels.contains(&string[..8]));
    }

    // There's nothing new, so nothing changes.
    let weights = fs::read(folder.0.join(".sito/weights.bin")).unwrap();
    let output = folder.sito(&["learn"], &[], "");
    assert!(text(&output.stdout).contains("gets all of them right"));
    assert_eq!(
        fs::read(folder.0.join(".sito/weights.bin")).unwrap(),
        weights
    );
    assert_eq!(folder.read(".sito/labels.csv"), labels);
}

/// Weights change nothing about what is found by its name, so it must not look as if they did.
#[test]
fn it_says_when_a_comment_has_to_stay() {
    let folder = Folder::new("named");
    folder.write(
        "a.rs",
        &format!(
            "{} sito:allow\nlet password = \"sunrise77\"; // sito:allow",
            HARMLESS[1]
        ),
    );
    let report = folder.sito(&["learn"], &[], "").stdout;
    let expected = "1 string stands behind a name for secrets, where the network isn't asked. Keep the comments";
    assert!(text(&report).contains(expected), "{}", text(&report));
    let output = folder.sito(&["learn", "--harmless"], &[], "password: sunrise77");
    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("Put `sito:allow`"));
}

#[test]
fn it_doesnt_learn_to_overlook_keys() {
    let folder = Folder::new("vectors");
    // Real ones that look the same.
    folder.write(
        "b.env",
        "password: \"9a0364b9e99bb480dd25e1f0284c8555\"\nAPI_KEY=1121cfccd5913f0a63fec40a6ffd44ea",
    );
    let vectors = VECTORS.map(|line| format!("{line} sito:allow"));
    let names = HARMLESS.map(|line| format!("{line} sito:allow"));
    folder.write("a.rs", &[vectors, names].concat().join("\n"));
    let output = folder.sito(&["learn"], &[], "");
    assert!(output.status.success(), "{}", text(&output.stderr));
    let report = text(&output.stdout);
    assert!(
        report.contains("3 of them can't be told from a random key"),
        "{report}"
    );
    assert!(report.contains("  a.rs:1\n"), "{report}");
    // The others are learned all the same.
    assert!(report.contains("New weights get 3 of 3 right"), "{report}");
    let output = folder.sito(&["scan"], &[], "");
    assert!(
        text(&output.stderr).contains("2 secrets found"),
        "{}",
        text(&output.stdout)
    );
}

#[test]
fn weights_that_overlook_keys_are_replaced() {
    let folder = Folder::new("blind");
    folder.write("b.env", "API_KEY=1121cfccd5913f0a63fec40a6ffd44ea");
    let names = HARMLESS.map(|line| format!("{line} sito:allow"));
    folder.write("a.rs", &names.join("\n"));
    // Learned by version 1.1.1 from ten test vectors. They pass all cases and keep both laws.
    fs::create_dir_all(folder.0.join(".sito")).unwrap();
    let blind = include_bytes!("blind.bin");
    fs::write(folder.0.join(".sito/weights.bin"), blind).unwrap();
    let output = folder.sito(&["scan"], &[], "");
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("no weights that this version can use"));

    let output = folder.sito(&["learn"], &[], "");
    assert!(text(&output.stdout).contains("overlook real keys"));
    let output = folder.sito(&["scan"], &[], "");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(text(&output.stderr), "1 secret found\n");
}

#[test]
fn it_learns_from_people() {
    let folder = Folder::new("people");
    folder.write("a.txt", SIMILAR);
    assert_eq!(folder.scan(), Some(0));
    let output = folder.sito(&["learn", "--secret"], &[], MISSED);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(folder.scan(), Some(1));

    // Masking only uses weights that somebody named. A cloned folder could bring bad ones.
    let output = folder.sito(&[], &[], SIMILAR);
    assert_eq!(text(&output.stdout), SIMILAR);
    let output = folder.sito(
        &[],
        &[("SITO_LEARNED_WEIGHTS_FILE", ".sito/weights.bin")],
        SIMILAR,
    );
    assert!(text(&output.stdout).starts_with("gate code = [secret-"));
    // A name does no harm, so it counts right away.
    let output = folder.sito(&[], &[], MISSED);
    assert!(text(&output.stdout).starts_with("door code = [secret-"));
    // Empty stands for the weights in the program.
    let output = folder.sito(&["scan"], &[("SITO_LEARNED_WEIGHTS_FILE", "")], "");
    assert_eq!(output.status.code(), Some(0));

    let output = folder.sito(&["learn", "--secret"], &[], "hunter2");
    assert!(text(&output.stderr).contains("nothing to learn from"));
}

#[test]
fn it_remembers_the_names_of_what_it_cant_learn() {
    let folder = Folder::new("names");
    let marked = format!(
        "DOOR_CODE=4711 # sito:secret\n{MISSED} # sito:secret\nhunter2 # sito:secret\nroom=4711\n"
    );
    folder.write("a.env", &marked);
    let vectors =
        "- name: SAFE_CODE\n  value: \"1234\" # sito:secret\n- name: MODE\n  value: \"dev7\"";
    folder.write("b.yaml", vectors);
    folder.write(
        "c.js",
        "const doorCode = \"0815\";\nopen(process.env.DOOR_CODE);",
    );
    // A comment counts right away.
    let output = folder.sito(&["scan"], &[], "");
    assert!(text(&output.stderr).contains("4 secrets found"));
    let list = text(&output.stdout);
    assert!(list.contains("a.env:1: 4… (4 characters)"), "{list}");

    let output = folder.sito(&["learn"], &[], "");
    let report = text(&output.stdout);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(
        report.contains("1 new string from `sito:secret` comments"),
        "{report}"
    );
    assert!(
        report.contains("now on:\n  DOOR_CODE\n  SAFE_CODE\n"),
        "{report}"
    );
    assert!(report.contains("1 other place:\n  c.js:1\n"), "{report}");
    assert!(report.contains("  a.env:3: this needs a name"), "{report}");
    let list = folder.read(".sito/always.txt");
    assert!(list.ends_with("\nDOOR_CODE =\nSAFE_CODE =\n"), "{list}");
    for file in [&list, &folder.read(".sito/labels.csv"), report] {
        for secret in ["4711", "kx93", "hunter2", "1234", "0815"] {
            assert!(!file.contains(secret), "{file}");
        }
    }

    // From now on it works without the comments.
    folder.write("a.env", &marked.replace(" # sito:secret", ""));
    folder.write("b.yaml", &vectors.replace(" # sito:secret", ""));
    let output = folder.sito(&["scan"], &[], "");
    assert!(
        text(&output.stderr).contains("4 secrets found"),
        "{}",
        text(&output.stdout)
    );
    assert!(!text(&output.stdout).contains("a.env:3"));
    // A name in the list isn't written down twice.
    let output = folder.sito(&["learn", "--secret"], &[], "door-code: 4712");
    assert!(output.status.success());
    assert_eq!(folder.read(".sito/always.txt"), list);
}

#[test]
fn names_that_say_nothing_are_not_remembered() {
    let folder = Folder::new("nothing");
    for (line, why) in [
        ("value: 4711", "`value` can stand in front of anything"),
        (
            "{\"user\": \"bob\", \"pin\": \"4711\"}",
            "is it `user` or `pin`?",
        ),
        ("door code = swordfish", "only masking finds `code`"),
    ] {
        let output = folder.sito(&["learn", "--secret"], &[], line);
        let report = text(&output.stdout);
        assert!(report.contains(why), "{report}");
        assert!(
            !report.contains("bob") && !report.contains("swordfish"),
            "{report}"
        );
    }
    assert!(!folder.read(".sito/always.txt").contains("value ="));
}

#[test]
fn nobody_can_teach_it_to_look_away() {
    let folder = Folder::new("poison");
    // Hundreds of keys that are said to be harmless.
    let mut keys = String::new();
    let mut state = 7_u64;
    for _ in 0..300 {
        keys += "API_KEY=";
        for _ in 0..32 {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let letters = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
            keys.push(letters[(state >> 33) as usize % letters.len()].into());
        }
        keys += "\n";
    }
    let output = folder.sito(&["learn", "--harmless"], &[], &keys);
    assert!(output.status.success(), "{}", text(&output.stderr));
    folder.write("b.env", KEY);
    assert_eq!(folder.scan(), Some(1), "{}", text(&output.stdout));

    // Without weights that can be trusted, a scan must not look as if all is well.
    folder.write(".sito/weights.bin", "SITO-W01 and then nonsense");
    assert_eq!(folder.scan(), Some(2));
    // Weights that are only for other versions are no reason to stop.
    folder.write(".sito/weights.bin", "SITO-W01");
    assert_eq!(folder.scan(), Some(1));
}

/// Answers one request like a language model that thinks everything is harmless. Returns the address and,
/// later on, the request.
fn model() -> (String, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let request = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        let (mut head, mut length) = (String::new(), 0);
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line.trim().is_empty() {
                break;
            }
            if let Some(value) = line.to_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse().unwrap();
            }
            head += &line;
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let answers: Vec<_> = (1..=20)
            .map(|id| format!(r#"{{\"id\": {id}, \"secret\": false}}"#))
            .collect();
        let reply = format!(
            r#"{{"choices":[{{"message":{{"content":"Here: {{\"answers\": [{}]}}"}}}}]}}"#,
            answers.join(", ")
        );
        let length = reply.len();
        let head_of_reply =
            format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
        let mut stream = reader.into_inner();
        stream
            .write_all((head_of_reply + &reply).as_bytes())
            .unwrap();
        head + std::str::from_utf8(&body).unwrap()
    });
    (address, request)
}

#[test]
fn a_judge_never_sees_the_secrets() {
    let folder = Folder::new("judge");
    let unclear = VECTORS.join("\n");
    folder.write(
        "a.rs",
        &format!("{unclear}\nlet x = \"\\\\ \\\" zażółć\"; // {KEY}\n"),
    );
    let (address, request) = model();
    let judge = [
        ("SITO_JUDGE_URL", address.as_str()),
        ("SITO_JUDGE_MODEL", "some-model"),
        ("SITO_JUDGE_API_KEY", "sk-made-up"),
    ];
    let output = folder.sito(&["learn"], &judge, "");
    assert!(output.status.success(), "{}", text(&output.stderr));

    let request = request.join().unwrap();
    assert!(request.starts_with("POST /v1/chat/completions"));
    assert!(request.contains("Bearer sk-made-up"));
    assert!(request.contains("//   KEY: <<"), "{request}");
    for line in VECTORS.iter().chain([&KEY]) {
        let string = line.rsplit([' ', '=']).next().unwrap();
        assert!(!request.contains(string), "{request}");
        // Nor a good part of it.
        assert!(!request.contains(&string[..10]), "{request}");
    }
    assert!(folder.read(".sito/labels.csv").contains("\nno,judge,a.rs:"));

    // If it can't be reached, that's an error and not silence.
    fs::remove_dir_all(folder.0.join(".sito")).unwrap();
    let nobody = [("SITO_JUDGE_URL", "http://127.0.0.1:9"), judge[1]];
    let output = folder.sito(&["learn"], &nobody, "");
    assert!(text(&output.stderr).contains("can't be reached"));
    assert!(!output.status.success());
}
