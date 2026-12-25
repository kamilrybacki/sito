//! Speaks the hook format of Claude Code: JSON goes in, JSON comes out.
//!
//! `PostToolUse` gets the output of a tool before the model does and may replace it, but only if the
//! tool succeeded. `PreToolUse` closes that gap for commands: it changes them so that their output goes
//! through `sito` whatever happens.
//! `UserPromptSubmit` gets what somebody typed and may stop it.

use crate::clean::Cleaner;

/// Put around a command, as they stand in JSON. The braces keep it in the same shell, so `cd` still
/// works, and the exit code stays the same. Bash has to be told to wait for the last output.
fn wrap(command: &str, sito: &str) -> String {
    let sito = sito
        .replace('\'', "'\\''")
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    format!(
        "{{ {command}\\n}} > >('{sito}') 2>&1; {MARK}; \
         [ -z \\\"$BASH_VERSION\\\" ] || wait $!; (exit $sito_exit)"
    )
}

/// Tells a changed command from others.
const MARK: &str = "sito_exit=$?";

/// What Claude Code should do now.
#[derive(Debug, PartialEq)]
pub enum Answer {
    /// Nothing to do.
    Fine,
    /// JSON to print.
    Replace(String),
    /// The reason not to send a prompt. Exit with 2.
    Stop(String),
}

/// Answers one call of a hook. `input` is the JSON that Claude Code has sent.
pub fn answer(input: &str, cleaner: &mut Cleaner) -> Result<Answer, String> {
    let event =
        field(input, "hook_event_name").ok_or("there is no `hook_event_name` in the input")?;
    match event.trim_matches('"') {
        "PreToolUse" => {
            let tool = field(input, "tool_name").unwrap_or_default();
            let input = field(input, "tool_input").ok_or("there is no `tool_input`")?;
            let command = field(input, "command").filter(|_| tool == "\"Bash\"");
            let Some(command) = command.and_then(|c| c.strip_prefix('"')?.strip_suffix('"')) else {
                return Ok(Answer::Fine);
            };
            if command.contains(MARK) {
                return Ok(Answer::Fine);
            }
            // Only the command changes. No permission is given, so Claude Code asks as usual.
            let program = std::env::current_exe().map_err(|error| error.to_string())?;
            let wrapped = wrap(command, &program.to_string_lossy());
            let start = command.as_ptr() as usize - input.as_ptr() as usize;
            Ok(Answer::Replace(format!(
                "{{\"hookSpecificOutput\":{{\"hookEventName\":\"PreToolUse\",\
                 \"updatedInput\":{}{wrapped}{}}}}}",
                &input[..start],
                &input[start + command.len()..]
            )))
        }
        "PostToolUse" => {
            let output = field(input, "tool_response").ok_or("there is no `tool_response`")?;
            let cleaned = cleaner.clean(output, true);
            if cleaner.replaced == 0 {
                return Ok(Answer::Fine);
            }
            Ok(Answer::Replace(format!(
                "{{\"hookSpecificOutput\":{{\"hookEventName\":\"PostToolUse\",\
                 \"updatedToolOutput\":{cleaned},\"additionalContext\":\"sito replaced {} with \
                 placeholders like [secret-1a2b]. Don't try to read them another way.\"}}}}",
                count(cleaner.different())
            )))
        }
        "UserPromptSubmit" => {
            let prompt = field(input, "prompt").ok_or("there is no `prompt` in the input")?;
            cleaner.clean(prompt, true);
            if cleaner.replaced == 0 {
                return Ok(Answer::Fine);
            }
            Ok(Answer::Stop(format!(
                "sito found {} in your message and didn't send it. Take it out, or put it into a \
                 file or variable and mention only the name.",
                count(cleaner.different())
            )))
        }
        other => Err(format!(
            "`{other}` isn't supported, use PreToolUse, PostToolUse or \
                              UserPromptSubmit"
        )),
    }
}

/// The number with the right word behind it.
pub fn count(secrets: usize) -> String {
    match secrets {
        1 => "1 secret".to_owned(),
        secrets => format!("{secrets} secrets"),
    }
}

/// The value of a field of a JSON object, as it stands there. Only looks at the outermost object.
fn field<'a>(json: &'a str, name: &str) -> Option<&'a str> {
    let bytes = json.as_bytes();
    let mut at = skip_space(bytes, 0);
    if bytes.get(at) != Some(&b'{') {
        return None;
    }
    loop {
        // At `{` or `,` now.
        let key = skip_space(bytes, at + 1);
        let colon = skip_space(bytes, end_of_value(bytes, key)?);
        if bytes.get(colon) != Some(&b':') {
            return None;
        }
        let value = skip_space(bytes, colon + 1);
        let end = end_of_value(bytes, value)?;
        if json[key..colon].trim_end().trim_matches('"') == name {
            return Some(json[value..end].trim_end());
        }
        at = skip_space(bytes, end);
        if bytes.get(at) != Some(&b',') {
            return None;
        }
    }
}

fn skip_space(bytes: &[u8], from: usize) -> usize {
    let space = bytes[from.min(bytes.len())..].iter();
    from + space.take_while(|byte| byte.is_ascii_whitespace()).count()
}

/// Where the value that starts at `from` ends.
fn end_of_value(bytes: &[u8], from: usize) -> Option<usize> {
    let mut depth = 0_usize;
    let mut at = from;
    while let Some(byte) = bytes.get(at) {
        match byte {
            b'"' => {
                at += 1;
                while *bytes.get(at)? != b'"' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' if depth > 0 => depth -= 1,
            // The end of a number, `true`, `false` or `null`.
            b',' | b'}' | b']' if depth == 0 => return Some(at),
            _ if depth == 0 => {
                at += 1;
                continue;
            }
            _ => {}
        }
        at += 1;
        if depth == 0 {
            return Some(at);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_found_whatever_is_around_them() {
        let json = r#" {"a": "say \"b\": 1", "c": {"b": [2, "}"]}, "b" : -3.5, "d": null }"#;
        assert_eq!(field(json, "a"), Some(r#""say \"b\": 1""#));
        assert_eq!(field(json, "c"), Some(r#"{"b": [2, "}"]}"#));
        assert_eq!(field(json, "b"), Some("-3.5"));
        assert_eq!(field(json, "d"), Some("null"));
        assert_eq!(field(json, "e"), None);
    }

    #[test]
    fn broken_input_is_no_reason_to_panic() {
        for json in [
            "",
            "{",
            "[1]",
            "{\"a\"",
            "{\"a\":\"\\",
            "{\"a\": 1",
            "nonsense",
            "{\"a\" 1}",
        ] {
            assert_eq!(field(json, "b"), None, "{json}");
        }
    }
}
