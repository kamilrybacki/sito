//! Speaks the hook format of Claude Code: JSON goes in, JSON comes out.
//!
//! `PostToolUse` gets the output of a tool before the model does and may replace it.
//! `UserPromptSubmit` gets what somebody typed and may stop it.

use crate::clean::Cleaner;

#[derive(Debug, PartialEq)]
pub enum Answer {
    /// Nothing to do.
    Fine,
    /// JSON to print.
    Replace(String),
    /// The reason not to send a prompt. Exit with 2.
    Stop(String),
}

pub fn answer(input: &str, cleaner: &mut Cleaner) -> Result<Answer, String> {
    let event =
        field(input, "hook_event_name").ok_or("there is no `hook_event_name` in the input")?;
    match event.trim_matches('"') {
        "PostToolUse" => {
            let output = field(input, "tool_response").ok_or("there is no `tool_response`")?;
            let cleaned = cleaner.clean(output, true);
            if cleaner.replaced == 0 {
                return Ok(Answer::Fine);
            }
            Ok(Answer::Replace(format!(
                "{{\"hookSpecificOutput\":{{\"hookEventName\":\"PostToolUse\",\
                 \"updatedToolOutput\":{cleaned},\"additionalContext\":\"sito replaced {} with \
                 placeholders like [secret-1]. Don't try to read them another way.\"}}}}",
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
            "`{other}` isn't supported, use PostToolUse or UserPromptSubmit"
        )),
    }
}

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
