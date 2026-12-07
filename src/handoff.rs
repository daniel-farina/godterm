use std::collections::HashMap;
use std::fs;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use crate::harness::Harness;
use crate::sessions::lossy_lines;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    pub user: String,
    pub assistant: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallSummary {
    pub name: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichTurn {
    pub user: String,
    pub assistant: Option<String>,
    pub thinking: Option<String>,
    pub tools: Vec<String>,
    pub tool_calls: Vec<ToolCallSummary>,
}

impl RichTurn {
    fn new(user: String, assistant: Option<String>) -> Self {
        Self {
            user,
            assistant,
            thinking: None,
            tools: vec![],
            tool_calls: vec![],
        }
    }
}

#[derive(Debug, Clone)]
pub struct SourceContext<'a> {
    pub harness: Harness,
    pub account_label: &'a str,
    pub config_dir: &'a Path,
    pub cwd: &'a Path,
    pub tab_name: &'a str,
    pub session_id: Option<&'a str>,
    pub screen: &'a str,
}

#[derive(Debug, Clone)]
pub struct Handoff {
    pub file: PathBuf,
    pub prompt: String,
    pub turns: usize,
}

const MAX_FILE_TURNS: usize = 40;
const MAX_FILE_CHARS: usize = 64_000;
const MAX_INLINE_TURNS: usize = 6;
const MAX_INLINE_CHARS: usize = 4_800;

pub fn source_transcript(
    harness: Harness,
    config_dir: &Path,
    cwd: &Path,
    session_id: &str,
) -> Option<PathBuf> {
    type Key = (&'static str, PathBuf, PathBuf, String);
    static PATH_CACHE: OnceLock<Mutex<HashMap<Key, (Instant, Option<PathBuf>)>>> = OnceLock::new();
    let cache = PATH_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key: Key = (
        harness.name(),
        config_dir.to_path_buf(),
        cwd.to_path_buf(),
        session_id.to_string(),
    );
    if let Ok(guard) = cache.lock() {
        if let Some((at, hit)) = guard.get(&key) {
            let ttl = if hit.is_some() {
                Duration::from_secs(15)
            } else {
                Duration::from_secs(4)
            };
            if at.elapsed() < ttl {
                if let Some(p) = hit {
                    if p.is_file() {
                        return Some(p.clone());
                    }
                } else {
                    return None;
                }
            }
        }
    }

    let found = source_transcript_uncached(harness, config_dir, cwd, session_id);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() > 256 {
            guard.clear();
        }
        guard.insert(key, (Instant::now(), found.clone()));
    }
    found
}

fn source_transcript_uncached(
    harness: Harness,
    config_dir: &Path,
    cwd: &Path,
    session_id: &str,
) -> Option<PathBuf> {
    match harness {
        Harness::Claude | Harness::Qwen => {
            let guess = config_dir
                .join("projects")
                .join(crate::state::encode_project_dir(cwd))
                .join(format!("{session_id}.jsonl"));
            if guess.is_file() {
                return Some(guess);
            }
            let projects = fs::read_dir(config_dir.join("projects")).ok()?;
            projects
                .flatten()
                .map(|p| p.path().join(format!("{session_id}.jsonl")))
                .find(|p| p.is_file())
        }
        Harness::Grok => find_grok_session_dir(config_dir, session_id)
            .map(|d| d.join("chat_history.jsonl"))
            .filter(|p| p.is_file()),
        Harness::Antigravity => {
            let p = crate::antigravity::transcript_of(config_dir, session_id);
            p.is_file().then_some(p)
        }
        Harness::Codex => crate::session_other::list_codex(config_dir)
            .into_iter()
            .find(|p| {
                p.file_name()
                    .and_then(|f| f.to_str())
                    .is_some_and(|f| f.contains(session_id))
            }),
        Harness::Cursor => {
            if let Some((_, dir)) = crate::cursor::find_chat_dir(config_dir, session_id) {
                let m = dir.join("meta.json");
                if m.is_file() {
                    return Some(m);
                }
            }
            crate::session_other::list_cursor(config_dir)
                .into_iter()
                .find(|p| {
                    p.file_stem().and_then(|f| f.to_str()) == Some(session_id)
                        || p.parent()
                            .and_then(|d| d.file_name())
                            .and_then(|f| f.to_str())
                            == Some(session_id)
                })
        }
        Harness::OpenCode => None,
    }
}

pub fn find_grok_session_dir(home: &Path, session_id: &str) -> Option<PathBuf> {
    let dirs = fs::read_dir(home.join("sessions")).ok()?;
    for d in dirs.flatten() {
        let cand = d.path().join(session_id);
        if cand.join("summary.json").is_file() || cand.join("chat_history.jsonl").is_file() {
            return Some(cand);
        }
    }
    None
}

pub fn read_exchanges(harness: Harness, path: &Path, max_turns: usize) -> Vec<Exchange> {
    let mut out = match harness {
        Harness::Claude | Harness::Qwen => crate::sessions::recent_turns(path, max_turns)
            .into_iter()
            .map(|t| Exchange {
                user: t.user,
                assistant: t.reply.filter(|r| !r.trim().is_empty()),
            })
            .collect(),
        Harness::Grok => read_grok_turns(path),
        Harness::Antigravity => read_antigravity_turns(path),
        Harness::Codex => read_codex_turns(path),
        Harness::Cursor => read_cursor_turns(path),
        Harness::OpenCode => vec![],
    };
    if out.len() > max_turns {
        out = out.split_off(out.len() - max_turns);
    }
    out
}

fn value_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => {
            let t = s.trim();
            (!t.is_empty()).then(|| t.to_string())
        }
        Value::Array(a) => {
            let parts: Vec<&str> = a
                .iter()
                .filter(|b| {
                    b.get("type")
                        .and_then(Value::as_str)
                        .is_none_or(|t| t == "text" || t == "output_text" || t == "input_text")
                })
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            (!parts.is_empty()).then(|| parts.join("\n"))
        }
        _ => None,
    }
}

fn read_grok_turns(path: &Path) -> Vec<Exchange> {
    let Ok(f) = fs::File::open(path) else {
        return vec![];
    };
    let mut turns: Vec<Exchange> = vec![];
    for line in lossy_lines(BufReader::new(f)) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match v.get("type").and_then(Value::as_str) {
            Some("user") => {
                if v.get("synthetic_reason")
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.is_empty())
                {
                    continue;
                }
                if let Some(t) = value_text(&v["content"]).filter(|s| !s.starts_with('<')) {
                    turns.push(Exchange {
                        user: t,
                        assistant: None,
                    });
                }
            }
            Some("assistant") => {
                if let Some(reply) = value_text(&v["content"]) {
                    if let Some(last) = turns.last_mut() {
                        last.assistant = Some(reply);
                    }
                }
            }
            _ => {}
        }
    }
    turns
}

fn read_antigravity_turns(path: &Path) -> Vec<Exchange> {
    let Ok(f) = fs::File::open(path) else {
        return vec![];
    };
    let mut turns: Vec<Exchange> = vec![];
    for line in lossy_lines(BufReader::new(f)) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match v.get("type").and_then(Value::as_str) {
            Some("USER_INPUT") => {
                if let Some(t) = v["content"]
                    .as_str()
                    .and_then(crate::antigravity::user_text)
                {
                    turns.push(Exchange {
                        user: t,
                        assistant: None,
                    });
                }
            }
            Some("PLANNER_RESPONSE") => {
                if let Some(reply) = value_text(&v["content"]) {
                    if let Some(last) = turns.last_mut() {
                        last.assistant = Some(reply);
                    }
                }
            }
            _ => {}
        }
    }
    turns
}

fn read_codex_turns(path: &Path) -> Vec<Exchange> {
    let Ok(f) = fs::File::open(path) else {
        return vec![];
    };
    let mut turns: Vec<Exchange> = vec![];
    let mut fallback: Vec<Exchange> = vec![];
    for line in lossy_lines(BufReader::new(f)) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let p = &v["payload"];
        match v.get("type").and_then(Value::as_str) {
            Some("event_msg") => match p.get("type").and_then(Value::as_str) {
                Some("user_message") => {
                    if let Some(t) = p["message"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        turns.push(Exchange {
                            user: t.to_string(),
                            assistant: None,
                        });
                    }
                }
                Some("agent_message") => {
                    if let Some(t) = p["message"]
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        if let Some(last) = turns.last_mut() {
                            last.assistant = Some(t.to_string());
                        }
                    }
                }
                _ => {}
            },
            Some("response_item") if p.get("type").and_then(Value::as_str) == Some("message") => {
                match p.get("role").and_then(Value::as_str) {
                    Some("user") => {
                        if let Some(t) = value_text(&p["content"]).filter(|s| !s.starts_with('<')) {
                            fallback.push(Exchange {
                                user: t,
                                assistant: None,
                            });
                        }
                    }
                    Some("assistant") => {
                        if let Some(t) = value_text(&p["content"]) {
                            if let Some(last) = fallback.last_mut() {
                                last.assistant = Some(t);
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    if turns.is_empty() {
        fallback
    } else {
        turns
    }
}

fn hex_decode(hex: &str) -> Option<Vec<u8>> {
    let bytes = hex.trim().as_bytes();
    if bytes.len() % 2 != 0 {
        return None;
    }
    let val = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        out.push((val(pair[0])? << 4) | val(pair[1])?);
    }
    Some(out)
}

fn read_cursor_chat_rich(meta_or_db: &Path) -> Vec<RichTurn> {
    let dir = if meta_or_db
        .file_name()
        .is_some_and(|f| f == "meta.json" || f == "store.db")
    {
        meta_or_db.parent().unwrap_or(meta_or_db)
    } else {
        meta_or_db
    };
    let db = dir.join("store.db");
    let mut turns: Vec<RichTurn> = vec![];
    if db.is_file() {
        if let Ok(out) = std::process::Command::new("sqlite3")
            .args([
                "-readonly",
                &db.to_string_lossy(),
                "SELECT hex(data) FROM blobs ORDER BY rowid ASC;",
            ])
            .output()
        {
            let stdout = String::from_utf8_lossy(&out.stdout);
            for line in stdout.lines() {
                let h = line.trim();
                // JSON blobs always start with '{' == 0x7b ("7B" / "7b")
                if !(h.starts_with("7B") || h.starts_with("7b")) {
                    continue;
                }
                let Some(bytes) = hex_decode(h) else {
                    continue;
                };
                let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
                    continue;
                };
                match v["role"].as_str() {
                    Some("user") => {
                        if let Some(raw) = value_text(&v["content"]) {
                            if let Some(clean) = crate::session_other::clean_cursor_prompt(&raw) {
                                turns.push(RichTurn::new(clean, None));
                            }
                        }
                    }
                    Some("assistant") => {
                        if let Some(arr) = v["content"].as_array() {
                            for item in arr {
                                if item["type"].as_str() == Some("tool-call") {
                                    if let Some(tn) =
                                        item["toolName"].as_str().or_else(|| item["name"].as_str())
                                    {
                                        if let Some(last) = turns.last_mut() {
                                            push_tool_call(
                                                last,
                                                tn,
                                                item.get("args").or_else(|| item.get("input")),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                        if let Some(reply) = value_text(&v["content"]) {
                            if let Some(last) = turns.last_mut() {
                                match &mut last.assistant {
                                    Some(existing) if !existing.contains(&reply) => {
                                        existing.push_str("\n\n");
                                        existing.push_str(&reply);
                                    }
                                    None => last.assistant = Some(reply),
                                    _ => {}
                                }
                            }
                        }
                    }
                    Some("tool") => {
                        if let Some(arr) = v["content"].as_array() {
                            for item in arr {
                                if let Some(tn) = item["toolName"].as_str() {
                                    if let Some(last) = turns.last_mut() {
                                        let short: String =
                                            tn.rsplit(':').next().unwrap_or(tn).into();
                                        if last.tools.last() != Some(&short) {
                                            last.tools.push(short);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if turns.is_empty() {
        if let Ok(bytes) = fs::read(dir.join("prompt_history.json")) {
            if let Ok(prompts) = serde_json::from_slice::<Vec<String>>(&bytes) {
                for p in prompts {
                    let p = p.trim();
                    if !p.is_empty() {
                        turns.push(RichTurn::new(p.to_string(), None));
                    }
                }
            }
        }
    }
    turns
}

fn read_cursor_rich(path: &Path) -> Vec<RichTurn> {
    if path
        .file_name()
        .is_some_and(|f| f == "meta.json" || f == "store.db")
    {
        return read_cursor_chat_rich(path);
    }
    read_cursor_turns_jsonl(path)
        .into_iter()
        .map(|e| RichTurn::new(e.user, e.assistant))
        .collect()
}

fn read_cursor_turns(path: &Path) -> Vec<Exchange> {
    if path
        .file_name()
        .is_some_and(|f| f == "meta.json" || f == "store.db")
    {
        return read_cursor_chat_rich(path)
            .into_iter()
            .map(|r| Exchange {
                user: r.user,
                assistant: r.assistant,
            })
            .collect();
    }
    read_cursor_turns_jsonl(path)
}

fn read_cursor_turns_jsonl(path: &Path) -> Vec<Exchange> {
    let Ok(f) = fs::File::open(path) else {
        return vec![];
    };
    let mut turns: Vec<Exchange> = vec![];
    for line in lossy_lines(BufReader::new(f)) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let role = v["role"].as_str().or_else(|| v["message"]["role"].as_str());
        let content = if v["message"]["content"].is_null() {
            &v["content"]
        } else {
            &v["message"]["content"]
        };
        match role {
            Some("user") => {
                if let Some(raw) = value_text(content) {
                    if let Some(clean) = crate::session_other::clean_cursor_prompt(&raw) {
                        turns.push(Exchange {
                            user: clean,
                            assistant: None,
                        });
                    }
                }
            }
            Some("assistant") => {
                if let Some(reply) = value_text(content) {
                    if let Some(last) = turns.last_mut() {
                        last.assistant = Some(reply);
                    }
                }
            }
            _ => {}
        }
    }
    turns
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max.saturating_sub(14)).collect();
    format!("{head}\n...[truncated]")
}

fn clean_screen(screen: &str) -> String {
    let lines: Vec<&str> = screen
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .collect();
    let start = lines.len().saturating_sub(80);
    lines[start..].join("\n")
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
        if out.len() >= 32 {
            break;
        }
    }
    let s = out.trim_matches('-').to_string();
    if s.is_empty() {
        "session".into()
    } else {
        s
    }
}

pub fn create_handoff(src: &SourceContext<'_>, target_harness: Harness) -> anyhow::Result<Handoff> {
    let transcript_path = src
        .session_id
        .and_then(|id| source_transcript(src.harness, src.config_dir, src.cwd, id));
    let exchanges = transcript_path
        .as_deref()
        .map(|p| read_exchanges(src.harness, p, MAX_FILE_TURNS))
        .unwrap_or_default();
    let screen_tail = clean_screen(src.screen);

    let dir = crate::config::app_home().join("handoffs");
    fs::create_dir_all(&dir)?;
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_millis())
        .unwrap_or(0);
    let file = dir.join(format!("{ts}-{unique:03}-{}.md", slug(src.tab_name)));

    let mut md = String::new();
    md.push_str(&format!("# Conversation Handoff: {}\n\n", src.tab_name));
    md.push_str(&format!(
        "- **From**: {} ({})\n",
        src.harness.label(),
        src.account_label
    ));
    md.push_str(&format!("- **To**: {}\n", target_harness.label()));
    md.push_str(&format!("- **Project folder**: `{}`\n", src.cwd.display()));
    if let Some(id) = src.session_id {
        md.push_str(&format!("- **Source session id**: `{id}`\n"));
    }
    if let Some(p) = &transcript_path {
        md.push_str(&format!("- **Source transcript**: `{}`\n", p.display()));
    }
    md.push_str("\n---\n\n");

    if !exchanges.is_empty() {
        let mut total = 0usize;
        let mut blocks: Vec<String> = vec![];
        for (idx, ex) in exchanges.iter().enumerate().rev() {
            let mut b = format!("## Turn {}\n\n### User\n{}\n\n", idx + 1, ex.user.trim());
            if let Some(reply) = &ex.assistant {
                b.push_str(&format!("### Assistant\n{}\n\n", reply.trim()));
            }
            if total + b.len() > MAX_FILE_CHARS && !blocks.is_empty() {
                break;
            }
            total += b.len();
            blocks.push(b);
        }
        blocks.reverse();
        for b in blocks {
            md.push_str(&b);
        }
    } else if !screen_tail.is_empty() {
        md.push_str("## Recent Terminal Output\n\n```\n");
        md.push_str(&truncate_chars(&screen_tail, 12_000));
        md.push_str("\n```\n");
    } else {
        md.push_str("_No prior conversation turns were recorded yet._\n");
    }

    crate::config::write_private(&file, &md)?;

    let mut prompt = String::new();
    prompt.push_str(&format!(
        "This conversation was moved from {} ({}) in {}.",
        src.harness.label(),
        src.account_label,
        src.cwd.display()
    ));
    prompt.push_str(&format!(
        "\nFull handoff transcript saved at: {}",
        file.display()
    ));
    if let Some(p) = &transcript_path {
        prompt.push_str(&format!("\nOriginal transcript: {}", p.display()));
    }

    if !exchanges.is_empty() {
        let recent_start = exchanges.len().saturating_sub(MAX_INLINE_TURNS);
        let mut inline_blocks: Vec<String> = vec![];
        let mut used = 0usize;
        for ex in exchanges[recent_start..].iter().rev() {
            let mut block = format!("User: {}", truncate_chars(ex.user.trim(), 900));
            if let Some(reply) = &ex.assistant {
                block.push_str(&format!(
                    "\nAssistant: {}",
                    truncate_chars(reply.trim(), 1_400)
                ));
            }
            if used + block.len() > MAX_INLINE_CHARS && !inline_blocks.is_empty() {
                break;
            }
            used += block.len();
            inline_blocks.push(block);
        }
        inline_blocks.reverse();
        prompt.push_str("\n\nRecent conversation context:\n\n");
        prompt.push_str(&inline_blocks.join("\n\n"));
        if exchanges.len() > inline_blocks.len() {
            prompt.push_str(&format!(
                "\n\n({} earlier turns are in the handoff file above if you need them.)",
                exchanges.len() - inline_blocks.len()
            ));
        }
    } else if !screen_tail.is_empty() {
        prompt.push_str("\n\nRecent terminal screen:\n");
        prompt.push_str(&truncate_chars(&screen_tail, 2_500));
    }

    prompt.push_str(
        "\n\nContinue this conversation seamlessly from where it left off. Briefly confirm you have the context and state the current status or next step without repeating already-completed work.",
    );

    Ok(Handoff {
        file,
        prompt,
        turns: exchanges.len(),
    })
}

/// UTF-8-safe progressive backward tail reader: seeks near EOF, snaps to the
/// first raw `0x0A` newline byte before UTF-8 decoding so multi-byte characters
/// and JSON lines never split across chunk boundaries.
pub fn read_tail_lines(path: &Path, max_bytes: usize) -> Vec<String> {
    let Ok(mut f) = fs::File::open(path) else {
        return vec![];
    };
    let Ok(len) = f.metadata().map(|m| m.len()) else {
        return vec![];
    };
    if len == 0 {
        return vec![];
    }
    let start = len.saturating_sub(max_bytes as u64);
    if start > 0 && f.seek(SeekFrom::Start(start)).is_err() {
        return vec![];
    }
    let mut buf = Vec::with_capacity((len - start) as usize);
    if f.read_to_end(&mut buf).is_err() {
        return vec![];
    }
    let slice = if start > 0 {
        match buf.iter().position(|&b| b == b'\n') {
            Some(pos) => &buf[pos + 1..],
            None => return vec![],
        }
    } else {
        &buf[..]
    };
    String::from_utf8_lossy(slice)
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn short_tool_name(name: &str) -> &str {
    let n = name.trim();
    n.strip_prefix("default_api:")
        .or_else(|| n.rsplit_once("__").map(|(_, tail)| tail))
        .unwrap_or(n)
}

fn compact_path_detail(raw: &str) -> String {
    let trimmed = raw.trim();
    let parts: Vec<&str> = trimmed.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 {
        format!("{}/{}", parts[parts.len() - 2], parts[parts.len() - 1])
    } else {
        trimmed.to_string()
    }
}

fn truncate_inline(s: &str, max_chars: usize) -> String {
    let line = s
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .trim();
    let mut chars = line.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", head.trim_end())
    } else {
        head
    }
}

fn summarize_tool_input(input: Option<&Value>) -> Option<String> {
    let val = input?;
    // Handle JSON-encoded string arguments (e.g. OpenAI/Grok tool calls)
    let parsed_owned;
    let obj = if let Some(o) = val.as_object() {
        o
    } else if let Some(s) = val.as_str() {
        if let Ok(Value::Object(o)) = serde_json::from_str::<Value>(s) {
            parsed_owned = o;
            &parsed_owned
        } else {
            let t = truncate_inline(s, 72);
            return (!t.is_empty()).then_some(t);
        }
    } else {
        return None;
    };

    for key in [
        "file_path",
        "path",
        "Path",
        "TargetFile",
        "AbsolutePath",
        "SearchPath",
        "DirectoryPath",
    ] {
        if let Some(s) = obj
            .get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            return Some(compact_path_detail(s));
        }
    }
    for key in [
        "command",
        "CommandLine",
        "cmd",
        "toolSummary",
        "description",
    ] {
        if let Some(s) = obj
            .get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            return Some(truncate_inline(s, 72));
        }
    }
    for key in [
        "pattern", "query", "Query", "glob", "url", "Url", "target", "tab",
    ] {
        if let Some(s) = obj
            .get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
        {
            return Some(truncate_inline(s, 64));
        }
    }
    for (_, v) in obj {
        if let Some(s) = v.as_str().filter(|s| !s.trim().is_empty()) {
            return Some(truncate_inline(s, 64));
        }
    }
    None
}

fn push_tool_call(turn: &mut RichTurn, name: &str, input: Option<&Value>) {
    let short = short_tool_name(name);
    if short.is_empty() || turn.tools.len() >= 40 {
        return;
    }
    turn.tools.push(short.to_string());
    turn.tool_calls.push(ToolCallSummary {
        name: short.to_string(),
        detail: summarize_tool_input(input),
    });
}

fn append_thinking(slot: &mut Option<String>, piece: &str) {
    let trimmed = piece.trim();
    if trimmed.is_empty() {
        return;
    }
    const MAX_THINKING_CHARS: usize = 6000;
    match slot {
        Some(prev) => {
            if prev.ends_with(trimmed) {
                return;
            }
            if !prev.is_empty() {
                prev.push_str("\n\n");
            }
            prev.push_str(trimmed);
            if prev.chars().count() > MAX_THINKING_CHARS {
                let keep: String = prev
                    .chars()
                    .rev()
                    .take(MAX_THINKING_CHARS)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                *prev = format!("…{}", keep.trim_start());
            }
        }
        None => {
            let mut s = trimmed.to_string();
            if s.chars().count() > MAX_THINKING_CHARS {
                let keep: String = s
                    .chars()
                    .rev()
                    .take(MAX_THINKING_CHARS)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                s = format!("…{}", keep.trim_start());
            }
            *slot = Some(s);
        }
    }
}

fn ensure_turn_mut(turns: &mut Vec<RichTurn>) -> &mut RichTurn {
    if turns.is_empty() {
        turns.push(RichTurn::new(String::new(), None));
    }
    turns.last_mut().unwrap()
}

fn parse_claude_rich(lines: &[String]) -> Vec<RichTurn> {
    let mut turns: Vec<RichTurn> = vec![];
    for line in lines {
        if !line.contains("\"user\"") && !line.contains("\"assistant\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let ty = v.get("type").and_then(Value::as_str).unwrap_or("");
        let msg = &v["message"];
        match ty {
            "user" => {
                if v.get("isMeta").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                if let Some(t) = value_text(&msg["content"])
                    .filter(|s| !s.starts_with('<') && !s.starts_with("[Request interrupted"))
                {
                    turns.push(RichTurn::new(t, None));
                }
            }
            "assistant" => {
                if let Some(arr) = msg["content"].as_array() {
                    let mut texts: Vec<&str> = vec![];
                    for b in arr {
                        match b.get("type").and_then(Value::as_str) {
                            Some("thinking") => {
                                if let Some(th) = b
                                    .get("thinking")
                                    .or_else(|| b.get("text"))
                                    .and_then(Value::as_str)
                                {
                                    let last = ensure_turn_mut(&mut turns);
                                    append_thinking(&mut last.thinking, th);
                                }
                            }
                            Some("text") => {
                                if let Some(t) =
                                    b.get("text").and_then(Value::as_str).map(str::trim)
                                {
                                    if !t.is_empty() {
                                        texts.push(t);
                                    }
                                }
                            }
                            Some("tool_use") => {
                                if let Some(name) = b.get("name").and_then(Value::as_str) {
                                    let last = ensure_turn_mut(&mut turns);
                                    push_tool_call(last, name, b.get("input"));
                                }
                            }
                            _ => {}
                        }
                    }
                    if !texts.is_empty() {
                        let joined = texts.join("\n\n");
                        let last = ensure_turn_mut(&mut turns);
                        match &mut last.assistant {
                            Some(prev) if !prev.ends_with(&joined) => {
                                prev.push_str("\n\n");
                                prev.push_str(&joined);
                            }
                            None => last.assistant = Some(joined),
                            _ => {}
                        }
                    }
                } else if let Some(t) = value_text(&msg["content"]) {
                    let last = ensure_turn_mut(&mut turns);
                    last.assistant = Some(t);
                }
            }
            _ => {}
        }
    }
    turns
}

fn parse_antigravity_rich(lines: &[String]) -> Vec<RichTurn> {
    let mut turns: Vec<RichTurn> = vec![];
    for line in lines {
        if !line.contains("USER_INPUT") && !line.contains("PLANNER_RESPONSE") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match v.get("type").and_then(Value::as_str) {
            Some("USER_INPUT") => {
                if let Some(t) = v["content"]
                    .as_str()
                    .and_then(crate::antigravity::user_text)
                {
                    turns.push(RichTurn::new(t, None));
                }
            }
            Some("PLANNER_RESPONSE") => {
                if let Some(th) = v.get("thinking").and_then(Value::as_str) {
                    let last = ensure_turn_mut(&mut turns);
                    append_thinking(&mut last.thinking, th);
                }
                if let Some(tcs) = v.get("tool_calls").and_then(Value::as_array) {
                    let last = ensure_turn_mut(&mut turns);
                    for tc in tcs {
                        if let Some(name) = tc.get("name").and_then(Value::as_str) {
                            push_tool_call(
                                last,
                                name,
                                tc.get("args").or_else(|| tc.get("arguments")),
                            );
                        }
                    }
                }
                if let Some(reply) = value_text(&v["content"]) {
                    let last = ensure_turn_mut(&mut turns);
                    last.assistant = Some(reply);
                }
            }
            _ => {}
        }
    }
    turns
}

fn parse_grok_rich(lines: &[String]) -> Vec<RichTurn> {
    let mut turns: Vec<RichTurn> = vec![];
    for line in lines {
        if !line.contains("\"user\"") && !line.contains("\"assistant\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match v.get("type").and_then(Value::as_str) {
            Some("user") => {
                if v.get("synthetic_reason")
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.is_empty())
                {
                    continue;
                }
                if let Some(t) = value_text(&v["content"]).filter(|s| !s.starts_with('<')) {
                    turns.push(RichTurn::new(t, None));
                }
            }
            Some("assistant") => {
                if let Some(th) = v
                    .get("reasoning_content")
                    .or_else(|| v.get("thinking"))
                    .and_then(Value::as_str)
                {
                    let last = ensure_turn_mut(&mut turns);
                    append_thinking(&mut last.thinking, th);
                }
                if let Some(tcs) = v.get("tool_calls").and_then(Value::as_array) {
                    let last = ensure_turn_mut(&mut turns);
                    for tc in tcs {
                        let name = tc
                            .get("name")
                            .or_else(|| tc.get("function").and_then(|f| f.get("name")))
                            .and_then(Value::as_str);
                        let args = tc
                            .get("arguments")
                            .or_else(|| tc.get("args"))
                            .or_else(|| tc.get("function").and_then(|f| f.get("arguments")));
                        if let Some(n) = name {
                            push_tool_call(last, n, args);
                        }
                    }
                }
                if let Some(reply) = value_text(&v["content"]) {
                    let last = ensure_turn_mut(&mut turns);
                    last.assistant = Some(reply);
                }
            }
            _ => {}
        }
    }
    turns
}

fn summarize_apply_patch(input: &str) -> Option<String> {
    for line in input.lines() {
        let t = line.trim();
        for prefix in ["*** Update File: ", "*** Add File: ", "*** Delete File: "] {
            if let Some(rest) = t.strip_prefix(prefix) {
                let cleaned = rest.trim();
                if !cleaned.is_empty() {
                    return Some(compact_path_detail(cleaned));
                }
            }
        }
    }
    None
}

fn parse_codex_rich(lines: &[String]) -> Vec<RichTurn> {
    let mut turns: Vec<RichTurn> = vec![];
    for line in lines {
        if !line.contains("\"event_msg\"") && !line.contains("\"response_item\"") {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let ty = v.get("type").and_then(Value::as_str).unwrap_or("");
        let payload = &v["payload"];
        let pty = payload.get("type").and_then(Value::as_str).unwrap_or("");
        match (ty, pty) {
            ("event_msg", "user_message") => {
                if let Some(msg) = payload
                    .get("message")
                    .and_then(Value::as_str)
                    .map(str::trim)
                {
                    if !msg.is_empty() {
                        turns.push(RichTurn::new(msg.to_string(), None));
                    }
                }
            }
            ("event_msg", "agent_message") => {
                if let Some(msg) = payload
                    .get("message")
                    .and_then(Value::as_str)
                    .map(str::trim)
                {
                    if !msg.is_empty() {
                        let last = ensure_turn_mut(&mut turns);
                        match &mut last.assistant {
                            Some(prev) if !prev.ends_with(msg) => {
                                prev.push_str("\n\n");
                                prev.push_str(msg);
                            }
                            None => last.assistant = Some(msg.to_string()),
                            _ => {}
                        }
                    }
                }
            }
            ("event_msg", "task_complete") => {
                if let Some(msg) = payload
                    .get("last_agent_message")
                    .and_then(Value::as_str)
                    .map(str::trim)
                {
                    if !msg.is_empty() {
                        let last = ensure_turn_mut(&mut turns);
                        match &mut last.assistant {
                            Some(prev) if !prev.contains(msg) => {
                                prev.push_str("\n\n");
                                prev.push_str(msg);
                            }
                            None => last.assistant = Some(msg.to_string()),
                            _ => {}
                        }
                    }
                }
            }
            ("event_msg", "web_search_end") => {
                let last = ensure_turn_mut(&mut turns);
                let q = payload.get("query").and_then(Value::as_str);
                let detail = q.map(|s| truncate_inline(s, 64));
                if last.tools.len() < 40 {
                    last.tools.push("web_search".to_string());
                    last.tool_calls.push(ToolCallSummary {
                        name: "web_search".to_string(),
                        detail,
                    });
                }
            }
            ("event_msg", "mcp_tool_call_end") => {
                let inv = &payload["invocation"];
                if let Some(tool) = inv.get("tool").and_then(Value::as_str) {
                    let last = ensure_turn_mut(&mut turns);
                    push_tool_call(last, tool, inv.get("arguments"));
                }
            }
            ("response_item", "reasoning") => {
                let last = ensure_turn_mut(&mut turns);
                if let Some(arr) = payload.get("summary").and_then(Value::as_array) {
                    for s in arr {
                        if let Some(txt) = s.get("text").and_then(Value::as_str) {
                            append_thinking(&mut last.thinking, txt);
                        }
                    }
                }
                if let Some(arr) = payload.get("content").and_then(Value::as_array) {
                    for c in arr {
                        if let Some(txt) = c.get("text").and_then(Value::as_str) {
                            append_thinking(&mut last.thinking, txt);
                        }
                    }
                }
            }
            ("response_item", "function_call") => {
                if let Some(name) = payload.get("name").and_then(Value::as_str) {
                    let last = ensure_turn_mut(&mut turns);
                    push_tool_call(last, name, payload.get("arguments"));
                }
            }
            ("response_item", "custom_tool_call") => {
                if let Some(name) = payload.get("name").and_then(Value::as_str) {
                    let last = ensure_turn_mut(&mut turns);
                    let detail = payload
                        .get("input")
                        .and_then(Value::as_str)
                        .and_then(|raw| {
                            if name == "apply_patch" {
                                summarize_apply_patch(raw)
                            } else {
                                Some(truncate_inline(raw, 64))
                            }
                        });
                    if last.tools.len() < 40 {
                        let short = short_tool_name(name).to_string();
                        last.tools.push(short.clone());
                        last.tool_calls.push(ToolCallSummary {
                            name: short,
                            detail,
                        });
                    }
                }
            }
            ("response_item", "message") => {
                let role = payload.get("role").and_then(Value::as_str).unwrap_or("");
                if role == "assistant" {
                    if let Some(t) = value_text(&payload["content"]) {
                        let last = ensure_turn_mut(&mut turns);
                        if last.assistant.is_none() {
                            last.assistant = Some(t);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    turns
}

pub fn find_opencode_db(config_dir: &Path) -> Option<PathBuf> {
    let candidates = [
        config_dir.join("opencode.db"),
        config_dir.join(".local/share/opencode/opencode.db"),
        crate::config::home_dir().join(".local/share/opencode/opencode.db"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

fn sql_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub fn read_opencode_rich(
    db_path: &Path,
    session_id: Option<&str>,
    cwd: Option<&Path>,
) -> Vec<RichTurn> {
    if !db_path.is_file() {
        return vec![];
    }
    let resolved_sid: Option<String> =
        if let Some(sid) = session_id.filter(|s| !s.trim().is_empty()) {
            Some(sid.trim().to_string())
        } else if let Some(dir) = cwd {
            let dir_str = dir.to_string_lossy();
            let q = format!(
                "SELECT id FROM session WHERE directory = {} ORDER BY time_updated DESC LIMIT 1;",
                sql_quote(&dir_str)
            );
            std::process::Command::new("sqlite3")
                .args(["-readonly", &db_path.to_string_lossy(), &q])
                .output()
                .ok()
                .and_then(|o| {
                    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    (!s.is_empty()).then_some(s)
                })
        } else {
            None
        };

    let Some(sid) = resolved_sid else {
        return vec![];
    };

    let sql = format!(
        "SELECT m.id, hex(m.data), COALESCE(hex(p.data), '') \
         FROM message m \
         LEFT JOIN part p ON p.message_id = m.id \
         WHERE m.session_id = {} \
         ORDER BY m.time_created ASC, m.id ASC, p.time_created ASC, p.id ASC;",
        sql_quote(&sid)
    );
    let Ok(out) = std::process::Command::new("sqlite3")
        .args([
            "-readonly",
            "-separator",
            "\t",
            &db_path.to_string_lossy(),
            &sql,
        ])
        .output()
    else {
        return vec![];
    };

    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut turns: Vec<RichTurn> = vec![];
    let mut last_user_msg_id = String::new();

    for line in stdout.lines() {
        let mut cols = line.split('\t');
        let Some(msg_id) = cols.next() else { continue };
        let Some(msg_hex) = cols.next() else { continue };
        let part_hex = cols.next().unwrap_or("");
        let Some(msg_bytes) = hex_decode(msg_hex.trim()) else {
            continue;
        };
        let Ok(msg_v) = serde_json::from_slice::<Value>(&msg_bytes) else {
            continue;
        };
        let role = msg_v.get("role").and_then(Value::as_str).unwrap_or("");

        let part_v: Option<Value> = (!part_hex.trim().is_empty())
            .then(|| hex_decode(part_hex.trim()))
            .flatten()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());

        match role {
            "user" => {
                if let Some(pv) = &part_v {
                    if pv.get("type").and_then(Value::as_str) == Some("text") {
                        if let Some(t) = pv.get("text").and_then(Value::as_str).map(str::trim) {
                            if !t.is_empty() {
                                if last_user_msg_id != msg_id {
                                    last_user_msg_id = msg_id.to_string();
                                    turns.push(RichTurn::new(t.to_string(), None));
                                } else if let Some(last) = turns.last_mut() {
                                    last.user.push('\n');
                                    last.user.push_str(t);
                                }
                            }
                        }
                    }
                }
            }
            "assistant" => {
                if let Some(pv) = &part_v {
                    match pv.get("type").and_then(Value::as_str) {
                        Some("reasoning") => {
                            if let Some(th) = pv.get("text").and_then(Value::as_str) {
                                let last = ensure_turn_mut(&mut turns);
                                append_thinking(&mut last.thinking, th);
                            }
                        }
                        Some("tool") => {
                            if let Some(tool_name) = pv.get("tool").and_then(Value::as_str) {
                                let last = ensure_turn_mut(&mut turns);
                                let input = pv.get("state").and_then(|s| s.get("input"));
                                push_tool_call(last, tool_name, input);
                            }
                        }
                        Some("text") => {
                            if let Some(t) = pv.get("text").and_then(Value::as_str).map(str::trim) {
                                if !t.is_empty() {
                                    let last = ensure_turn_mut(&mut turns);
                                    match &mut last.assistant {
                                        Some(prev) if !prev.ends_with(t) => {
                                            prev.push_str("\n\n");
                                            prev.push_str(t);
                                        }
                                        None => last.assistant = Some(t.to_string()),
                                        _ => {}
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    turns
}

pub fn read_opencode_rich_page(
    db_path: &Path,
    session_id: Option<&str>,
    cwd: Option<&Path>,
    offset: usize,
    limit: usize,
) -> RichTurnPage {
    let limit = limit.clamp(1, 80);
    let all = read_opencode_rich(db_path, session_id, cwd);
    let total = all.len();
    let end = total.saturating_sub(offset);
    let start = end.saturating_sub(limit);
    let slice = if start < end {
        all[start..end].to_vec()
    } else {
        Vec::new()
    };
    RichTurnPage {
        has_more: start > 0,
        next_offset: offset.saturating_add(slice.len()),
        total,
        turns: slice,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichTurnPage {
    pub turns: Vec<RichTurn>,
    pub total: usize,
    pub has_more: bool,
    pub next_offset: usize,
}

pub fn read_rich_turns(harness: Harness, path: &Path, max_turns: usize) -> Vec<RichTurn> {
    read_rich_turns_page(harness, path, 0, max_turns).turns
}

/// Read a paginated slice of turns from the end of `path`, with a bounded `(len, mtime)` cache
/// so frequent 2-3s chat polls cost ~0ms and 0 allocations when the transcript hasn't grown.
/// - `offset = 0, limit = 8` returns the newest 8 turns.
/// - `offset = 8, limit = 12` returns the 12 turns immediately preceding those 8.
pub fn read_rich_turns_page(
    harness: Harness,
    path: &Path,
    offset: usize,
    limit: usize,
) -> RichTurnPage {
    let limit = limit.clamp(1, 80);
    let need = offset.saturating_add(limit);

    let stat_target = if path.file_name().is_some_and(|f| f == "meta.json") {
        let db = path.with_file_name("store.db");
        if db.is_file() {
            db
        } else {
            path.to_path_buf()
        }
    } else {
        path.to_path_buf()
    };
    let meta = fs::metadata(&stat_target).ok();
    let file_len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta.as_ref().and_then(|m| m.modified().ok());

    type RichCacheEntry = (u64, Option<SystemTime>, usize, bool, Vec<RichTurn>);
    static RICH_CACHE: OnceLock<Mutex<HashMap<PathBuf, RichCacheEntry>>> = OnceLock::new();
    let cache = RICH_CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    let cached_all = cache.lock().ok().and_then(|guard| {
        let (clen, cmtime, cwindow, cfull, turns) = guard.get(path)?;
        if *clen == file_len
            && *cmtime == mtime
            && (*cfull || turns.len() >= need || *cwindow >= 6 * 1024 * 1024)
        {
            Some((turns.clone(), *cfull))
        } else {
            None
        }
    });

    let (all_turns, reached_start) = if let Some(hit) = cached_all {
        hit
    } else {
        // Start with a compact 256 KB tail window for initial mobile/desktop loads; expand progressively
        // up to 6 MB only when the user dynamically pages backward in history.
        let mut used_window = 0usize;
        let mut full = false;
        let parsed = match harness {
            Harness::Claude
            | Harness::Qwen
            | Harness::Antigravity
            | Harness::Grok
            | Harness::Codex => {
                let mut acc = Vec::new();
                for window in [
                    256 * 1024usize,
                    1024 * 1024,
                    3 * 1024 * 1024,
                    6 * 1024 * 1024,
                ] {
                    used_window = window;
                    let lines = read_tail_lines(path, window);
                    acc = match harness {
                        Harness::Claude | Harness::Qwen => parse_claude_rich(&lines),
                        Harness::Antigravity => parse_antigravity_rich(&lines),
                        Harness::Grok => parse_grok_rich(&lines),
                        Harness::Codex => parse_codex_rich(&lines),
                        _ => unreachable!(),
                    };
                    full = file_len <= window as u64;
                    if acc.len() >= need.saturating_add(1) || full {
                        break;
                    }
                }
                acc
            }
            Harness::Cursor => {
                full = true;
                read_cursor_rich(path)
            }
            Harness::OpenCode => {
                full = true;
                read_opencode_rich(path, None, None)
            }
        };
        if let Ok(mut guard) = cache.lock() {
            if guard.len() >= 16 {
                guard.clear();
            }
            guard.insert(
                path.to_path_buf(),
                (file_len, mtime, used_window, full, parsed.clone()),
            );
        }
        (parsed, full)
    };

    let total = all_turns.len();
    let end = total.saturating_sub(offset);
    let start = end.saturating_sub(limit);
    let slice = if start < end {
        all_turns[start..end].to_vec()
    } else {
        Vec::new()
    };
    let has_more = start > 0 || (!reached_start && end > 0);
    let next_offset = offset.saturating_add(slice.len());
    RichTurnPage {
        turns: slice,
        total,
        has_more,
        next_offset,
    }
}

fn one_line_summary(text: &str, max_chars: usize) -> Option<String> {
    let cleaned: String = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("```") && !l.starts_with("---"))
        .collect::<Vec<_>>()
        .join(" ");
    let cleaned = cleaned
        .trim_start_matches('#')
        .trim_start_matches(['*', '-', '>', ' '])
        .trim();
    if cleaned.is_empty() {
        return None;
    }
    let mut chars = cleaned.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        Some(format!("{}…", head.trim_end()))
    } else {
        Some(head)
    }
}

type PreviewCache = HashMap<PathBuf, (u64, Option<SystemTime>, Option<String>)>;

/// Returns a crisp 1-line summary of the latest turn in `path`, cached by
/// `(file_len, mtime)` so repeated web state ticks cost ~0ms.
pub fn cached_preview(harness: Harness, path: &Path) -> Option<String> {
    static CACHE: OnceLock<Mutex<PreviewCache>> = OnceLock::new();
    let stat_target = if path.file_name().is_some_and(|f| f == "meta.json") {
        let db = path.with_file_name("store.db");
        if db.is_file() {
            db
        } else {
            path.to_path_buf()
        }
    } else {
        path.to_path_buf()
    };
    let meta = fs::metadata(&stat_target).ok()?;
    let len = meta.len();
    let mtime = meta.modified().ok();

    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some((clen, cmtime, val)) = guard.get(path) {
            if *clen == len && *cmtime == mtime {
                return val.clone();
            }
        }
    }

    let turns = match harness {
        Harness::Claude | Harness::Qwen => parse_claude_rich(&read_tail_lines(path, 96 * 1024)),
        Harness::Antigravity => parse_antigravity_rich(&read_tail_lines(path, 96 * 1024)),
        Harness::Grok => parse_grok_rich(&read_tail_lines(path, 96 * 1024)),
        Harness::Cursor => read_cursor_rich(path),
        _ => read_exchanges(harness, path, 4)
            .into_iter()
            .map(|e| RichTurn::new(e.user, e.assistant))
            .collect(),
    };
    let preview = turns.last().and_then(|t| {
        t.assistant
            .as_deref()
            .and_then(|a| one_line_summary(a, 110))
            .or_else(|| one_line_summary(&t.user, 110))
    });

    if let Ok(mut guard) = cache.lock() {
        if guard.len() > 256 {
            guard.clear();
        }
        guard.insert(path.to_path_buf(), (len, mtime, preview.clone()));
    }
    preview
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::testing::LOCK as ENV_LOCK;

    #[test]
    fn extracts_grok_and_antigravity_turns() {
        let dir = std::env::temp_dir().join(format!("gt-handoff-extract-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let grok = dir.join("chat_history.jsonl");
        fs::write(
            &grok,
            concat!(
                r#"{"type":"system","content":"sys"}"#, "\n",
                r#"{"type":"user","content":[{"type":"text","text":"auto"}],"synthetic_reason":"init"}"#, "\n",
                r#"{"type":"user","content":[{"type":"text","text":"Fix login bug"}]}"#, "\n",
                r#"{"type":"assistant","content":"Fixed the token expiry check."}"#, "\n"
            ),
        )
        .unwrap();
        let gt = read_exchanges(Harness::Grok, &grok, 10);
        assert_eq!(gt.len(), 1);
        assert_eq!(gt[0].user, "Fix login bug");
        assert_eq!(
            gt[0].assistant.as_deref(),
            Some("Fixed the token expiry check.")
        );

        let agy = dir.join("transcript.jsonl");
        fs::write(
            &agy,
            concat!(
                r#"{"type":"USER_INPUT","content":"<USER_REQUEST>\nBuild chart\n</USER_REQUEST>"}"#, "\n",
                r#"{"type":"PLANNER_RESPONSE","thinking":"hmm","tool_calls":[{"name":"read_file"}]}"#, "\n",
                r#"{"type":"PLANNER_RESPONSE","content":"Built the SwiftUI chart view."}"#, "\n"
            ),
        )
        .unwrap();
        let at = read_exchanges(Harness::Antigravity, &agy, 10);
        assert_eq!(at.len(), 1);
        assert_eq!(at[0].user, "Build chart");
        assert_eq!(
            at[0].assistant.as_deref(),
            Some("Built the SwiftUI chart view.")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn creates_handoff_file_and_prompt_from_claude_session() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("gt-handoff-file-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        crate::config::testing::set_home(&root);
        let cfg_dir = root.join("acct1");
        let cwd = root.join("proj");
        fs::create_dir_all(&cwd).unwrap();
        let proj = cfg_dir
            .join("projects")
            .join(crate::state::encode_project_dir(&cwd));
        fs::create_dir_all(&proj).unwrap();
        fs::write(
            proj.join("sess-123.jsonl"),
            concat!(
                r#"{"type":"user","message":{"content":"Refactor auth middleware"}}"#, "\n",
                r#"{"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Split auth into token and session modules."}]}}"#, "\n"
            ),
        )
        .unwrap();

        let h = create_handoff(
            &SourceContext {
                harness: Harness::Claude,
                account_label: "Account 1",
                config_dir: &cfg_dir,
                cwd: &cwd,
                tab_name: "auth-refactor",
                session_id: Some("sess-123"),
                screen: "",
            },
            Harness::Antigravity,
        )
        .unwrap();
        assert_eq!(h.turns, 1);
        assert!(h.file.is_file());
        let saved = fs::read_to_string(&h.file).unwrap();
        assert!(saved.contains("Refactor auth middleware"));
        assert!(saved.contains("Split auth into token and session modules."));
        assert!(h.prompt.contains("Claude Code"));
        assert!(h.prompt.contains("Refactor auth middleware"));
        assert!(h.prompt.contains(&h.file.display().to_string()));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tail_reader_handles_utf8_boundaries_and_rich_turns() {
        let dir = std::env::temp_dir().join(format!("gt-handoff-tail-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("claude.jsonl");
        let mut data = String::new();
        for i in 0..40 {
            data.push_str(&format!(
                "{{\"type\":\"user\",\"message\":{{\"content\":\"Task {i} — café 🚀\"}}}}\n"
            ));
            data.push_str(&format!(
                "{{\"type\":\"assistant\",\"message\":{{\"id\":\"m{i}\",\"content\":[{{\"type\":\"tool_use\",\"name\":\"default_api:read_file\"}},{{\"type\":\"text\",\"text\":\"Completed task {i} cleanly.\"}}]}}}}\n"
            ));
        }
        fs::write(&p, &data).unwrap();

        // Tail read mid-file with small byte window should never panic or split UTF-8
        let tail = read_tail_lines(&p, 600);
        assert!(!tail.is_empty());
        assert!(tail.last().unwrap().contains("Completed task 39 cleanly."));

        let rich = read_rich_turns(Harness::Claude, &p, 5);
        assert_eq!(rich.len(), 5);
        assert_eq!(rich.last().unwrap().user, "Task 39 — café 🚀");
        assert_eq!(
            rich.last().unwrap().assistant.as_deref(),
            Some("Completed task 39 cleanly.")
        );
        assert_eq!(rich.last().unwrap().tools, vec!["read_file"]);

        let prev = cached_preview(Harness::Claude, &p);
        assert_eq!(prev.as_deref(), Some("Completed task 39 cleanly."));

        // Dynamic backward pagination: page 0 gets newest 8, page 1 gets previous 10
        let page0 = read_rich_turns_page(Harness::Claude, &p, 0, 8);
        assert_eq!(page0.turns.len(), 8);
        assert!(page0.has_more);
        assert_eq!(page0.next_offset, 8);
        assert_eq!(page0.turns.last().unwrap().user, "Task 39 — café 🚀");
        assert_eq!(page0.turns.first().unwrap().user, "Task 32 — café 🚀");

        let page1 = read_rich_turns_page(Harness::Claude, &p, page0.next_offset, 10);
        assert_eq!(page1.turns.len(), 10);
        assert!(page1.has_more);
        assert_eq!(page1.next_offset, 18);
        assert_eq!(page1.turns.last().unwrap().user, "Task 31 — café 🚀");
        assert_eq!(page1.turns.first().unwrap().user, "Task 22 — café 🚀");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_thinking_and_tool_call_details_for_claude_qwen_and_antigravity() {
        let dir = std::env::temp_dir().join(format!("gt-handoff-think-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("qwen.jsonl");
        fs::write(
            &p,
            concat!(
                r#"{"type":"user","message":{"content":"Inspect the island renderer"}}"#, "\n",
                r#"{"type":"assistant","message":{"id":"m1","content":[{"type":"thinking","thinking":"Checking island geometry and shader uniforms first."},{"type":"tool_use","name":"Read","input":{"file_path":"/Users/dan/island/src/scene.ts"}},{"type":"tool_use","name":"Bash","input":{"command":"npm run build && npm test"}},{"type":"text","text":"Updated the island lighting and deployed."}]}}"#, "\n"
            ),
        )
        .unwrap();

        let rich = read_rich_turns(Harness::Qwen, &p, 5);
        assert_eq!(rich.len(), 1);
        assert_eq!(
            rich[0].thinking.as_deref(),
            Some("Checking island geometry and shader uniforms first.")
        );
        assert_eq!(rich[0].tool_calls.len(), 2);
        assert_eq!(rich[0].tool_calls[0].name, "Read");
        assert_eq!(
            rich[0].tool_calls[0].detail.as_deref(),
            Some("src/scene.ts")
        );
        assert_eq!(rich[0].tool_calls[1].name, "Bash");
        assert_eq!(
            rich[0].tool_calls[1].detail.as_deref(),
            Some("npm run build && npm test")
        );

        let agy = dir.join("agy.jsonl");
        fs::write(
            &agy,
            concat!(
                r#"{"type":"USER_INPUT","content":"<USER_REQUEST>\nCheck tests\n</USER_REQUEST>"}"#, "\n",
                r#"{"type":"PLANNER_RESPONSE","thinking":"Inspecting test suite","tool_calls":[{"name":"default_api:read_file","args":{"Path":"/Users/dan/app/tests/main.rs"}}]}"#, "\n",
                r#"{"type":"PLANNER_RESPONSE","content":"All green."}"#, "\n"
            ),
        )
        .unwrap();
        let arich = read_rich_turns(Harness::Antigravity, &agy, 5);
        assert_eq!(arich.len(), 1);
        assert_eq!(arich[0].thinking.as_deref(), Some("Inspecting test suite"));
        assert_eq!(arich[0].tool_calls[0].name, "read_file");
        assert_eq!(
            arich[0].tool_calls[0].detail.as_deref(),
            Some("tests/main.rs")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_codex_and_opencode_rich_thinking_and_tool_calls() {
        let dir = std::env::temp_dir().join(format!("gt-handoff-codex-oc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // 1. Codex rollout JSONL with reasoning, exec_command, apply_patch, web_search, task_complete
        let codex = dir.join("rollout-test.jsonl");
        fs::write(
            &codex,
            concat!(
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"Optimize SQLite query"}}"#, "\n",
                r#"{"type":"response_item","payload":{"type":"reasoning","summary":[{"type":"summary_text","text":"Check EXPLAIN QUERY PLAN before adding index."}]}}"#, "\n",
                r#"{"type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"{\"cmd\":\"sqlite3 app.db 'EXPLAIN QUERY PLAN SELECT * FROM events'\"}"}}"#, "\n",
                r#"{"type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","input":"*** Begin Patch\n*** Update File: /Users/dan/app/src/db.rs\n@@\n+CREATE INDEX idx_ev"}}"#, "\n",
                r#"{"type":"event_msg","payload":{"type":"web_search_end","query":"sqlite covering index"}}"#, "\n",
                r#"{"type":"event_msg","payload":{"type":"task_complete","last_agent_message":"Added covering index; p99 dropped to 19ms."}}"#, "\n"
            ),
        )
        .unwrap();
        let crich = read_rich_turns(Harness::Codex, &codex, 5);
        assert_eq!(crich.len(), 1);
        assert_eq!(crich[0].user, "Optimize SQLite query");
        assert_eq!(
            crich[0].thinking.as_deref(),
            Some("Check EXPLAIN QUERY PLAN before adding index.")
        );
        assert_eq!(crich[0].tool_calls.len(), 3);
        assert_eq!(crich[0].tool_calls[0].name, "exec_command");
        assert!(crich[0].tool_calls[0]
            .detail
            .as_deref()
            .unwrap()
            .contains("sqlite3"));
        assert_eq!(crich[0].tool_calls[1].name, "apply_patch");
        assert_eq!(crich[0].tool_calls[1].detail.as_deref(), Some("src/db.rs"));
        assert_eq!(crich[0].tool_calls[2].name, "web_search");
        assert_eq!(
            crich[0].assistant.as_deref(),
            Some("Added covering index; p99 dropped to 19ms.")
        );

        // 2. OpenCode SQLite DB (matching real opencode.db schema)
        let db = dir.join("opencode.db");
        let init_sql = r#"
            CREATE TABLE session (id TEXT PRIMARY KEY, directory TEXT NOT NULL, time_updated INTEGER NOT NULL);
            CREATE TABLE message (id TEXT PRIMARY KEY, session_id TEXT NOT NULL, time_created INTEGER NOT NULL, data TEXT NOT NULL);
            CREATE TABLE part (id TEXT PRIMARY KEY, message_id TEXT NOT NULL, session_id TEXT NOT NULL, time_created INTEGER NOT NULL, data TEXT NOT NULL);
            INSERT INTO session VALUES ('ses_1', '/Users/dan/demo', 100);
            INSERT INTO message VALUES ('m1', 'ses_1', 10, '{"role":"user"}');
            INSERT INTO part VALUES ('p1', 'm1', 'ses_1', 11, '{"type":"text","text":"Build shader preview"}');
            INSERT INTO message VALUES ('m2', 'ses_1', 20, '{"role":"assistant"}');
            INSERT INTO part VALUES ('p2', 'm2', 'ses_1', 21, '{"type":"reasoning","text":"Check Three.js camera uniforms first."}');
            INSERT INTO part VALUES ('p3', 'm2', 'ses_1', 22, '{"type":"tool","tool":"bash","state":{"input":{"command":"npm run dev"}}}');
            INSERT INTO part VALUES ('p4', 'm2', 'ses_1', 23, '{"type":"text","text":"Shader preview is live on localhost:5173."}');
        "#;
        let st = match std::process::Command::new("sqlite3")
            .arg(&db)
            .arg(init_sql)
            .status()
        {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let _ = fs::remove_dir_all(&dir);
                return;
            }
            Err(e) => panic!("sqlite3 failed to start: {e}"),
        };
        assert!(st.success());

        let oc = read_opencode_rich_page(&db, None, Some(Path::new("/Users/dan/demo")), 0, 8);
        assert_eq!(oc.turns.len(), 1);
        assert_eq!(oc.turns[0].user, "Build shader preview");
        assert_eq!(
            oc.turns[0].thinking.as_deref(),
            Some("Check Three.js camera uniforms first.")
        );
        assert_eq!(oc.turns[0].tool_calls.len(), 1);
        assert_eq!(oc.turns[0].tool_calls[0].name, "bash");
        assert_eq!(
            oc.turns[0].tool_calls[0].detail.as_deref(),
            Some("npm run dev")
        );
        assert_eq!(
            oc.turns[0].assistant.as_deref(),
            Some("Shader preview is live on localhost:5173.")
        );

        let _ = fs::remove_dir_all(&dir);
    }
}
