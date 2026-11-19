//! Fallback for the Stop excerpt: last assistant text in the session JSONL (design: transcript).

use serde_json::Value;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// How much of the end of the transcript is read.
const WINDOW: u64 = 256 * 1024;

/// Text of the last `assistant` message that has text, reading only the last
/// 256 KiB and walking lines backwards. Invalid lines are skipped.
pub fn last_assistant_text(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(WINDOW)))
        .ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    // A cut first line or a split UTF-8 char only spoils a line that fails to parse.
    String::from_utf8_lossy(&bytes)
        .lines()
        .rev()
        .find_map(assistant_text)
}

fn assistant_text(line: &str) -> Option<String> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v.get("type")?.as_str()? != "assistant" {
        return None;
    }
    let text = match v.get("message")?.get("content")? {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    };
    (!text.trim().is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn write_temp(tag: &str, content: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("sentinel-transcript-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.jsonl");
        std::fs::write(&path, content).unwrap();
        path
    }

    fn assistant(text: &str) -> String {
        serde_json::json!({
            "type": "assistant",
            "message": { "role": "assistant", "content": [{ "type": "text", "text": text }] }
        })
        .to_string()
    }

    fn user(text: &str) -> String {
        serde_json::json!({
            "type": "user",
            "message": { "role": "user", "content": text }
        })
        .to_string()
    }

    #[test]
    fn last_assistant_text_reads_last_text_message() {
        let content = [
            user("primeiro"),
            assistant("resposta antiga"),
            user("segundo"),
            assistant("resposta final"),
            user("tool result"),
        ]
        .join("\n");
        let path = write_temp("last", &content);
        assert_eq!(
            last_assistant_text(&path).as_deref(),
            Some("resposta final")
        );
    }

    #[test]
    fn last_assistant_text_skips_tool_only_and_invalid_lines() {
        let tool_only = serde_json::json!({
            "type": "assistant",
            "message": { "role": "assistant", "content": [
                { "type": "tool_use", "id": "t1", "name": "Bash", "input": { "command": "ls" } }
            ]}
        })
        .to_string();
        let mixed = serde_json::json!({
            "type": "assistant",
            "message": { "role": "assistant", "content": [
                { "type": "text", "text": "Vou rodar" },
                { "type": "tool_use", "id": "t0", "name": "Bash", "input": {} },
                { "type": "text", "text": "os testes" }
            ]}
        })
        .to_string();
        let content = [
            mixed,
            tool_only,
            "{not json".to_string(),
            assistant("   "),
            String::new(),
        ]
        .join("\n");
        let path = write_temp("skips", &content);
        assert_eq!(
            last_assistant_text(&path).as_deref(),
            Some("Vou rodar\nos testes")
        );

        let none = write_temp("only-tools", &[user("oi"), "garbage".into()].join("\n"));
        assert_eq!(last_assistant_text(&none), None);
    }

    #[test]
    fn last_assistant_text_none_for_missing_file() {
        let path = std::env::temp_dir().join("sentinel-transcript-does-not-exist.jsonl");
        assert_eq!(last_assistant_text(&path), None);
    }

    #[test]
    fn last_assistant_text_reads_only_last_256_kib() {
        // The only assistant message lies before the 256 KiB window.
        let filler = user(&"z".repeat(1000));
        let mut lines = vec![assistant("fora da janela")];
        lines.extend(std::iter::repeat_n(filler, 300));
        let path = write_temp("window", &lines.join("\n"));
        assert!(std::fs::metadata(&path).unwrap().len() > WINDOW);
        assert_eq!(last_assistant_text(&path), None);

        // A message at the end of a large file is found.
        lines.push(assistant("dentro da janela"));
        let path = write_temp("window-end", &lines.join("\n"));
        assert_eq!(
            last_assistant_text(&path).as_deref(),
            Some("dentro da janela")
        );
    }
}
