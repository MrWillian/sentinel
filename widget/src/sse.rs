//! Server-sent events from `GET /v1/stream` (WID-25, WID-54).

/// Incremental SSE parser. A line that arrives split across two `feed` calls
/// is held until the newline shows up. Comment lines (`: ping`) are ignored.
#[derive(Debug, Default)]
pub struct Parser {
    buf: String,
    event: String,
    data: Vec<String>,
    saw_data: bool,
}

impl Parser {
    pub fn new() -> Parser {
        Parser::default()
    }

    /// Returns every event completed by `chunk`, as `(event name, data)`.
    pub fn feed(&mut self, chunk: &str) -> Vec<(String, String)> {
        self.buf.push_str(chunk);
        let mut out = Vec::new();
        while let Some((line, rest)) = split_line(&self.buf) {
            self.buf = rest;
            self.take_line(&line, &mut out);
        }
        out
    }

    fn take_line(&mut self, line: &str, out: &mut Vec<(String, String)>) {
        if line.is_empty() {
            if self.saw_data {
                let name = if self.event.is_empty() {
                    "message".to_string()
                } else {
                    std::mem::take(&mut self.event)
                };
                out.push((name, self.data.join("\n")));
            } else {
                self.event.clear();
            }
            self.data.clear();
            self.saw_data = false;
            return;
        }
        if line.starts_with(':') {
            return;
        }
        let (field, value) = match line.split_once(':') {
            Some((field, value)) => (field, value.strip_prefix(' ').unwrap_or(value)),
            None => (line, ""),
        };
        match field {
            "event" => self.event = value.to_string(),
            "data" => {
                self.data.push(value.to_string());
                self.saw_data = true;
            }
            _ => {}
        }
    }
}

/// Splits on `\n`, `\r\n` or a bare `\r`. `None` while the line is still open.
fn split_line(buf: &str) -> Option<(String, String)> {
    let bytes = buf.as_bytes();
    let pos = bytes.iter().position(|b| *b == b'\n' || *b == b'\r')?;
    let (line, rest) = buf.split_at(pos);
    let rest = if rest.starts_with("\r\n") {
        &rest[2..]
    } else {
        &rest[1..]
    };
    Some((line.to_string(), rest.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_event() {
        let mut parser = Parser::new();
        let events = parser.feed("event: snapshot\ndata: {\"sessions\":[]}\n\n");
        assert_eq!(
            events,
            vec![("snapshot".to_string(), "{\"sessions\":[]}".to_string())]
        );
    }

    #[test]
    fn multiline_data_is_joined() {
        let mut parser = Parser::new();
        let events = parser.feed("event: request\ndata: {\"a\":1}\ndata: {\"b\":2}\n\n");
        assert_eq!(
            events,
            vec![(
                "request".to_string(),
                "{\"a\":1}\n{\"b\":2}".to_string()
            )]
        );
    }

    #[test]
    fn ping_comment_is_ignored() {
        let mut parser = Parser::new();
        let events = parser.feed(": ping\n\nevent: session\ndata: {\"id\":\"s1\"}\n\n");
        assert_eq!(
            events,
            vec![("session".to_string(), "{\"id\":\"s1\"}".to_string())]
        );
    }

    #[test]
    fn line_split_across_two_feeds() {
        let mut parser = Parser::new();
        assert!(parser.feed("event: snap").is_empty());
        let events = parser.feed("shot\ndata: {}\n\n");
        assert_eq!(events, vec![("snapshot".to_string(), "{}".to_string())]);
    }
}
