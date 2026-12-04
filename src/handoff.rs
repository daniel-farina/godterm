use std::collections::HashMap;
use std::fs;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use serde_json::Value;

use crate::harness::Harness;
use crate::sessions::lossy_lines;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    pub user: String,
    pub assistant: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichTurn {
    pub user: String,
    pub assistant: Option<String>,
    pub tools: Vec<String>,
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
                                turns.push(RichTurn {
                                    user: clean,
                                    assistant: None,
                                    tools: vec![],
                                });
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
                                            last.tools
                                                .push(tn.rsplit(':').next().unwrap_or(tn).into());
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
                        turns.push(RichTurn {
                            user: p.to_string(),
                            assistant: None,
                            tools: vec![],
                        });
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
        .map(|e| RichTurn {
            user: e.user,
            assistant: e.assistant,
            tools: vec![],
        })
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

fn push_tool(tools: &mut Vec<String>, name: &str) {
    let n = name.trim();
    if n.is_empty() {
        return;
    }
    // Strip common mcp/default_api prefixes for compact pills
    let short = n
        .strip_prefix("default_api:")
        .or_else(|| n.rsplit_once("__").map(|(_, tail)| tail))
        .unwrap_or(n);
    if !short.is_empty() && tools.len() < 40 {
        tools.push(short.to_string());
    }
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
                    turns.push(RichTurn {
                        user: t,
                        assistant: None,
                        tools: vec![],
                    });
                }
            }
            "assistant" => {
                if let Some(arr) = msg["content"].as_array() {
                    let mut texts: Vec<&str> = vec![];
                    for b in arr {
                        match b.get("type").and_then(Value::as_str) {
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
                                    if let Some(last) = turns.last_mut() {
                                        push_tool(&mut last.tools, name);
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    if !texts.is_empty() {
                        let joined = texts.join("\n\n");
                        if let Some(last) = turns.last_mut() {
                            match &mut last.assistant {
                                Some(prev) if !prev.ends_with(&joined) => {
                                    prev.push_str("\n\n");
                                    prev.push_str(&joined);
                                }
                                None => last.assistant = Some(joined),
                                _ => {}
                            }
                        } else {
                            turns.push(RichTurn {
                                user: String::new(),
                                assistant: Some(joined),
                                tools: vec![],
                            });
                        }
                    }
                } else if let Some(t) = value_text(&msg["content"]) {
                    if let Some(last) = turns.last_mut() {
                        last.assistant = Some(t);
                    }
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
                    turns.push(RichTurn {
                        user: t,
                        assistant: None,
                        tools: vec![],
                    });
                }
            }
            Some("PLANNER_RESPONSE") => {
                if let Some(tcs) = v.get("tool_calls").and_then(Value::as_array) {
                    if let Some(last) = turns.last_mut() {
                        for tc in tcs {
                            if let Some(name) = tc.get("name").and_then(Value::as_str) {
                                push_tool(&mut last.tools, name);
                            }
                        }
                    }
                }
                if let Some(reply) = value_text(&v["content"]) {
                    if let Some(last) = turns.last_mut() {
                        last.assistant = Some(reply);
                    } else {
                        turns.push(RichTurn {
                            user: String::new(),
                            assistant: Some(reply),
                            tools: vec![],
                        });
                    }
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
                    turns.push(RichTurn {
                        user: t,
                        assistant: None,
                        tools: vec![],
                    });
                }
            }
            Some("assistant") => {
                if let Some(tcs) = v.get("tool_calls").and_then(Value::as_array) {
                    if let Some(last) = turns.last_mut() {
                        for tc in tcs {
                            let name = tc
                                .get("name")
                                .or_else(|| tc.get("function").and_then(|f| f.get("name")))
                                .and_then(Value::as_str);
                            if let Some(n) = name {
                                push_tool(&mut last.tools, n);
                            }
                        }
                    }
                }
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

pub fn read_rich_turns(harness: Harness, path: &Path, max_turns: usize) -> Vec<RichTurn> {
    // Progressive backward tail window: read last 512KB first (fast even for 500MB logs),
    // expand to 2MB only if we found fewer than max_turns.
    let mut out = match harness {
        Harness::Claude | Harness::Qwen | Harness::Antigravity | Harness::Grok => {
            let mut parsed = Vec::new();
            for window in [512 * 1024usize, 2 * 1024 * 1024] {
                let lines = read_tail_lines(path, window);
                parsed = match harness {
                    Harness::Claude | Harness::Qwen => parse_claude_rich(&lines),
                    Harness::Antigravity => parse_antigravity_rich(&lines),
                    Harness::Grok => parse_grok_rich(&lines),
                    _ => unreachable!(),
                };
                if parsed.len() >= max_turns
                    || fs::metadata(path).map(|m| m.len()).unwrap_or(0) <= window as u64
                {
                    break;
                }
            }
            parsed
        }
        Harness::Cursor => read_cursor_rich(path),
        Harness::Codex | Harness::OpenCode => read_exchanges(harness, path, max_turns)
            .into_iter()
            .map(|e| RichTurn {
                user: e.user,
                assistant: e.assistant,
                tools: vec![],
            })
            .collect(),
    };
    if out.len() > max_turns {
        out = out.split_off(out.len() - max_turns);
    }
    out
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
        Harness::Claude => parse_claude_rich(&read_tail_lines(path, 96 * 1024)),
        Harness::Antigravity => parse_antigravity_rich(&read_tail_lines(path, 96 * 1024)),
        Harness::Grok => parse_grok_rich(&read_tail_lines(path, 96 * 1024)),
        Harness::Cursor => read_cursor_rich(path),
        _ => read_exchanges(harness, path, 4)
            .into_iter()
            .map(|e| RichTurn {
                user: e.user,
                assistant: e.assistant,
                tools: vec![],
            })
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

        let _ = fs::remove_dir_all(&dir);
    }
}
