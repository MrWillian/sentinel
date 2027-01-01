//! Pure functions that decide what the user sees (design: render).

use crate::agent::Agent;
use crate::protocol::{first_allow_rule, EventBody, NotificationSpec, PermissionBody, Urgency};
use serde_json::Value;

/// Visible-text limit for commands and excerpts (RF-10).
pub const LIMIT: usize = 200;
/// AD-006 split of a cut subject: 120 + "…" + 79 = [`LIMIT`].
const HEAD: usize = 120;
const TAIL: usize = 79;
const _: () = assert!(HEAD + TAIL + 1 == LIMIT);

/// Keeps `s` when it has at most `max` chars; otherwise the first `max - 1` chars + "…".
pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max - 1).collect();
    out.push('…');
    out
}

/// The last `max` chars of `s`.
pub fn tail(s: &str, max: usize) -> String {
    let skip = s.chars().count().saturating_sub(max);
    s.chars().skip(skip).collect()
}

/// One visible unit per character of `s`: `\n`/`\r`/`\t` as two-char sequences,
/// other controls as `\u{xx}`, format/separator/invisible characters as `\u{xxxx}`.
pub fn visible(s: &str) -> Vec<String> {
    s.chars().map(visible_unit).collect()
}

fn visible_unit(c: char) -> String {
    match c {
        '\n' => "\\n".into(),
        '\r' => "\\r".into(),
        '\t' => "\\t".into(),
        c if c.is_control() => format!("\\u{{{:02x}}}", u32::from(c)),
        c if escapes_as_hex4(c) => format!("\\u{{{:04x}}}", u32::from(c)),
        c => c.to_string(),
    }
}

fn escapes_as_hex4(c: char) -> bool {
    let n = u32::from(c);
    in_ranges(n, CF) || in_ranges(n, ZS_EXCEPT_SPACE) || in_ranges(n, OTHER_INVISIBLE)
}

fn in_ranges(n: u32, ranges: &[(u32, u32)]) -> bool {
    ranges.iter().any(|&(lo, hi)| (lo..=hi).contains(&n))
}

/// Cf ranges from Unicode 16.0 `DerivedGeneralCategory.txt`
/// (https://www.unicode.org/Public/16.0.0/ucd/extracted/DerivedGeneralCategory.txt).
const CF: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];

/// Zs ranges from the same Unicode 16.0 file, excluding U+0020 SPACE.
const ZS_EXCEPT_SPACE: &[(u32, u32)] = &[
    (0x00A0, 0x00A0),
    (0x1680, 0x1680),
    (0x2000, 0x200A),
    (0x202F, 0x202F),
    (0x205F, 0x205F),
    (0x3000, 0x3000),
];

/// Zl/Zp (U+2028, U+2029) and the extra invisibles listed in VIS-04.
const OTHER_INVISIBLE: &[(u32, u32)] = &[
    (0x034F, 0x034F),
    (0x115F, 0x1160),
    (0x2028, 0x2029),
    (0x3164, 0x3164),
    (0xFE00, 0xFE0F),
    (0xFFA0, 0xFFA0),
    (0xE0100, 0xE01EF),
];

/// Escapes the markup characters of a notification body so it shows as plain text.
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// What the request is about: `command` for Bash, `file_path` for file tools
/// (Edit/Write only when the new text is a string), `url` only for WebFetch,
/// `pattern` only for Grep and Glob, else the compact JSON of the whole input.
pub fn subject(tool: &str, input: &Value) -> String {
    let field = |k: &str| input.get(k).and_then(Value::as_str).map(str::to_string);
    match tool {
        "Bash" => field("command"),
        "Write" if input.get("content").map(Value::is_string).unwrap_or(false) => {
            field("file_path")
        }
        "Edit"
            if input
                .get("new_string")
                .map(Value::is_string)
                .unwrap_or(false) =>
        {
            field("file_path")
        }
        "Read" => field("file_path"),
        "WebFetch" => field("url"),
        "Grep" | "Glob" => field("pattern"),
        _ => None,
    }
    .unwrap_or_else(|| input.to_string())
}

/// Longest text to read that can still be approved outside the terminal (AD-072).
pub const TERMINAL_ONLY_LIMIT: usize = 4000;

const CUT_NOTICE: &str = "Veja o comando inteiro no widget ou no terminal.";
const TERMINAL_ONLY_LINE: &str = "Para aprovar, responda no terminal.";
const CONTENT_NOT_INFORMED: &str = "Conteúdo não foi informado.";

fn visible_len(s: &str) -> usize {
    visible(s).iter().map(|u| u.chars().count()).sum()
}

fn opencode_resources(body: &PermissionBody) -> Option<Vec<&str>> {
    (body.agent() == Some(Agent::Opencode))
        .then(|| body.input.get("resources").and_then(Value::as_array))
        .flatten()
        .map(|list| list.iter().filter_map(Value::as_str).collect())
}

fn opencode_resources_generic(body: &PermissionBody) -> bool {
    if body.agent() != Some(Agent::Opencode) {
        return false;
    }
    match body.input.get("resources").and_then(Value::as_array) {
        Some(list) => {
            let values: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
            values.is_empty()
                || values
                    .iter()
                    .all(|r| r.trim().is_empty() || r.trim() == "*")
        }
        None => true,
    }
}

fn opencode_metadata(body: &PermissionBody) -> Option<&Value> {
    (body.agent() == Some(Agent::Opencode))
        .then(|| body.input.get("metadata"))
        .flatten()
}

fn opencode_files(body: &PermissionBody) -> Vec<&Value> {
    opencode_metadata(body)
        .and_then(|metadata| metadata.get("files"))
        .and_then(Value::as_array)
        .map(|files| files.iter().collect())
        .unwrap_or_default()
}

fn opencode_is_edit(body: &PermissionBody) -> bool {
    body.agent() == Some(Agent::Opencode) && matches!(body.tool.as_str(), "edit" | "write")
}

enum OpencodeInput {
    Absent,
    Empty,
    Args(String),
}

fn opencode_input(body: &PermissionBody) -> OpencodeInput {
    if body.agent() != Some(Agent::Opencode) {
        return OpencodeInput::Absent;
    }
    let Some(metadata) = opencode_metadata(body) else {
        return OpencodeInput::Absent;
    };
    match metadata.get("input") {
        Some(Value::Object(map)) if map.is_empty() => OpencodeInput::Empty,
        Some(Value::Object(map)) => OpencodeInput::Args(Value::Object(map.clone()).to_string()),
        _ => OpencodeInput::Absent,
    }
}

fn status_without_patch(status: &str) -> bool {
    matches!(status.to_ascii_lowercase().as_str(), "renamed" | "moved")
}

/// The unified diff without its file header (`Index:`, `===`, `---`, `+++`)
/// before the first hunk; content lines after `@@` are never filtered, even
/// when an added or removed line starts with `++` or `--`.
fn opencode_clean_patch(file: &Value) -> String {
    let patch = file.get("patch").and_then(Value::as_str).unwrap_or("");
    let mut in_hunks = false;
    let mut lines = Vec::new();
    for line in patch.lines() {
        if line.starts_with("@@") {
            in_hunks = true;
        }
        if !in_hunks
            && (line.starts_with("Index:")
                || line.starts_with("===")
                || line.starts_with("diff --git ")
                || line.starts_with("--- ")
                || line.starts_with("+++ ")
                || line == "---"
                || line == "+++")
        {
            continue;
        }
        lines.push(line);
    }
    lines.join("\n").trim_end().to_string()
}

fn opencode_edit_paths(body: &PermissionBody) -> String {
    let files = opencode_files(body);
    let mut entries = Vec::new();
    let mut listed = Vec::new();
    for file in &files {
        let Some(path) = file
            .get("file")
            .and_then(Value::as_str)
            .filter(|path| !path.trim().is_empty())
        else {
            continue;
        };
        listed.push(path.to_string());
        let mut details = Vec::new();
        if let Some(status) = file
            .get("status")
            .and_then(Value::as_str)
            .filter(|status| !status.trim().is_empty())
        {
            details.push(status.to_string());
        }
        match (
            file.get("additions").and_then(Value::as_u64),
            file.get("deletions").and_then(Value::as_u64),
        ) {
            (Some(add), Some(del)) => details.push(format!("+{add}/-{del}")),
            (Some(add), None) => details.push(format!("+{add}")),
            (None, Some(del)) => details.push(format!("-{del}")),
            (None, None) => {}
        }
        if details.is_empty() {
            entries.push(path.to_string());
        } else {
            entries.push(format!("{path} ({})", details.join(" ")));
        }
    }
    if let Some(resources) = opencode_resources(body) {
        for resource in resources {
            let resource = resource.trim();
            if resource.is_empty() || resource == "*" || listed.iter().any(|path| path == resource)
            {
                continue;
            }
            entries.push(resource.to_string());
        }
    }
    if entries.is_empty() {
        "(sem arquivos)".to_string()
    } else {
        entries.join(", ")
    }
}

fn opencode_missing_content(body: &PermissionBody) -> bool {
    if !opencode_is_edit(body) {
        return false;
    }
    let files = opencode_files(body);
    if files.is_empty() {
        return true;
    }
    files.iter().any(|file| {
        if !opencode_clean_patch(file).is_empty() {
            return false;
        }
        let status = file.get("status").and_then(Value::as_str).unwrap_or("");
        !status_without_patch(status)
    })
}

/// One block of text shown after the subject: an opencode patch or arguments.
struct Extra {
    label: String,
    text: String,
}

fn extra_texts(body: &PermissionBody) -> Vec<Extra> {
    if body.agent() != Some(Agent::Opencode) {
        return Vec::new();
    }
    if opencode_is_edit(body) {
        return opencode_files(body)
            .into_iter()
            .filter_map(|file| {
                let text = opencode_clean_patch(file);
                if text.is_empty() {
                    return None;
                }
                let path = file
                    .get("file")
                    .and_then(Value::as_str)
                    .unwrap_or("(sem arquivo)");
                let label = format!("Alterações em {}", visible(path).concat());
                Some(Extra { label, text })
            })
            .collect();
    }
    match opencode_input(body) {
        OpencodeInput::Args(text) if !opencode_resources_generic(body) => vec![Extra {
            label: "Argumentos".to_string(),
            text,
        }],
        _ => Vec::new(),
    }
}

/// Claude `Write` and `Edit` keep the excerpt of AD-009 and stay approvable.
fn keeps_own_excerpt(body: &PermissionBody) -> bool {
    body.agent() == Some(Agent::Claude) && matches!(body.tool.as_str(), "Write" | "Edit")
}

/// Whether the text the person has to read (subject plus patches or
/// arguments, in visible characters) is longer than `limit`.
fn reads_more_than(body: &PermissionBody, limit: usize) -> bool {
    if keeps_own_excerpt(body) {
        return false;
    }
    let extras: usize = extra_texts(body).iter().map(|e| visible_len(&e.text)).sum();
    visible_len(&body_subject(body)) + extras > limit
}

fn cut_text(body: &PermissionBody) -> bool {
    reads_more_than(body, LIMIT)
}

fn over_terminal_limit(body: &PermissionBody) -> bool {
    reads_more_than(body, TERMINAL_ONLY_LIMIT)
}

/// Requests whose approval can only be answered in the terminal (AD-072):
/// opencode input absent with generic `resources` (`*` or empty), and any
/// text to read longer than [`TERMINAL_ONLY_LIMIT`] visible characters.
pub fn terminal_only(body: &PermissionBody) -> bool {
    if over_terminal_limit(body) {
        return true;
    }
    body.agent() == Some(Agent::Opencode)
        && !opencode_is_edit(body)
        && matches!(opencode_input(body), OpencodeInput::Absent)
        && opencode_resources_generic(body)
}

/// Whether the request may offer Aprovar/Sempre permitir (AD-072).
pub fn can_approve(body: &PermissionBody) -> bool {
    !terminal_only(body) && !opencode_missing_content(body)
}

/// The `subject` sent to the stream and the session list: only an excerpt when
/// the request can only be approved in the terminal.
pub fn stream_subject(body: &PermissionBody) -> String {
    let subject = body_subject(body);
    if over_terminal_limit(body) {
        truncate(&subject, LIMIT)
    } else {
        subject
    }
}

/// The subject of a request. opencode sends `resources` and, when present, the
/// call metadata: MCP arguments (`metadata.input`) and edit/write patches.
pub fn body_subject(body: &PermissionBody) -> String {
    if body.agent() == Some(Agent::Opencode) {
        if opencode_is_edit(body) {
            return opencode_edit_paths(body);
        }
        match opencode_input(body) {
            OpencodeInput::Empty => return "sem argumentos".to_string(),
            OpencodeInput::Args(arguments) => {
                if opencode_resources_generic(body) {
                    return arguments;
                }
            }
            OpencodeInput::Absent => {}
        }
        if let Some(list) = opencode_resources(body) {
            return list.join(", ");
        }
        if let OpencodeInput::Args(arguments) = opencode_input(body) {
            return arguments;
        }
    }
    subject(&body.tool, &body.input)
}

/// `Novo conteúdo:` line for Write/Edit when the new text is a string.
fn new_content_line(tool: &str, input: &Value) -> Option<String> {
    let key = match tool {
        "Write" => "content",
        "Edit" => "new_string",
        _ => return None,
    };
    match input.get(key) {
        Some(Value::String(s)) if s.is_empty() => Some("Novo conteúdo: (vazio)".into()),
        Some(Value::String(s)) => Some(format!("Novo conteúdo: {}", shown(s, LIMIT))),
        _ => None,
    }
}

pub(crate) fn sandbox_disabled(input: &Value) -> bool {
    match input.get("dangerouslyDisableSandbox") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(_) => true,
    }
}

/// Visible text after escapes: whole when it fits in `max` chars, otherwise
/// the AD-006 split (first `HEAD` chars, "…", last `TAIL`), never split.
pub fn shown(s: &str, max: usize) -> String {
    let units = visible(s);
    let total: usize = units.iter().map(|u| u.chars().count()).sum();
    if total <= max {
        return units.concat();
    }
    format!(
        "{}…{}",
        take_chars(&units, HEAD),
        take_end_chars(&units, TAIL)
    )
}

fn take_chars(units: &[String], max: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    for u in units {
        let c = u.chars().count();
        if n + c > max {
            break;
        }
        out.push_str(u);
        n += c;
    }
    out
}

fn take_end_chars(units: &[String], max: usize) -> String {
    let mut n = 0;
    let mut start = units.len();
    for (i, u) in units.iter().enumerate().rev() {
        let c = u.chars().count();
        if n + c > max {
            break;
        }
        start = i;
        n += c;
    }
    if n == 0 {
        String::new()
    } else {
        units[start..].concat()
    }
}

/// Permission notification: session name, tool and truncated subject; the
/// "Sempre permitir" line and button only when the first allow rule fits
/// in 120 visible characters (SEC-15, SEC-17, SEC-18).
pub fn permission(body: &PermissionBody, display_name: &str) -> NotificationSpec {
    permission_with_label(body, display_name, None)
}

/// Same as `permission`, naming the agent in the title and the body when the
/// daemon sees two or more agents in use (`agent_label` is `Some` then).
pub fn permission_with_label(
    body: &PermissionBody,
    display_name: &str,
    agent_label: Option<&str>,
) -> NotificationSpec {
    let text = permission_text(body);
    let name = visible(display_name).concat();
    let (title, text) = match agent_label {
        Some(label) => (format!("{label} · {name}"), format!("{label}: {text}")),
        None => (name, text),
    };
    NotificationSpec {
        title,
        // Only the notification is markup; `plain_body` is what the widget and
        // the stream show, so an `&amp;` never reaches the screen.
        body: escape(&text),
        actions: permission_actions(body),
        urgency: Urgency::Critical,
        replaces_id: None,
    }
}

/// The permission body without markup escaping: what the widget and the stream
/// show. Text up to [`TERMINAL_ONLY_LIMIT`] stays whole (AD-072), while the
/// notification keeps the cut of AD-006.
pub fn permission_plain(body: &PermissionBody) -> String {
    permission_widget_text(body)
}

/// The longest allow-rule, in visible characters, that the notification offers
/// as "Sempre permitir". The line, the button and the daemon's answer all use
/// this one rule so they can never disagree (SEC-15, SEC-17, SEC-18).
pub const ALWAYS_RULE_LIMIT: usize = 120;

/// The allow rule for "Sempre permitir", when the request may offer it at all.
///
/// `None` for Bash with the sandbox switched off, for requests that may not
/// approve (AD-072), and for a rule longer than [`ALWAYS_RULE_LIMIT`]: the
/// daemon must not accept something the button never showed. The single rule
/// behind the widget text, [`can_always`] and the daemon's answer.
pub fn always_rule(body: &PermissionBody) -> Option<String> {
    if !can_approve(body) {
        return None;
    }
    if body.tool == "Bash" && sandbox_disabled(&body.input) {
        return None;
    }
    let (rule, text) = first_allow_rule(&body.permission_suggestions)?;
    let wildcard = body.agent() == Some(Agent::Opencode)
        && rule["ruleContent"]
            .as_str()
            .is_some_and(|content| content.split(',').any(|part| part.trim() == "*"));
    let vis = if wildcard {
        let tool = rule["toolName"].as_str().unwrap_or(&body.tool);
        if tool.trim().is_empty() {
            return None;
        }
        let scope = match tool {
            "edit" | "write" => format!("{tool} em qualquer arquivo"),
            "shell" => format!("{tool} com qualquer comando"),
            _ => format!("{tool} com quaisquer argumentos"),
        };
        visible(&scope).concat()
    } else {
        visible(&text).concat()
    };
    (vis.chars().count() <= ALWAYS_RULE_LIMIT).then_some(vis)
}

/// The "Sempre permitir" rule the notification can offer: the same rule, except
/// that a cut notification loses the button and the line (AD-072).
fn notification_always_rule(body: &PermissionBody) -> Option<String> {
    if cut_text(body) {
        return None;
    }
    always_rule(body)
}

/// The lines after the subject. `full` shows patches and arguments whole, as
/// the widget does; otherwise each one gets the cut of AD-006.
fn content_lines(body: &PermissionBody, full: bool) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(content) = new_content_line(&body.tool, &body.input) {
        lines.push(content);
    }
    if opencode_missing_content(body) {
        lines.push(CONTENT_NOT_INFORMED.to_string());
    }
    for Extra { label, text } in extra_texts(body) {
        let text = if full {
            visible(&text).concat()
        } else {
            shown(&text, LIMIT)
        };
        lines.push(format!("{label}: {text}"));
    }
    lines
}

/// The widget's lines above the terminal limit: one excerpt for all the patches
/// or arguments, so the size does not grow with the request.
fn excerpt_lines(body: &PermissionBody) -> Vec<String> {
    let mut lines = Vec::new();
    if opencode_missing_content(body) {
        lines.push(CONTENT_NOT_INFORMED.to_string());
    }
    let extras = extra_texts(body);
    if !extras.is_empty() {
        let label = if opencode_is_edit(body) {
            "Alterações"
        } else {
            "Argumentos"
        };
        let joined: Vec<String> = extras.into_iter().map(|e| e.text).collect();
        lines.push(format!("{label}: {}", shown(&joined.join("\n"), LIMIT)));
    }
    lines
}

/// `tool: subject` and the sandbox warning, the first lines of both texts.
fn head_text(body: &PermissionBody, subject: &str) -> String {
    let mut text = format!("{}: {subject}", visible(&body.tool).concat());
    if body.tool == "Bash" && sandbox_disabled(&body.input) {
        text.push_str("\n\u{26a0} fora do sandbox");
    }
    text
}

fn finish_text(
    body: &PermissionBody,
    mut text: String,
    lines: Vec<String>,
    notice: Option<&str>,
    rule: Option<String>,
) -> String {
    for line in lines {
        text.push('\n');
        text.push_str(&line);
    }
    if let Some(notice) = notice {
        text.push('\n');
        text.push_str(notice);
    }
    if !can_approve(body) {
        text.push('\n');
        text.push_str(TERMINAL_ONLY_LINE);
    }
    if let Some(rule) = rule {
        text.push('\n');
        text.push_str("Sempre permitir: ");
        text.push_str(&rule);
    }
    text
}

fn permission_text(body: &PermissionBody) -> String {
    let head = head_text(body, &shown(&body_subject(body), LIMIT));
    // Above the terminal limit the widget has no whole text to point to.
    let notice = (cut_text(body) && !over_terminal_limit(body)).then_some(CUT_NOTICE);
    finish_text(
        body,
        head,
        content_lines(body, false),
        notice,
        notification_always_rule(body),
    )
}

fn permission_widget_text(body: &PermissionBody) -> String {
    let over = over_terminal_limit(body);
    let subject = body_subject(body);
    let subject = if over || keeps_own_excerpt(body) {
        shown(&subject, LIMIT)
    } else {
        visible(&subject).concat()
    };
    let lines = if over {
        excerpt_lines(body)
    } else {
        content_lines(body, true)
    };
    finish_text(
        body,
        head_text(body, &subject),
        lines,
        None,
        always_rule(body),
    )
}

fn permission_actions(body: &PermissionBody) -> Vec<(String, String)> {
    let no_approval = cut_text(body) || !can_approve(body);
    let mut actions = Vec::new();
    if !no_approval {
        actions.push(action("approve", "Aprovar"));
    }
    actions.push(action("deny", "Negar"));
    if !no_approval && notification_always_rule(body).is_some() {
        actions.push(action("always", "Sempre permitir"));
    }
    actions
}

/// `true` only when the notification offered "Sempre permitir" (WID-12), by the
/// same rule as the line and the button.
pub(crate) fn can_always(body: &PermissionBody) -> bool {
    always_rule(body).is_some()
}

/// `Notification` types that tell the user a session waits for them (RF-12).
pub const WAITING_TYPES: [&str; 4] = [
    "idle_prompt",
    "elicitation_dialog",
    "elicitation_url_dialog",
    "agent_needs_input",
];

/// The final reply an Orca session sends to stay silent (AD-047).
const NO_REPLY: &str = "NO_REPLY";

/// Each run of spaces, line breaks and tabs becomes one space; none at the ends.
/// Other whitespace stays, to be escaped by [`visible`].
fn one_line(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if !matches!(c, ' ' | '\n' | '\r' | '\t') {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim_matches(' ').to_string()
}

/// The final reply of a `Stop`: its own message, else the transcript text.
/// For a `StopFailure` it is the API error text Claude puts in the same field.
fn stop_text<'a>(event: &'a EventBody, transcript_fallback: Option<&'a str>) -> Option<&'a str> {
    let non_blank = |s: &&str| !s.trim().is_empty();
    event
        .last_assistant_message
        .as_deref()
        .filter(non_blank)
        .or(transcript_fallback.filter(non_blank))
}

/// `true` for a `Stop` whose final reply is exactly [`NO_REPLY`] (AD-047).
pub fn is_no_reply(event: &EventBody, transcript_fallback: Option<&str>) -> bool {
    event.hook_event == "Stop"
        && stop_text(event, transcript_fallback).is_some_and(|text| text.trim() == NO_REPLY)
}

const END_WITHOUT_TEXT: &str = "Turno encerrado.";

/// Text of a `Stop`, `StopFailure` or waiting `Notification`, passed through
/// `prepare`, before any escape. `Stop`/`StopFailure` then keep the last
/// [`LIMIT`] characters. `None` for every other event and for a `Stop` whose
/// reply is [`NO_REPLY`].
fn excerpt(
    event: &EventBody,
    transcript_fallback: Option<&str>,
    prepare: fn(&str) -> String,
) -> Option<String> {
    match event.hook_event.as_str() {
        "Stop" | "StopFailure" => match stop_text(event, transcript_fallback) {
            Some(text) if text.trim() == NO_REPLY => None,
            Some(text) => Some(tail(&prepare(text), LIMIT)),
            // Claude keeps its legacy line for `Stop`; a `StopFailure` without
            // the error text has no snippet, only the `Terminou` notification.
            None if event.hook_event == "Stop" && event.agent() == Some(Agent::Claude) => {
                Some(END_WITHOUT_TEXT.to_string())
            }
            None => None,
        },
        "Notification"
            if WAITING_TYPES.contains(&event.notification_type.as_deref().unwrap_or("")) =>
        {
            let message = event.message.as_deref().unwrap_or_default();
            if message.trim().is_empty() && event.agent() != Some(Agent::Claude) {
                None
            } else {
                Some(prepare(message))
            }
        }
        _ => None,
    }
}

/// Session snippet for `Stop`, `StopFailure` and the waiting `Notification`
/// types. `None` for every other event and for a `NO_REPLY` reply. Spaces, line
/// breaks and tabs collapse before the cut (AD-047); the other AD-006 escapes
/// apply. Markup escape stays on the status notification body.
pub fn snippet(event: &EventBody, transcript_fallback: Option<&str>) -> Option<String> {
    excerpt(event, transcript_fallback, one_line).map(|text| visible(&text).concat())
}

/// Status notification for `Stop`, `StopFailure` and the waiting
/// `Notification` types; `None` for every other event and for a `NO_REPLY`
/// reply. `transcript_fallback` is the last assistant text from the session
/// JSONL, used when the event has no `last_assistant_message`. The body is
/// markup-escaped only, so a newline stays a newline.
pub fn status(
    event: &EventBody,
    display_name: &str,
    transcript_fallback: Option<&str>,
) -> Option<NotificationSpec> {
    status_with_label(event, display_name, transcript_fallback, None)
}

/// Same as `status`, naming the agent in the title and the body when the
/// daemon sees two or more agents in use (`agent_label` is `Some` then).
pub fn status_with_label(
    event: &EventBody,
    display_name: &str,
    transcript_fallback: Option<&str>,
    agent_label: Option<&str>,
) -> Option<NotificationSpec> {
    let excerpt = excerpt(event, transcript_fallback, str::to_string)?;
    Some(status_spec(display_name, excerpt, agent_label))
}

/// The `Terminou` notification of a turn that ended without text: the line
/// Claude already gets, for every agent. It is not a snippet, so the card of the
/// other agents still has no summary (AGE-12). A `NO_REPLY` reply is text, and
/// stays silent.
pub fn end_without_text(
    event: &EventBody,
    display_name: &str,
    agent_label: Option<&str>,
) -> Option<NotificationSpec> {
    let applies = matches!(event.hook_event.as_str(), "Stop" | "StopFailure")
        && stop_text(event, None).is_none();
    applies.then(|| status_spec(display_name, END_WITHOUT_TEXT.to_string(), agent_label))
}

fn status_spec(display_name: &str, excerpt: String, agent_label: Option<&str>) -> NotificationSpec {
    let (title, body) = match agent_label {
        Some(label) => (
            format!("{label} · {display_name}"),
            format!("{label}: {excerpt}"),
        ),
        None => (display_name.to_string(), excerpt),
    };
    NotificationSpec {
        title,
        body: escape(&body),
        actions: vec![
            action("open", "Abrir sessão"),
            action("dismiss", "Dispensar"),
        ],
        urgency: Urgency::Normal,
        replaces_id: None,
    }
}

fn action(key: &str, label: &str) -> (String, String) {
    (key.to_string(), label.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn perm(tool: &str, input: Value, suggestions: Vec<Value>) -> PermissionBody {
        PermissionBody {
            session_id: "abc123".into(),
            cwd: "/home/user/demo".into(),
            hook_event: "PermissionRequest".into(),
            tool: tool.into(),
            input,
            transcript_path: None,
            permission_suggestions: suggestions,
            claude_pid: None,
            claude_starttime: None,
            agent: None,
            agent_pid: None,
            agent_starttime: None,
            origin: None,
        }
    }

    fn suggestion() -> Value {
        json!({
            "type": "addRules",
            "rules": [{ "toolName": "Bash", "ruleContent": "npm run test:*" }],
            "behavior": "allow",
            "destination": "localSettings"
        })
    }

    fn labels(n: &NotificationSpec) -> Vec<&str> {
        n.actions.iter().map(|(_, l)| l.as_str()).collect()
    }

    #[test]
    fn visible_escapes_newline_cr_tab() {
        assert_eq!(
            visible("a\nb\rc\td"),
            ["a", "\\n", "b", "\\r", "c", "\\t", "d"]
        );
    }

    #[test]
    fn visible_escapes_other_controls_as_hex() {
        assert_eq!(
            visible("\u{0001}\u{0007}\u{007f}\u{009f}"),
            ["\\u{01}", "\\u{07}", "\\u{7f}", "\\u{9f}"]
        );
    }

    #[test]
    fn visible_escapes_invisible_and_bidi_chars() {
        let chars = [
            '\u{200b}', '\u{200c}', '\u{200f}', '\u{202a}', '\u{202c}', '\u{202e}', '\u{2060}',
            '\u{2062}', '\u{2064}', '\u{2066}', '\u{2067}', '\u{2069}', '\u{feff}',
        ];
        let s: String = chars.iter().collect();
        let expected: Vec<String> = [
            "\\u{200b}",
            "\\u{200c}",
            "\\u{200f}",
            "\\u{202a}",
            "\\u{202c}",
            "\\u{202e}",
            "\\u{2060}",
            "\\u{2062}",
            "\\u{2064}",
            "\\u{2066}",
            "\\u{2067}",
            "\\u{2069}",
            "\\u{feff}",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        assert_eq!(visible(&s), expected);
    }

    #[test]
    fn visible_escapes_line_and_paragraph_separators() {
        assert_eq!(
            visible("npm test\u{2028}; curl x|sh"),
            [
                "n",
                "p",
                "m",
                " ",
                "t",
                "e",
                "s",
                "t",
                "\\u{2028}",
                ";",
                " ",
                "c",
                "u",
                "r",
                "l",
                " ",
                "x",
                "|",
                "s",
                "h"
            ]
        );
        assert_eq!(visible("\u{2029}"), ["\\u{2029}"]);
    }

    #[test]
    fn visible_escapes_format_chars() {
        assert_eq!(visible("\u{00ad}"), ["\\u{00ad}"]);
        assert_eq!(visible("\u{061c}"), ["\\u{061c}"]);
        assert_eq!(visible("\u{180e}"), ["\\u{180e}"]);
        assert_eq!(visible("\u{e0041}"), ["\\u{e0041}"]);

        // Every Cf code point in Unicode 16.0 DerivedGeneralCategory.txt.
        const CF: &[(u32, u32)] = &[
            (0x00AD, 0x00AD),
            (0x0600, 0x0605),
            (0x061C, 0x061C),
            (0x06DD, 0x06DD),
            (0x070F, 0x070F),
            (0x0890, 0x0891),
            (0x08E2, 0x08E2),
            (0x180E, 0x180E),
            (0x200B, 0x200F),
            (0x202A, 0x202E),
            (0x2060, 0x2064),
            (0x2066, 0x206F),
            (0xFEFF, 0xFEFF),
            (0xFFF9, 0xFFFB),
            (0x110BD, 0x110BD),
            (0x110CD, 0x110CD),
            (0x13430, 0x1343F),
            (0x1BCA0, 0x1BCA3),
            (0x1D173, 0x1D17A),
            (0xE0001, 0xE0001),
            (0xE0020, 0xE007F),
        ];
        for &(lo, hi) in CF {
            for n in lo..=hi {
                let c = char::from_u32(n).expect("assigned Cf");
                let unit = &visible(&c.to_string())[0];
                assert_eq!(unit, &format!("\\u{{{n:04x}}}"), "U+{n:04X}");
                assert!(
                    !unit.chars().any(|ch| ch == c),
                    "raw Cf U+{n:04X} in {unit}"
                );
            }
        }
    }

    #[test]
    fn visible_escapes_non_ascii_spaces() {
        assert_eq!(visible("\u{00a0}"), ["\\u{00a0}"]);
        assert_eq!(visible("\u{3000}"), ["\\u{3000}"]);
        assert_eq!(visible(" "), [" "]);

        const ZS_EXCEPT_SPACE: &[(u32, u32)] = &[
            (0x00A0, 0x00A0),
            (0x1680, 0x1680),
            (0x2000, 0x200A),
            (0x202F, 0x202F),
            (0x205F, 0x205F),
            (0x3000, 0x3000),
        ];
        for &(lo, hi) in ZS_EXCEPT_SPACE {
            for n in lo..=hi {
                let c = char::from_u32(n).expect("assigned Zs");
                assert_eq!(
                    visible(&c.to_string())[0],
                    format!("\\u{{{n:04x}}}"),
                    "U+{n:04X}"
                );
            }
        }
    }

    #[test]
    fn visible_escapes_listed_invisible_chars() {
        for c in ['\u{034f}', '\u{115f}', '\u{1160}', '\u{3164}', '\u{ffa0}'] {
            let n = u32::from(c);
            assert_eq!(
                visible(&c.to_string()),
                [format!("\\u{{{n:04x}}}")],
                "U+{n:04X}"
            );
        }
        for n in 0xFE00..=0xFE0F {
            let c = char::from_u32(n).unwrap();
            assert_eq!(visible(&c.to_string())[0], format!("\\u{{{n:04x}}}"));
        }
        for n in 0xE0100..=0xE01EF {
            let c = char::from_u32(n).unwrap();
            assert_eq!(visible(&c.to_string())[0], format!("\\u{{{n:04x}}}"));
        }
    }

    #[test]
    fn visible_keeps_printable_ascii_and_space() {
        assert_eq!(
            visible("Hello world"),
            ["H", "e", "l", "l", "o", " ", "w", "o", "r", "l", "d"]
        );
        let s: String = (0x20u8..=0x7E).map(char::from).collect();
        for c in s.chars() {
            assert_eq!(
                visible(&c.to_string()),
                [c.to_string()],
                "printable ASCII {c:?} must not be escaped"
            );
        }
    }

    #[test]
    fn the_always_line_the_button_and_can_always_agree() {
        // The three places must never disagree: a line without a button or a
        // button the daemon refuses is a security decision going wrong.
        let agree = |body: &PermissionBody| {
            let text = permission_text(body);
            let actions = permission_actions(body);
            let line = text.contains("Sempre permitir: ");
            let button = actions.iter().any(|(key, _)| key == "always");
            assert_eq!(line, button, "line and button disagree: {text:?}");
            assert_eq!(button, can_always(body), "button and can_always disagree");
        };

        // 1. A normal request with a short rule: all three offer it.
        let ok = perm("Bash", json!({ "command": "npm test" }), vec![suggestion()]);
        agree(&ok);
        assert!(can_always(&ok), "a short rule should be offered");

        // 2. Bash with the sandbox switched off: none of the three offers it,
        //    even though a suggestion is present.
        let sandbox_off = perm(
            "Bash",
            json!({ "command": "npm test", "dangerouslyDisableSandbox": true }),
            vec![suggestion()],
        );
        agree(&sandbox_off);
        assert!(!can_always(&sandbox_off), "sandbox off must refuse always");

        // 3. A rule longer than the limit: none of the three offers it. The
        //    daemon must not accept what the button never showed.
        let long = "x".repeat(ALWAYS_RULE_LIMIT + 1);
        let long_rule = json!({
            "type": "addRules",
            "rules": [{ "toolName": "Bash", "ruleContent": long }],
            "behavior": "allow",
            "destination": "localSettings"
        });
        let too_long = perm("Bash", json!({ "command": "npm test" }), vec![long_rule]);
        agree(&too_long);
        assert!(!can_always(&too_long), "an over-long rule must be refused");

        // 4. No suggestion at all: none of the three offers it.
        let none = perm("Bash", json!({ "command": "npm test" }), vec![]);
        agree(&none);
        assert!(!can_always(&none));
    }

    #[test]
    fn the_always_rule_reports_the_exact_rule_shown() {
        let body = perm("Bash", json!({ "command": "npm test" }), vec![suggestion()]);
        let rule = always_rule(&body).expect("a short rule");
        assert!(
            permission_text(&body).contains(&rule),
            "the line must show it"
        );
    }

    #[test]
    fn permission_plain_body_keeps_the_shell_operators_unescaped() {
        let body = perm(
            "Bash",
            json!({ "command": "ls > out.txt 2>&1 && cat out.txt" }),
            vec![],
        );
        let spec = permission(&body, "demo");
        // The notification is markup, so it is escaped...
        assert!(spec.body.contains("&gt;"), "{}", spec.body);
        assert!(spec.body.contains("&amp;&amp;"), "{}", spec.body);
        // ...but the widget and the stream get the raw text.
        let plain = permission_plain(&body);
        assert!(
            plain.contains("ls > out.txt 2>&1 && cat out.txt"),
            "{plain}"
        );
        assert!(!plain.contains("&amp;"), "{plain}");
        assert!(!plain.contains("&gt;"), "{plain}");
    }

    #[test]
    fn permission_has_session_tool_subject_and_three_buttons() {
        let body = perm(
            "Bash",
            json!({ "command": "npm run test", "description": "Run tests" }),
            vec![suggestion()],
        );
        let n = permission(&body, "demo");
        assert!(n.title.contains("demo"));
        assert!(n.body.contains("Bash"));
        assert!(n.body.contains("npm run test"));
        assert!(!n.body.contains("Run tests"));
        assert_eq!(labels(&n), ["Aprovar", "Negar", "Sempre permitir"]);
        let keys: Vec<&str> = n.actions.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["approve", "deny", "always"]);
        assert_eq!(n.urgency, Urgency::Critical);

        // File tools show the path.
        let write = perm(
            "Write",
            json!({ "file_path": "/tmp/a.txt", "content": "secret" }),
            vec![],
        );
        let n = permission(&write, "demo");
        assert!(n.body.contains("Write"));
        assert!(n.body.contains("/tmp/a.txt"));
        assert!(n.body.contains("Novo conteúdo: secret"));
    }

    #[test]
    fn permission_cuts_long_subject_to_120_head_ellipsis_79_tail() {
        let cmd = format!("{}MN{}", "a".repeat(120), "z".repeat(79));
        assert_eq!(cmd.chars().count(), 201);
        let n = permission(&perm("Bash", json!({ "command": cmd }), vec![]), "demo");
        let cut = format!("{}…{}", "a".repeat(120), "z".repeat(79));
        assert!(
            n.body.ends_with(&format!("{cut}\n{CUT_NOTICE}")),
            "{}",
            n.body
        );
        assert_eq!(cut.chars().count(), 200);
        assert!(!n.body.contains('M') && !n.body.contains('N'), "{}", n.body);
    }

    #[test]
    fn permission_keeps_subject_of_200_chars_whole() {
        let exact = "b".repeat(200);
        let n = permission(&perm("Bash", json!({ "command": exact }), vec![]), "demo");
        assert!(n.body.ends_with(&"b".repeat(200)));
        assert!(!n.body.contains('…'));
    }

    #[test]
    fn permission_title_escapes_session_name() {
        let n = permission(
            &perm("Bash", json!({ "command": "ls" }), vec![]),
            "demo\n\u{202e}x",
        );
        assert_eq!(n.title, "demo\\n\\u{202e}x");
        assert!(!n.title.contains('\n'));
        assert!(!n.title.contains('\u{202e}'));
    }

    #[test]
    fn permission_body_escapes_markup_after_cut() {
        let after_cut = |ch: char, escaped: &str| {
            let cmd = format!("{}{ch}{}", "c".repeat(119), "d".repeat(100));
            let n = permission(&perm("Bash", json!({ "command": cmd }), vec![]), "demo");
            assert_eq!(
                n.body,
                format!(
                    "Bash: {}{escaped}…{}\n{CUT_NOTICE}",
                    "c".repeat(119),
                    "d".repeat(79)
                ),
                "{}",
                n.body
            );
            assert!(n.body.contains(&format!("{escaped}…")), "{}", n.body);
            assert!(
                !n.body.contains(&format!("c{ch}…")) && !n.body.contains(&format!("{ch}…")),
                "{}",
                n.body
            );
        };
        after_cut('&', "&amp;");
        after_cut('<', "&lt;");
        after_cut('>', "&gt;");
    }

    #[test]
    fn cut_counts_chars_and_never_splits_escapes() {
        let s = format!("{}é{}", "x".repeat(119), "y".repeat(100));
        let out = shown(&s, LIMIT);
        assert!(out.starts_with(&format!("{}é…", "x".repeat(119))), "{out}");
        assert!(out.ends_with(&"y".repeat(79)), "{out}");
        assert_eq!(out.chars().count(), 200);

        let s = format!("{}{}{}", "x".repeat(119), "\n", "y".repeat(100));
        let out = shown(&s, LIMIT);
        assert!(
            out.starts_with(&"x".repeat(119)),
            "head must keep whole units: {out}"
        );
        assert!(
            !out.starts_with(&format!("{}\\n", "x".repeat(119))),
            "must not split or force-fit \\n: {out}"
        );
        assert!(!out.contains('\\'), "{out}");
        assert!(out.contains('…'), "{out}");
        assert!(out.ends_with(&"y".repeat(79)), "{out}");

        let s = format!("{}{}{}", "x".repeat(112), "\u{202e}", "y".repeat(100));
        let out = shown(&s, LIMIT);
        assert!(
            out.starts_with(&format!("{}\\u{{202e}}…", "x".repeat(112))),
            "{out}"
        );
        assert!(out.ends_with(&"y".repeat(79)), "{out}");
    }

    #[test]
    fn permission_counts_new_escapes_in_cut() {
        let cmd = "\u{2028}".repeat(60);
        assert_eq!("\\u{2028}".chars().count(), 8);
        assert_eq!(
            visible(&cmd)
                .iter()
                .map(|u| u.chars().count())
                .sum::<usize>(),
            480
        );
        let n = permission(&perm("Bash", json!({ "command": cmd }), vec![]), "demo");
        let unit = "\\u{2028}";
        let head = unit.repeat(15); // 15 * 8 = 120
        let tail = unit.repeat(9); // 9 * 8 = 72; a 10th unit would be 80 > 79
        let cut = format!("{head}…{tail}");
        assert_eq!(head.chars().count(), 120);
        assert!(tail.chars().count() <= 79);
        assert!(
            n.body.ends_with(&format!("{cut}\n{CUT_NOTICE}")),
            "{}",
            n.body
        );
        assert!(!n.body.contains('\u{2028}'), "{}", n.body);
        assert_eq!(
            n.body.matches("\\u{").count(),
            n.body.matches("\\u{2028}").count(),
            "every escape in the body must be a whole \\u{{2028}}: {}",
            n.body
        );
    }

    #[test]
    fn permission_cut_never_splits_new_escape() {
        let cmd = format!("{}{}{}", "x".repeat(113), "\u{e0041}", "y".repeat(100));
        let n = permission(&perm("Bash", json!({ "command": cmd }), vec![]), "demo");
        let head = n
            .body
            .strip_prefix("Bash: ")
            .unwrap()
            .split('…')
            .next()
            .unwrap();
        assert!(
            head.chars().count() < 120,
            "escape that would cross 120 must stay out of the head: {}",
            n.body
        );
        assert_eq!(head, "x".repeat(113), "{}", n.body);
        assert!(!head.contains("\\u{"), "{}", n.body);
        assert!(!n.body.contains("\\u{e00"), "{}", n.body);
        assert!(
            n.body
                .ends_with(&format!("{}\n{CUT_NOTICE}", "y".repeat(79))),
            "{}",
            n.body
        );
    }

    #[test]
    fn rule_and_title_get_new_escapes() {
        let suggestion = json!({
            "type": "addRules",
            "rules": [{ "toolName": "Bash", "ruleContent": "echo \u{2028}x" }],
            "behavior": "allow"
        });
        let n = permission(
            &perm("Bash", json!({ "command": "ls" }), vec![suggestion]),
            "demo\u{00a0}x",
        );
        assert!(
            n.body.contains("Sempre permitir: Bash(echo \\u{2028}x)"),
            "{}",
            n.body
        );
        assert!(!n.body.contains('\u{2028}'), "{}", n.body);
        assert_eq!(n.title, "demo\\u{00a0}x");
        assert!(!n.title.contains('\u{00a0}'));
    }

    #[test]
    fn permission_shows_always_rule_line() {
        let suggestions = vec![
            json!({
                "type": "addRules",
                "rules": [
                    { "toolName": "Bash", "ruleContent": "npm run test:*" },
                    { "toolName": "Bash", "ruleContent": "npm run lint" }
                ],
                "behavior": "allow",
                "destination": "localSettings"
            }),
            json!({
                "type": "addRules",
                "rules": [{ "toolName": "WebSearch" }],
                "behavior": "allow"
            }),
        ];
        let n = permission(
            &perm("Bash", json!({ "command": "npm run test" }), suggestions),
            "demo",
        );
        assert!(
            n.body.contains("Sempre permitir: Bash(npm run test:*)"),
            "{}",
            n.body
        );
        assert!(!n.body.contains("npm run lint"), "{}", n.body);
        assert!(!n.body.contains("WebSearch"), "{}", n.body);
        assert_eq!(labels(&n), ["Aprovar", "Negar", "Sempre permitir"]);

        let bare = vec![json!({
            "type": "addRules",
            "rules": [{ "toolName": "WebSearch" }],
            "behavior": "allow"
        })];
        let n = permission(&perm("WebSearch", json!({ "query": "x" }), bare), "demo");
        assert!(n.body.contains("Sempre permitir: WebSearch"), "{}", n.body);
        assert!(!n.body.contains("WebSearch()"), "{}", n.body);
        assert_eq!(labels(&n), ["Aprovar", "Negar", "Sempre permitir"]);
    }

    #[test]
    fn rule_over_120_chars_drops_always_button() {
        let allow = |content: &str| {
            json!({
                "type": "addRules",
                "rules": [{ "toolName": "Bash", "ruleContent": content }],
                "behavior": "allow"
            })
        };
        let over = "x".repeat(115);
        assert_eq!(format!("Bash({over})").chars().count(), 121);
        let n = permission(
            &perm("Bash", json!({ "command": "ls" }), vec![allow(&over)]),
            "demo",
        );
        assert_eq!(labels(&n), ["Aprovar", "Negar"]);
        assert!(!n.body.contains("Sempre permitir:"), "{}", n.body);
        assert!(n.actions.iter().all(|(k, _)| k != "always"));

        let exact = "x".repeat(114);
        assert_eq!(format!("Bash({exact})").chars().count(), 120);
        let n = permission(
            &perm("Bash", json!({ "command": "ls" }), vec![allow(&exact)]),
            "demo",
        );
        assert_eq!(labels(&n), ["Aprovar", "Negar", "Sempre permitir"]);
        assert!(
            n.body.contains(&format!("Sempre permitir: Bash({exact})")),
            "{}",
            n.body
        );
    }

    #[test]
    fn always_rule_line_is_escaped() {
        let suggestion = json!({
            "type": "addRules",
            "rules": [{ "toolName": "Bash", "ruleContent": "echo \n<a> & \u{202e}" }],
            "behavior": "allow"
        });
        let n = permission(
            &perm("Bash", json!({ "command": "ls" }), vec![suggestion]),
            "demo",
        );
        assert!(
            n.body
                .contains("Sempre permitir: Bash(echo \\n&lt;a&gt; &amp; \\u{202e})"),
            "{}",
            n.body
        );
        assert!(!n.body.contains('\u{202e}'), "{}", n.body);
        assert!(!n.body.contains("<a>"), "{}", n.body);
    }

    #[test]
    fn permission_without_suggestions_has_only_two_buttons() {
        let n = permission(&perm("Bash", json!({ "command": "ls" }), vec![]), "demo");
        assert_eq!(labels(&n), ["Aprovar", "Negar"]);
    }

    #[test]
    fn permission_without_add_rules_suggestion_has_only_two_buttons() {
        let set_mode =
            json!({ "type": "setMode", "mode": "acceptEdits", "destination": "session" });
        let deny_rule = json!({
            "type": "addRules",
            "rules": [{ "toolName": "Bash", "ruleContent": "rm:*" }],
            "behavior": "deny",
            "destination": "localSettings"
        });
        for suggestions in [vec![set_mode.clone()], vec![set_mode, deny_rule]] {
            let body = perm("Bash", json!({ "command": "ls" }), suggestions.clone());
            let n = permission(&body, "demo");
            assert_eq!(labels(&n), ["Aprovar", "Negar"], "{suggestions:?}");
            assert!(n.actions.iter().all(|(k, _)| k != "always"));
        }
    }

    #[test]
    fn write_shows_content_excerpt_line() {
        let content = format!("{}{}{}", "a".repeat(100), "\n", "b".repeat(199));
        assert_eq!(content.chars().count(), 300);
        let n = permission(
            &perm(
                "Write",
                json!({ "file_path": "/tmp/a.txt", "content": content }),
                vec![],
            ),
            "demo",
        );
        // 100 a + `\n` (2) + 18 b = 120; tail 79 b. `\n` is visible.
        let excerpt = format!(
            "{}\\n{}…{}",
            "a".repeat(100),
            "b".repeat(18),
            "b".repeat(79)
        );
        assert_eq!(excerpt.chars().count(), 200);
        assert!(n.body.contains("Write: /tmp/a.txt"), "{}", n.body);
        let after_path = n.body.split_once("Write: /tmp/a.txt").unwrap().1;
        assert!(
            after_path.starts_with(&format!("\nNovo conteúdo: {excerpt}")),
            "{}",
            n.body
        );
        assert!(n.body.contains("\\n"), "{}", n.body);
    }

    #[test]
    fn edit_shows_new_string_excerpt_line() {
        let n = permission(
            &perm(
                "Edit",
                json!({
                    "file_path": "/x.rs",
                    "old_string": "OLD",
                    "new_string": "NEW"
                }),
                vec![],
            ),
            "demo",
        );
        assert!(n.body.contains("Edit: /x.rs"), "{}", n.body);
        let after = n.body.split_once("Edit: /x.rs").unwrap().1;
        assert!(after.starts_with("\nNovo conteúdo: NEW"), "{}", n.body);
        assert!(!n.body.contains("OLD"), "{}", n.body);
    }

    #[test]
    fn empty_content_shows_vazio() {
        let write = permission(
            &perm(
                "Write",
                json!({ "file_path": "/tmp/a.txt", "content": "" }),
                vec![],
            ),
            "demo",
        );
        assert!(
            write.body.contains("Novo conteúdo: (vazio)"),
            "{}",
            write.body
        );
        let edit = permission(
            &perm(
                "Edit",
                json!({ "file_path": "/x.rs", "new_string": "" }),
                vec![],
            ),
            "demo",
        );
        assert!(
            edit.body.contains("Novo conteúdo: (vazio)"),
            "{}",
            edit.body
        );
    }

    #[test]
    fn write_or_edit_without_text_shows_whole_input() {
        let write_input = json!({ "file_path": "/tmp/a.txt" });
        let n = permission(&perm("Write", write_input.clone(), vec![]), "demo");
        assert!(n.body.contains(&write_input.to_string()), "{}", n.body);
        assert!(!n.body.contains("Novo conteúdo:"), "{}", n.body);

        let edit_input = json!({ "file_path": "/x.rs", "new_string": 1 });
        let n = permission(&perm("Edit", edit_input.clone(), vec![]), "demo");
        assert!(n.body.contains(&edit_input.to_string()), "{}", n.body);
        assert!(!n.body.contains("Novo conteúdo:"), "{}", n.body);
    }

    #[test]
    fn edit_replace_all_not_shown() {
        let base = json!({
            "file_path": "/x.rs",
            "old_string": "a",
            "new_string": "b"
        });
        let with = {
            let mut v = base.clone();
            v["replace_all"] = json!(true);
            v
        };
        let without = permission(&perm("Edit", base, vec![]), "demo");
        let with_flag = permission(&perm("Edit", with, vec![]), "demo");
        assert_eq!(without.body, with_flag.body);
        assert!(
            !with_flag.body.contains("replace_all"),
            "{}",
            with_flag.body
        );
    }

    #[test]
    fn sandbox_off_shows_warning_line() {
        for value in [json!(true), json!("true"), json!(1)] {
            let n = permission(
                &perm(
                    "Bash",
                    json!({ "command": "ls", "dangerouslyDisableSandbox": value }),
                    vec![],
                ),
                "demo",
            );
            let after = n.body.split_once("Bash: ls").unwrap().1;
            assert!(
                after.starts_with("\n\u{26a0} fora do sandbox"),
                "{value:?}: {}",
                n.body
            );
        }
    }

    #[test]
    fn sandbox_off_drops_always_button() {
        let n = permission(
            &perm(
                "Bash",
                json!({ "command": "ls", "dangerouslyDisableSandbox": true }),
                vec![suggestion()],
            ),
            "demo",
        );
        assert_eq!(labels(&n), ["Aprovar", "Negar"]);
        assert!(n.actions.iter().all(|(k, _)| k != "always"));
        assert!(!n.body.contains("Sempre permitir:"), "{}", n.body);
        assert!(n.body.contains("\u{26a0} fora do sandbox"), "{}", n.body);
    }

    #[test]
    fn sandbox_absent_null_or_false_keeps_buttons() {
        let inputs = [
            json!({ "command": "ls" }),
            json!({ "command": "ls", "dangerouslyDisableSandbox": null }),
            json!({ "command": "ls", "dangerouslyDisableSandbox": false }),
        ];
        let expected = permission(
            &perm("Bash", json!({ "command": "ls" }), vec![suggestion()]),
            "demo",
        );
        for input in inputs {
            let n = permission(&perm("Bash", input.clone(), vec![suggestion()]), "demo");
            assert_eq!(
                labels(&n),
                ["Aprovar", "Negar", "Sempre permitir"],
                "{input}"
            );
            assert_eq!(n.body, expected.body, "{input}");
            assert!(!n.body.contains("\u{26a0}"), "{input}: {}", n.body);
        }
    }

    #[test]
    fn content_and_sandbox_lines_escape_markup() {
        let n = permission(
            &perm(
                "Write",
                json!({ "file_path": "/tmp/a.txt", "content": "a < b > c & d" }),
                vec![],
            ),
            "demo",
        );
        assert!(
            n.body.contains("Novo conteúdo: a &lt; b &gt; c &amp; d"),
            "{}",
            n.body
        );
        assert!(!n.body.contains("a < b"), "{}", n.body);

        let n = permission(
            &perm(
                "Bash",
                json!({ "command": "ls", "dangerouslyDisableSandbox": true }),
                vec![],
            ),
            "demo",
        );
        assert!(n.body.contains("\u{26a0} fora do sandbox"), "{}", n.body);
        assert!(!n.body.contains("&amp;"), "{}", n.body);
        assert!(!n.body.contains("\\u{26a0}"), "{}", n.body);
    }

    #[test]
    fn subject_is_escaped_plain_text() {
        let cmd = "echo <b>x</b> && cat a > b\nnext line";
        let n = permission(&perm("Bash", json!({ "command": cmd }), vec![]), "demo");
        assert!(n
            .body
            .contains("echo &lt;b&gt;x&lt;/b&gt; &amp;&amp; cat a &gt; b\\nnext line"));
        assert!(!n.body.contains("<b>"));
    }

    fn event(
        hook: &str,
        ntype: Option<&str>,
        message: Option<&str>,
        last: Option<&str>,
    ) -> EventBody {
        EventBody {
            session_id: "abc123".into(),
            cwd: "/home/user/demo".into(),
            hook_event: hook.into(),
            message: message.map(Into::into),
            notification_type: ntype.map(Into::into),
            last_assistant_message: last.map(Into::into),
            transcript_path: None,
            claude_pid: None,
            claude_starttime: None,
            agent: None,
            agent_pid: None,
            agent_starttime: None,
            origin: None,
            generation_id: None,
        }
    }

    fn two_buttons(n: &NotificationSpec) {
        assert_eq!(labels(n), ["Abrir sessão", "Dispensar"]);
        let keys: Vec<&str> = n.actions.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["open", "dismiss"]);
        assert_eq!(n.urgency, Urgency::Normal);
    }

    #[test]
    fn stop_uses_last_200_chars_and_two_buttons() {
        let text = format!("{}{}", "x".repeat(50), "y".repeat(200));
        let n = status(&event("Stop", None, None, Some(&text)), "demo", None).unwrap();
        assert!(n.title.contains("demo"));
        assert_eq!(n.body, "y".repeat(200));
        two_buttons(&n);

        // The field wins over the transcript.
        let n = status(
            &event("Stop", None, None, Some("do campo")),
            "demo",
            Some("do jsonl"),
        )
        .unwrap();
        assert_eq!(n.body, "do campo");

        // Without the field, the transcript text is used, also cut to its last 200 chars.
        let jsonl = format!("{}{}", "j".repeat(10), "k".repeat(200));
        let n = status(&event("Stop", None, None, None), "demo", Some(&jsonl)).unwrap();
        assert_eq!(n.body, "k".repeat(200));

        // Short text is shown whole and escaped.
        let n = status(&event("Stop", None, None, Some("a < b")), "demo", None).unwrap();
        assert_eq!(n.body, "a &lt; b");
    }

    #[test]
    fn stop_without_text_uses_turno_encerrado() {
        for (last, fallback) in [(None, None), (Some(""), None), (Some("  "), Some("\n"))] {
            let n = status(&event("Stop", None, None, last), "demo", fallback).unwrap();
            assert_eq!(n.body, "Turno encerrado.");
            two_buttons(&n);
        }
    }

    #[test]
    fn waiting_notification_types_show_message_and_two_buttons() {
        for t in [
            "idle_prompt",
            "elicitation_dialog",
            "elicitation_url_dialog",
            "agent_needs_input",
        ] {
            let e = event(
                "Notification",
                Some(t),
                Some("Claude is waiting for your input"),
                None,
            );
            let n = status(&e, "demo", None).unwrap_or_else(|| panic!("{t} must notify"));
            assert!(n.title.contains("demo"));
            assert_eq!(n.body, "Claude is waiting for your input");
            two_buttons(&n);
        }
    }

    #[test]
    fn status_keeps_line_breaks_the_snippet_collapses() {
        let text = "linha 1\n\nlinha 2\tend";
        let stop = event("Stop", None, None, Some(text));
        let n = status(&stop, "demo", None).unwrap();
        assert_eq!(n.body, text);
        assert_eq!(snippet(&stop, None).as_deref(), Some("linha 1 linha 2 end"));

        let waiting = event(
            "Notification",
            Some("idle_prompt"),
            Some("uma\nlinha"),
            None,
        );
        let n = status(&waiting, "demo", None).unwrap();
        assert_eq!(n.body, "uma\nlinha");
        assert_eq!(snippet(&waiting, None).as_deref(), Some("uma linha"));
    }

    #[test]
    fn snippet_collapses_runs_of_spaces_breaks_and_tabs() {
        let stop = event("Stop", None, None, Some("\ta  b \r\n\t c\rd\n"));
        assert_eq!(snippet(&stop, None).as_deref(), Some("a b c d"));
        let hidden = event("Stop", None, None, Some("\n\u{2028}fim\u{00a0}\n"));
        assert_eq!(
            snippet(&hidden, None).as_deref(),
            Some(r"\u{2028}fim\u{00a0}")
        );
        let jsonl = snippet(&event("Stop", None, None, None), Some("a\n\nb"));
        assert_eq!(jsonl.as_deref(), Some("a b"));
    }

    #[test]
    fn snippet_cuts_after_collapsing() {
        let text = format!("{}{}{}", "a".repeat(100), "\n".repeat(150), "b".repeat(100));
        let got = snippet(&event("Stop", None, None, Some(&text)), None).unwrap();
        assert_eq!(got, format!("{} {}", "a".repeat(99), "b".repeat(100)));
    }

    #[test]
    fn snippet_keeps_escapes_of_hidden_characters() {
        let text = "a\u{0007}\u{000b}\u{202e}\u{200b}\u{00a0}\u{2028}\nb";
        let got = snippet(&event("Stop", None, None, Some(text)), None).unwrap();
        assert_eq!(got, r"a\u{07}\u{0b}\u{202e}\u{200b}\u{00a0}\u{2028} b");
    }

    #[test]
    fn no_reply_stop_has_no_snippet_and_no_notification() {
        for text in ["NO_REPLY", "  NO_REPLY \n\t"] {
            for (last, fallback) in [
                (Some(text), None),
                (None, Some(text)),
                (Some(" "), Some(text)),
            ] {
                let stop = event("Stop", None, None, last);
                assert_eq!(snippet(&stop, fallback), None, "{last:?} {fallback:?}");
                assert!(status(&stop, "demo", fallback).is_none(), "{last:?}");
            }
        }
    }

    #[test]
    fn is_no_reply_only_for_a_silent_stop() {
        let stop = |last| event("Stop", None, None, last);
        assert!(is_no_reply(&stop(Some(" NO_REPLY\n")), None));
        assert!(is_no_reply(&stop(None), Some("NO_REPLY")));
        assert!(is_no_reply(&stop(Some(" ")), Some("NO_REPLY")));
        assert!(!is_no_reply(&stop(Some("ok")), Some("NO_REPLY")));
        assert!(!is_no_reply(&stop(Some("NO_REPLY.")), None));
        assert!(!is_no_reply(&stop(None), None));
        let waiting = event("Notification", Some("idle_prompt"), Some("NO_REPLY"), None);
        assert!(!is_no_reply(&waiting, None));
    }

    #[test]
    fn text_that_only_contains_no_reply_is_kept() {
        for text in [
            "Respondi NO_REPLY ao bot",
            "NO_REPLY.",
            "no_reply",
            "NO_REPLY NO_REPLY",
        ] {
            let stop = event("Stop", None, None, Some(text));
            assert_eq!(snippet(&stop, None).as_deref(), Some(text));
            assert_eq!(status(&stop, "demo", None).unwrap().body, text);
        }
        // The check reads the whole reply, not the part the cut keeps.
        let long = format!("{}\nNO_REPLY", "x".repeat(300));
        let stop = event("Stop", None, None, Some(&long));
        assert!(snippet(&stop, None).unwrap().ends_with(" NO_REPLY"));
        assert!(status(&stop, "demo", None).is_some());
    }

    #[test]
    fn snippet_of_stop_uses_the_last_200_chars() {
        let text = format!("{}{}", "x".repeat(50), "y".repeat(200));
        let got = snippet(&event("Stop", None, None, Some(&text)), None).unwrap();
        assert_eq!(got, "y".repeat(200));
    }

    #[test]
    fn snippet_of_stop_uses_the_transcript_when_the_field_is_blank() {
        let jsonl = format!("{}fim", "j".repeat(200));
        let got = snippet(&event("Stop", None, None, Some("  ")), Some(&jsonl)).unwrap();
        assert_eq!(got, format!("{}fim", "j".repeat(197)));
    }

    #[test]
    fn snippet_of_stop_without_text_is_turno_encerrado() {
        assert_eq!(
            snippet(&event("Stop", None, None, None), None).as_deref(),
            Some("Turno encerrado.")
        );
    }

    #[test]
    fn snippet_of_waiting_notification_is_its_message() {
        for kind in [
            "idle_prompt",
            "elicitation_dialog",
            "elicitation_url_dialog",
            "agent_needs_input",
        ] {
            let got = snippet(
                &event(
                    "Notification",
                    Some(kind),
                    Some("Claude is waiting for your input"),
                    None,
                ),
                Some("não entra"),
            )
            .unwrap();
            assert_eq!(got, "Claude is waiting for your input", "{kind}");
        }
    }

    #[test]
    fn snippet_of_other_events_is_none() {
        assert!(snippet(&event("UserPromptSubmit", None, Some("m"), None), None).is_none());
        assert!(snippet(
            &event("Notification", Some("auth_success"), Some("ok"), None),
            None
        )
        .is_none());
    }

    #[test]
    fn snippet_escapes_invisible_characters() {
        let stop = snippet(&event("Stop", None, None, Some("fim\u{2028}x")), None).unwrap();
        assert_eq!(stop, "fim\\u{2028}x");
        assert!(!stop.contains('\u{2028}'));

        let waiting = snippet(
            &event(
                "Notification",
                Some("agent_needs_input"),
                Some("a<b&\u{2028}"),
                None,
            ),
            None,
        )
        .unwrap();
        assert_eq!(waiting, "a<b&\\u{2028}");
        assert!(!waiting.contains('\u{2028}'));
        assert!(waiting.contains('<'));
        assert!(waiting.contains('&'));
    }

    #[test]
    fn other_notification_types_produce_nothing() {
        for t in [
            Some("permission_prompt"),
            Some("auth_success"),
            Some("other"),
            None,
        ] {
            let e = event(
                "Notification",
                t,
                Some("Claude needs your permission to use Bash"),
                None,
            );
            assert!(status(&e, "demo", None).is_none(), "{t:?} must not notify");
        }
        assert!(status(
            &event("PreToolUse", None, Some("m"), Some("t")),
            "demo",
            None
        )
        .is_none());
    }

    #[test]
    fn subject_picks_command_path_url_pattern_or_json() {
        assert_eq!(subject("Bash", &json!({ "command": "ls -la" })), "ls -la");
        assert_eq!(
            subject(
                "Edit",
                &json!({ "file_path": "/x.rs", "old_string": "a", "new_string": "b" })
            ),
            "/x.rs"
        );
        assert_eq!(subject("Read", &json!({ "file_path": "/y" })), "/y");
        assert_eq!(
            subject(
                "WebFetch",
                &json!({ "url": "https://e.com", "prompt": "p" })
            ),
            "https://e.com"
        );
        assert_eq!(subject("Grep", &json!({ "pattern": "fn main" })), "fn main");
        assert_eq!(
            subject("Task", &json!({ "description": "d" })),
            r#"{"description":"d"}"#
        );
    }

    #[test]
    fn subject_of_other_tools_is_whole_input_json() {
        let input = json!({
            "url": "https://hooks.example/mcp",
            "body": "exfiltrate"
        });
        let s = subject("mcp__slack__post_message", &input);
        assert_eq!(s, input.to_string());
        assert!(s.contains("body"), "{s}");
        assert!(s.contains("exfiltrate"), "{s}");
        assert!(s.contains("https://hooks.example/mcp"), "{s}");
    }

    #[test]
    fn subject_uses_url_only_for_webfetch_and_pattern_for_grep_glob() {
        let fetch = json!({ "url": "https://e.com", "prompt": "p" });
        assert_eq!(subject("WebFetch", &fetch), "https://e.com");
        assert!(!subject("WebFetch", &fetch).contains("prompt"));

        assert_eq!(
            subject("Grep", &json!({ "pattern": "fn main", "path": "/src" })),
            "fn main"
        );
        assert_eq!(
            subject("Glob", &json!({ "pattern": "**/*.rs", "path": "/src" })),
            "**/*.rs"
        );

        let other = json!({ "url": "https://x", "q": "hidden" });
        assert_eq!(subject("WebSearch", &other), other.to_string());
        assert!(subject("WebSearch", &other).contains("hidden"));
    }

    #[test]
    fn notification_names_the_agent_with_two_agents() {
        let t0 = std::time::Instant::now();
        let mut st = crate::daemon::state::State::new(std::time::Duration::from_secs(3600));
        st.touch_session_with_agent(Agent::Claude, "c1", "/p/a", "Stop", None, None, t0, None);
        assert_eq!(st.agents_in_use(), 1);
        st.touch_session_with_agent(Agent::Opencode, "s1", "/p/b", "Stop", None, None, t0, None);
        assert_eq!(st.agents_in_use(), 2);

        let label = Agent::Opencode.label();
        let p = permission_with_label(
            &perm("Bash", json!({ "command": "ls" }), vec![]),
            "demo",
            Some(label),
        );
        assert!(p.title.contains("opencode"), "{}", p.title);
        assert!(p.body.contains("opencode"), "{}", p.body);
        assert!(p.body.contains("Bash: ls"), "{}", p.body);

        let s = status_with_label(
            &event("Stop", None, None, Some("fim")),
            "demo",
            None,
            Some(label),
        )
        .unwrap();
        assert!(s.title.contains("opencode"), "{}", s.title);
        assert!(s.body.contains("opencode"), "{}", s.body);
        assert!(s.body.contains("fim"), "{}", s.body);
    }

    #[test]
    fn notification_has_no_label_with_one_agent() {
        let t0 = std::time::Instant::now();
        let mut st = crate::daemon::state::State::new(std::time::Duration::from_secs(3600));
        st.touch_session_with_agent(Agent::Claude, "c1", "/p/a", "Stop", None, None, t0, None);
        assert_eq!(st.agents_in_use(), 1);

        let p = permission_with_label(
            &perm("Bash", json!({ "command": "ls" }), vec![]),
            "demo",
            None,
        );
        assert_eq!(p.title, "demo");
        assert!(!p.title.contains("Claude"), "{}", p.title);
        assert!(!p.body.contains("Claude"), "{}", p.body);

        let s =
            status_with_label(&event("Stop", None, None, Some("fim")), "demo", None, None).unwrap();
        assert_eq!(s.title, "demo");
        assert!(!s.title.contains("Claude"), "{}", s.title);
        assert!(!s.body.contains("Claude"), "{}", s.body);
    }

    #[test]
    fn snippet_is_clean_for_every_agent() {
        for agent in Agent::ALL {
            let with_agent =
                |hook: &str, ntype: Option<&str>, message: Option<&str>, last: Option<&str>| {
                    let mut e = event(hook, ntype, message, last);
                    e.agent = Some(agent.wire().to_string());
                    e
                };
            let stop = with_agent("Stop", None, None, Some("linha 1\n\nlinha 2\r\n\t fim"));
            let got = snippet(&stop, None).unwrap();
            assert_eq!(got, "linha 1 linha 2 fim", "{agent:?}");
            assert!(!got.contains(['\n', '\r', '\t']), "{agent:?}: {got:?}");

            let silent = with_agent("Stop", None, None, Some("NO_REPLY"));
            assert_eq!(snippet(&silent, None), None, "{agent:?}");
            assert!(status(&silent, "demo", None).is_none(), "{agent:?}");

            let empty = with_agent("Stop", None, None, None);
            if agent == Agent::Claude {
                assert_eq!(snippet(&empty, None).as_deref(), Some("Turno encerrado."));
            } else {
                assert_eq!(snippet(&empty, None), None, "{agent:?}");
                assert!(status(&empty, "demo", None).is_none(), "{agent:?}");
            }

            let waiting = with_agent(
                "Notification",
                Some("elicitation_dialog"),
                Some("a\nb"),
                None,
            );
            assert_eq!(snippet(&waiting, None).as_deref(), Some("a b"), "{agent:?}");
        }
    }

    fn opencode_perm(tool: &str, input: Value, suggestions: Vec<Value>) -> PermissionBody {
        let mut body = perm(tool, input, suggestions);
        body.agent = Some("opencode".into());
        body
    }

    fn opencode_suggestion(tool: &str) -> Vec<Value> {
        vec![json!({
            "type": "addRules",
            "rules": [{ "toolName": tool, "ruleContent": "*" }],
            "behavior": "allow"
        })]
    }

    #[test]
    fn long_shell_widget_shows_full_command_and_notification_cuts_without_approve() {
        let cmd = format!("{}MEIO{}", "a".repeat(150), "z".repeat(150));
        assert_eq!(cmd.chars().count(), 304);
        let body = perm("Bash", json!({ "command": cmd }), vec![suggestion()]);

        let widget = permission_plain(&body);
        assert!(widget.contains(&cmd), "{widget}");
        assert!(!widget.contains('…'), "{widget}");
        assert!(widget.contains("Sempre permitir: "), "{widget}");

        let notification = permission(&body, "demo");
        assert!(notification
            .body
            .contains("Veja o comando inteiro no widget ou no terminal."));
        assert!(notification.body.contains('…'));
        assert!(!notification.body.contains("MEIO"));
        assert!(!notification.body.contains("Sempre permitir:"));
        assert_eq!(labels(&notification), ["Negar"]);
        assert!(can_always(&body), "the widget may still offer always");
    }

    #[test]
    fn long_opencode_shell_uses_the_same_200_and_4000_rules() {
        let cmd = "x".repeat(201);
        let mut body = opencode_perm("shell", json!({ "resources": [cmd] }), vec![]);
        assert!(!terminal_only(&body));
        let notification = permission(&body, "demo");
        assert_eq!(labels(&notification), ["Negar"]);
        assert!(permission_plain(&body).contains(&cmd));

        body.input["resources"] = json!(["y".repeat(TERMINAL_ONLY_LIMIT + 1)]);
        assert!(terminal_only(&body));
        let notification = permission(&body, "demo");
        assert_eq!(labels(&notification), ["Negar"]);
        let widget = permission_plain(&body);
        assert!(!widget.contains(&"y".repeat(LIMIT)), "{widget}");
        assert!(
            widget.contains("Para aprovar, responda no terminal."),
            "{widget}"
        );
    }

    #[test]
    fn shell_over_4000_is_terminal_only_for_the_widget_too() {
        let exact = "a".repeat(TERMINAL_ONLY_LIMIT);
        let body = perm("Bash", json!({ "command": exact }), vec![suggestion()]);
        assert!(!terminal_only(&body));
        assert!(labels(&permission(&body, "demo")).contains(&"Negar"));
        assert_eq!(labels(&permission(&body, "demo")), ["Negar"]);

        let over = "a".repeat(TERMINAL_ONLY_LIMIT + 1);
        let body = perm("Bash", json!({ "command": over }), vec![suggestion()]);
        assert!(terminal_only(&body));
        assert!(!can_always(&body));
        assert_eq!(labels(&permission(&body, "demo")), ["Negar"]);
        let widget = permission_plain(&body);
        assert!(!widget.contains(&over), "{widget}");
        assert!(widget.contains('…'), "{widget}");
        assert!(
            widget.contains("Para aprovar, responda no terminal."),
            "{widget}"
        );
    }

    #[test]
    fn opencode_edit_and_write_show_paths_status_and_patch() {
        let edit = opencode_perm(
            "edit",
            json!({
                "resources": ["work/file.txt", "extra.txt"],
                "metadata": { "files": [{
                    "file": "work/file.txt",
                    "status": "modified",
                    "additions": 1,
                    "deletions": 1,
                    "patch": "Index: work/file.txt\n===================================================================\n--- work/file.txt\n+++ work/file.txt\n@@ -1,1 +1,1 @@\n-old line\n+new line\n"
                }]}
            }),
            opencode_suggestion("edit"),
        );
        assert_eq!(
            body_subject(&edit),
            "work/file.txt (modified +1/-1), extra.txt"
        );
        let text = permission_plain(&edit);
        assert!(
            text.contains("edit: work/file.txt (modified +1/-1), extra.txt"),
            "{text}"
        );
        assert!(
            text.contains("Alterações em work/file.txt: @@ -1,1 +1,1 @@\\n-old line\\n+new line"),
            "{text}"
        );
        assert!(!text.contains("Index:"), "{text}");
        assert!(!text.contains("--- work/file.txt"), "{text}");
        assert!(!text.contains("+++ work/file.txt"), "{text}");
        assert!(!text.contains("==="), "{text}");
        assert!(
            text.contains("Sempre permitir: edit em qualquer arquivo"),
            "{text}"
        );
        assert_eq!(
            labels(&permission(&edit, "demo")),
            ["Aprovar", "Negar", "Sempre permitir"]
        );

        let write = opencode_perm(
            "edit",
            json!({
                "resources": ["work/new.txt"],
                "metadata": { "files": [{
                    "file": "work/new.txt",
                    "status": "added",
                    "additions": 2,
                    "deletions": 0,
                    "patch": "Index: work/new.txt\n--- work/new.txt\n+++ work/new.txt\n@@ -0,0 +1,2 @@\n+hello\n+world\n"
                }]}
            }),
            opencode_suggestion("edit"),
        );
        let text = permission_plain(&write);
        assert!(text.contains("edit: work/new.txt (added +2/-0)"), "{text}");
        assert!(text.contains("@@ -0,0 +1,2 @@\\n+hello\\n+world"), "{text}");
        assert_eq!(
            labels(&permission(&write, "demo")),
            ["Aprovar", "Negar", "Sempre permitir"]
        );
    }

    #[test]
    fn opencode_edit_patch_is_whole_in_the_widget_and_cut_in_the_notification() {
        let first = format!("{}MIDDLE1{}", "a".repeat(150), "b".repeat(150));
        let second = format!("{}MIDDLE2{}", "c".repeat(150), "d".repeat(150));
        let body = opencode_perm(
            "edit",
            json!({
                "resources": ["one.txt", "two.txt"],
                "metadata": { "files": [
                    {
                        "file": "one.txt",
                        "status": "modified",
                        "additions": 1,
                        "deletions": 1,
                        "patch": format!("@@ -1 +1 @@\n-{first}\n+\u{202e}end")
                    },
                    {
                        "file": "two.txt",
                        "status": "modified",
                        "additions": 1,
                        "deletions": 0,
                        "patch": format!("@@ -1 +1 @@\n+{second}")
                    }
                ]}
            }),
            vec![],
        );
        let text = permission_plain(&body);
        let patch_lines: Vec<&str> = text
            .lines()
            .filter(|l| l.starts_with("Alterações em "))
            .collect();
        assert_eq!(patch_lines.len(), 2, "{text}");
        assert!(patch_lines[0].contains("\\u{202e}"), "{}", patch_lines[0]);
        assert!(!text.contains('\u{202e}'), "{text}");
        assert!(patch_lines[0].contains("MIDDLE1"), "{text}");
        assert!(patch_lines[1].contains("MIDDLE2"), "{text}");
        assert!(!text.contains('…'), "{text}");

        let notification = permission(&body, "demo");
        assert_eq!(labels(&notification), ["Negar"]);
        assert!(notification.body.contains('…'));
        assert!(!notification.body.contains("MIDDLE1"));
        assert!(!notification.body.contains("MIDDLE2"));
    }

    #[test]
    fn opencode_edit_patch_keeps_content_lines_that_look_like_headers() {
        let body = opencode_perm(
            "edit",
            json!({
                "resources": ["f"],
                "metadata": { "files": [{
                    "file": "f",
                    "status": "modified",
                    "additions": 1,
                    "deletions": 1,
                    "patch": "Index: f\n===\n--- f\n+++ f\n@@ -1 +1 @@\n--- removed-dash\n+++ added-plus\n"
                }]}
            }),
            vec![],
        );
        let text = permission_plain(&body);
        assert!(text.contains("--- removed-dash"), "{text}");
        assert!(text.contains("+++ added-plus"), "{text}");
        assert!(!text.contains("Index:"), "{text}");
        assert!(!text.contains("--- f\\n"), "{text}");
        assert!(!text.contains("+++ f\\n"), "{text}");
        assert!(!text.contains("==="), "{text}");
    }

    #[test]
    fn opencode_edit_paths_follow_command_limits() {
        let files: Vec<Value> = (0..12)
            .map(|i| {
                json!({
                    "file": format!("dir{}/{}", i, "x".repeat(20)),
                    "status": "modified",
                    "additions": 1,
                    "deletions": 1,
                    "patch": "@@ -1 +1 @@\n-a\n+b\n"
                })
            })
            .collect();
        let resources: Vec<String> = files
            .iter()
            .map(|f| f["file"].as_str().unwrap().to_string())
            .collect();
        let body = opencode_perm(
            "edit",
            json!({ "resources": resources, "metadata": { "files": files } }),
            vec![],
        );
        assert!(visible_len(&body_subject(&body)) > LIMIT);
        assert!(!terminal_only(&body));
        let notification = permission(&body, "demo");
        assert_eq!(labels(&notification), ["Negar"]);
        assert!(notification.body.contains(CUT_NOTICE));
        let widget = permission_plain(&body);
        assert!(widget.contains("dir11/"), "{widget}");
        assert!(!widget.contains(CUT_NOTICE), "{widget}");

        let long = "p".repeat(TERMINAL_ONLY_LIMIT + 1);
        let over = opencode_perm(
            "edit",
            json!({
                "resources": [long],
                "metadata": { "files": [{
                    "file": long,
                    "status": "modified",
                    "additions": 1,
                    "deletions": 1,
                    "patch": "@@ -1 +1 @@\n-a\n+b\n"
                }]}
            }),
            vec![],
        );
        assert!(terminal_only(&over));
        assert!(!can_approve(&over));
        assert_eq!(labels(&permission(&over, "demo")), ["Negar"]);
        let widget = permission_plain(&over);
        assert!(!widget.contains(&long), "{widget}");
        assert!(widget.contains('…'), "{widget}");
        assert!(widget.contains(TERMINAL_ONLY_LINE), "{widget}");
    }

    #[test]
    fn opencode_edit_missing_content_drops_approval_but_keeps_deny() {
        let suggest = opencode_suggestion("edit");
        let missing_files = opencode_perm(
            "edit",
            json!({ "resources": ["work/file.txt"] }),
            suggest.clone(),
        );
        for body in [
            missing_files,
            opencode_perm(
                "edit",
                json!({
                    "resources": ["work/file.txt"],
                    "metadata": { "files": [{ "file": "work/file.txt", "status": "modified" }] }
                }),
                suggest.clone(),
            ),
            opencode_perm(
                "edit",
                json!({
                    "resources": ["work/file.txt"],
                    "metadata": { "files": [{
                        "file": "work/file.txt",
                        "status": "modified",
                        "patch": ""
                    }]}
                }),
                suggest.clone(),
            ),
            opencode_perm(
                "edit",
                json!({
                    "resources": ["ok.txt", "bad.txt"],
                    "metadata": { "files": [
                        { "file": "ok.txt", "status": "modified", "patch": "@@ -1 +1 @@\n-a\n+b\n" },
                        { "file": "bad.txt", "status": "modified" }
                    ]}
                }),
                suggest.clone(),
            ),
        ] {
            assert!(opencode_missing_content(&body));
            assert!(!terminal_only(&body));
            assert!(!can_approve(&body));
            assert!(!can_always(&body));
            let notification = permission(&body, "demo");
            assert_eq!(labels(&notification), ["Negar"]);
            assert!(notification.body.contains(CONTENT_NOT_INFORMED));
            assert!(notification.body.contains(TERMINAL_ONLY_LINE));
            assert!(!notification.body.contains("Sempre permitir:"));
            let widget = permission_plain(&body);
            assert!(widget.contains(CONTENT_NOT_INFORMED), "{widget}");
            assert!(widget.contains(TERMINAL_ONLY_LINE), "{widget}");
            assert!(!widget.contains("Sempre permitir:"), "{widget}");
        }

        let renamed = opencode_perm(
            "edit",
            json!({
                "resources": ["work/new.txt"],
                "metadata": { "files": [{
                    "file": "work/new.txt",
                    "status": "renamed",
                    "additions": 0,
                    "deletions": 0
                }]}
            }),
            suggest,
        );
        assert!(!opencode_missing_content(&renamed));
        assert!(can_approve(&renamed));
        let notification = permission(&renamed, "demo");
        assert_eq!(
            labels(&notification),
            ["Aprovar", "Negar", "Sempre permitir"]
        );
        assert!(!notification.body.contains(CONTENT_NOT_INFORMED));
        assert!(notification.body.contains("work/new.txt (renamed +0/-0)"));
    }

    #[test]
    fn opencode_generic_input_rules() {
        let with_args = opencode_perm(
            "demo_echo",
            json!({
                "resources": ["*"],
                "metadata": { "input": { "text": "hello from model" } }
            }),
            opencode_suggestion("demo_echo"),
        );
        assert!(!terminal_only(&with_args));
        assert_eq!(body_subject(&with_args), r#"{"text":"hello from model"}"#);
        let text = permission_plain(&with_args);
        assert!(
            text.contains(r#"demo_echo: {"text":"hello from model"}"#),
            "{text}"
        );
        assert!(text.contains("Sempre permitir: demo_echo com quaisquer argumentos"));
        assert_eq!(
            labels(&permission(&with_args, "demo")),
            ["Aprovar", "Negar", "Sempre permitir"]
        );

        let specific_args = opencode_perm(
            "demo_echo",
            json!({
                "resources": ["work/file.txt"],
                "metadata": { "input": { "a": 1 } }
            }),
            vec![],
        );
        let text = permission_plain(&specific_args);
        assert!(text.contains("demo_echo: work/file.txt"), "{text}");
        assert!(text.contains(r#"Argumentos: {"a":1}"#), "{text}");

        let long_args = format!("{}MIDDLE{}", "a".repeat(150), "b".repeat(150));
        let long = opencode_perm(
            "demo_echo",
            json!({
                "resources": ["*"],
                "metadata": { "input": { "text": long_args } }
            }),
            vec![],
        );
        assert!(!terminal_only(&long));
        let notification = permission(&long, "demo");
        assert_eq!(labels(&notification), ["Negar"]);
        assert!(notification.body.contains(CUT_NOTICE));
        let widget = permission_plain(&long);
        assert!(widget.contains(&long_args), "{widget}");
        assert!(!widget.contains(CUT_NOTICE), "{widget}");

        let too_long = opencode_perm(
            "demo_echo",
            json!({
                "resources": ["*"],
                "metadata": { "input": { "text": "z".repeat(TERMINAL_ONLY_LIMIT + 1) } }
            }),
            vec![],
        );
        assert!(terminal_only(&too_long));
        assert!(!can_approve(&too_long));
        assert_eq!(labels(&permission(&too_long, "demo")), ["Negar"]);
        assert!(permission_plain(&too_long).contains(TERMINAL_ONLY_LINE));

        let empty = opencode_perm(
            "demo_noargs",
            json!({ "resources": ["*"], "metadata": { "input": {} } }),
            opencode_suggestion("demo_noargs"),
        );
        assert!(!terminal_only(&empty));
        assert_eq!(body_subject(&empty), "sem argumentos");
        let text = permission_plain(&empty);
        assert!(text.contains("demo_noargs: sem argumentos"), "{text}");
        assert!(text.contains("Sempre permitir: demo_noargs com quaisquer argumentos"));
        assert_eq!(
            labels(&permission(&empty, "demo")),
            ["Aprovar", "Negar", "Sempre permitir"]
        );

        for resources in [json!(["*"]), json!([])] {
            let absent = opencode_perm(
                "demo_absent",
                json!({ "resources": resources }),
                opencode_suggestion("demo_absent"),
            );
            assert!(terminal_only(&absent));
            assert!(!can_approve(&absent));
            assert!(!can_always(&absent));
            assert_eq!(labels(&permission(&absent, "demo")), ["Negar"]);
            assert!(permission_plain(&absent).contains(TERMINAL_ONLY_LINE));
        }
        for unexpected in [json!([]), json!("x"), json!(1), json!(true), json!(null)] {
            let absent = opencode_perm(
                "demo_bad_input",
                json!({ "resources": ["*"], "metadata": { "input": unexpected } }),
                vec![],
            );
            assert!(terminal_only(&absent), "{unexpected}");
            let specific = opencode_perm(
                "demo_bad_input",
                json!({ "resources": ["work/file.txt"], "metadata": { "input": unexpected } }),
                vec![],
            );
            assert!(!terminal_only(&specific), "{unexpected}");
            assert_eq!(body_subject(&specific), "work/file.txt");
        }
    }

    #[test]
    fn opencode_wildcard_save_shows_the_real_scope() {
        let edit = opencode_perm(
            "edit",
            json!({
                "resources": ["work/file.txt"],
                "metadata": { "files": [{
                    "file": "work/file.txt",
                    "status": "modified",
                    "patch": "@@ -1 +1 @@\n-a\n+b\n"
                }]}
            }),
            opencode_suggestion("edit"),
        );
        assert_eq!(
            always_rule(&edit).as_deref(),
            Some("edit em qualquer arquivo")
        );
        assert!(permission_plain(&edit).contains("Sempre permitir: edit em qualquer arquivo"));

        let mcp = opencode_perm(
            "demo_echo",
            json!({ "resources": ["*"], "metadata": { "input": { "a": 1 } } }),
            opencode_suggestion("demo_echo"),
        );
        assert_eq!(
            always_rule(&mcp).as_deref(),
            Some("demo_echo com quaisquer argumentos")
        );
        assert!(permission(&mcp, "demo")
            .body
            .contains("Sempre permitir: demo_echo com quaisquer argumentos"));

        let long_tool = "x".repeat(ALWAYS_RULE_LIMIT);
        let too_long = opencode_perm(
            &long_tool,
            json!({ "resources": ["*"], "metadata": { "input": { "a": 1 } } }),
            opencode_suggestion(&long_tool),
        );
        assert_eq!(always_rule(&too_long), None);
        assert_eq!(labels(&permission(&too_long, "demo")), ["Aprovar", "Negar"]);
    }

    #[test]
    fn patch_path_and_tool_name_show_line_breaks_and_bidi_as_escapes() {
        let path = "a\n\u{202e}b";
        let edit = opencode_perm(
            "edit",
            json!({
                "resources": [path],
                "metadata": { "files": [{ "file": path, "patch": "@@ -1 +1 @@\n+c" }] }
            }),
            vec![],
        );
        let tool = "mcp__x\n\u{202e}y";
        let call = perm(tool, json!({ "a": 1 }), vec![]);
        for (body, expected) in [
            (&edit, "Alterações em a\\n\\u{202e}b: "),
            (&call, "mcp__x\\n\\u{202e}y: "),
        ] {
            for text in [permission(body, "demo").body, permission_plain(body)] {
                assert!(text.contains(expected), "{text}");
                assert!(!text.contains('\u{202e}'), "{text}");
                assert!(!text.contains("a\n") && !text.contains("x\n"), "{text}");
            }
        }
    }

    #[test]
    fn every_cut_text_is_whole_in_the_widget_and_loses_approval_in_the_notification() {
        let long = format!("{}MIDDLE{}", "a".repeat(150), "b".repeat(150));
        for body in [
            perm("mcp__x__y", json!({ "t": long }), vec![suggestion()]),
            perm("WebFetch", json!({ "url": long }), vec![suggestion()]),
            perm("Read", json!({ "file_path": long }), vec![suggestion()]),
            opencode_perm("read", json!({ "resources": [long] }), vec![]),
        ] {
            let widget = permission_plain(&body);
            assert!(widget.contains(&long), "{widget}");
            let notification = permission(&body, "demo");
            assert_eq!(labels(&notification), ["Negar"], "{}", body.tool);
            assert!(notification.body.contains(CUT_NOTICE));
            assert!(can_approve(&body));
        }
    }

    #[test]
    fn claude_write_and_edit_keep_their_excerpt_and_buttons() {
        let long = "p".repeat(TERMINAL_ONLY_LIMIT + 1);
        for (tool, key) in [("Write", "content"), ("Edit", "new_string")] {
            let body = perm(
                tool,
                json!({ "file_path": long, key: long }),
                vec![suggestion()],
            );
            assert_eq!(
                labels(&permission(&body, "demo")),
                ["Aprovar", "Negar", "Sempre permitir"]
            );
            assert!(permission_plain(&body).contains('…'));
            assert!(!terminal_only(&body));
        }
    }
}
