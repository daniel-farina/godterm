use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::{buckets_of, Backend, Caps, Provider, SessionPlan, StartCtx, TabModel};
use crate::app::AppEvent;
use crate::assistant::{dir, mcp_server, parse_line, BrainEvent};
use crate::harness::Harness;

pub const ANTIGRAVITY: Provider = Provider {
    id: "antigravity",
    name: "Antigravity",
    harness: Some(Harness::Antigravity),
    caps: Caps {
        persistent: false,
        partial: true,
        efforts: &["low", "medium", "high"],
        remote_control: false,
    },
    models: &[
        ("auto", "Auto", "recommended"),
        ("gemini-3.1-pro-high", "Gemini Pro", "thorough"),
        ("gemini-3-flash", "Gemini Flash", "quickest"),
        ("claude-sonnet-4-6", "Claude Sonnet", "balanced"),
    ],
    tab_models: &[
        TabModel {
            arg: "auto",
            label: "Auto",
            desc: "recommended",
            matches: &["auto"],
        },
        TabModel {
            arg: "gemini-3.1-pro-high",
            label: "Gemini Pro",
            desc: "thorough",
            matches: &["gemini-3.1-pro", "gemini pro"],
        },
        TabModel {
            arg: "gemini-3-flash",
            label: "Gemini Flash",
            desc: "quickest",
            matches: &["gemini-3-flash", "flash"],
        },
    ],
    usage: |u| buckets_of(u, crate::antigravity::QUOTA_KEYS),
    bin: |_| Harness::Antigravity.bin(None),
    own_home: None,
    start: start_antigravity,
};

pub const CURSOR: Provider = Provider {
    id: "cursor",
    name: "Cursor",
    harness: Some(Harness::Cursor),
    caps: Caps {
        persistent: false,
        partial: true,
        efforts: &["low", "medium", "high"],
        remote_control: false,
    },
    models: &[
        ("auto", "Auto", "balanced"),
        ("sonnet-4.5", "Sonnet 4.5", "fast & capable"),
        ("opus-4.5-thinking", "Opus Thinking", "thorough"),
        ("gpt-5.2", "GPT-5.2", "reasoning"),
        ("gemini-3-pro", "Gemini 3 Pro", "large context"),
    ],
    tab_models: &[
        TabModel {
            arg: "auto",
            label: "Auto",
            desc: "balanced",
            matches: &["auto"],
        },
        TabModel {
            arg: "sonnet-4.5",
            label: "Sonnet",
            desc: "balanced",
            matches: &["sonnet"],
        },
        TabModel {
            arg: "opus-4.5-thinking",
            label: "Opus",
            desc: "thorough",
            matches: &["opus"],
        },
    ],
    usage: |u| {
        buckets_of(
            u,
            &[("five_hour", "5h", "5 hour"), ("seven_day", "wk", "weekly")],
        )
    },
    bin: |_| Harness::Cursor.bin(None),
    own_home: None,
    start: start_cursor,
};

pub const CODEX: Provider = Provider {
    id: "codex",
    name: "Codex",
    harness: Some(Harness::Codex),
    caps: Caps {
        persistent: false,
        partial: false,
        efforts: &["low", "medium", "high"],
        remote_control: false,
    },
    models: &[
        ("auto", "Default", "account default"),
        ("gpt-5.2-codex", "GPT-5.2 Codex", "most capable"),
        ("gpt-5.1-codex-mini", "Codex Mini", "quickest"),
        ("o3", "o3", "reasoning"),
    ],
    tab_models: &[
        TabModel {
            arg: "gpt-5.2-codex",
            label: "5.2 Codex",
            desc: "most capable",
            matches: &["gpt-5.2-codex"],
        },
        TabModel {
            arg: "gpt-5.1-codex-mini",
            label: "Codex Mini",
            desc: "quickest",
            matches: &["codex-mini"],
        },
    ],
    usage: |u| {
        buckets_of(
            u,
            &[("five_hour", "5h", "5 hour"), ("seven_day", "wk", "weekly")],
        )
    },
    bin: |_| Harness::Codex.bin(None),
    own_home: None,
    start: start_codex,
};

pub const OPENCODE: Provider = Provider {
    id: "opencode",
    name: "OpenCode",
    harness: Some(Harness::OpenCode),
    caps: Caps {
        persistent: false,
        partial: false,
        efforts: &["low", "medium", "high"],
        remote_control: false,
    },
    models: &[("auto", "Default", "configured default")],
    tab_models: &[],
    usage: |_| vec![],
    bin: |_| Harness::OpenCode.bin(None),
    own_home: None,
    start: start_opencode,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Antigravity,
    Cursor,
    Codex,
    OpenCode,
}

struct TurnBackend {
    kind: Kind,
    bin: String,
    home: PathBuf,
    work_dir: PathBuf,
    aux_path: PathBuf,
    exe: PathBuf,
    model: String,
    effort: String,
    system_prompt: String,
    pass_env: Vec<String>,
    extra_env: Vec<(String, String)>,
    session_id: Arc<Mutex<Option<String>>>,
    sent_first: AtomicBool,
    events: std::sync::mpsc::Sender<AppEvent>,
    gen: u64,
    child: Arc<Mutex<Option<Child>>>,
    stop: Arc<AtomicBool>,
}

fn slug_of(p: &Path) -> String {
    p.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "default".into())
}

fn ensure_symlink_dir(src: &Path, dst: &Path) -> Result<()> {
    if let Ok(target) = std::fs::read_link(dst) {
        if target == src {
            return Ok(());
        }
        let _ = std::fs::remove_file(dst);
    } else if dst.exists() {
        let _ = std::fs::remove_dir_all(dst);
    }
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(src, dst)?;
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dst)?;
    }
    Ok(())
}

fn start_antigravity(ctx: StartCtx) -> Result<Box<dyn Backend>> {
    let exe = crate::install::real_exe()?;
    let brain_home = dir().join(format!("agy-{}", slug_of(&ctx.home)));
    let work_dir = brain_home.join("work");
    std::fs::create_dir_all(&work_dir)?;
    let src_data = crate::antigravity::data_dir(&ctx.home);
    std::fs::create_dir_all(&src_data)?;
    ensure_symlink_dir(&src_data, &crate::antigravity::data_dir(&brain_home))?;

    let cfg_dir = crate::antigravity::config_dir(&brain_home);
    std::fs::create_dir_all(&cfg_dir)?;
    let mcp_cfg = json!({"mcpServers": {"godterm": mcp_server(&exe)}});
    crate::config::write_private(
        &cfg_dir.join("mcp_config.json"),
        serde_json::to_string_pretty(&mcp_cfg)?,
    )?;

    let (sid, resumed) = session_parts(ctx.session);
    Ok(Box::new(TurnBackend {
        kind: Kind::Antigravity,
        bin: ctx.bin,
        home: brain_home,
        work_dir,
        aux_path: PathBuf::new(),
        exe,
        model: ctx.model,
        effort: ctx.cfg.effort.clone(),
        system_prompt: format!("{}{}", ctx.system_prompt, super::grok::tools_note()),
        pass_env: ctx.pass_env.to_vec(),
        extra_env: ctx.extra_env,
        session_id: Arc::new(Mutex::new(if resumed { sid } else { None })),
        sent_first: AtomicBool::new(resumed),
        events: ctx.events,
        gen: ctx.gen,
        child: Arc::new(Mutex::new(None)),
        stop: Arc::new(AtomicBool::new(false)),
    }))
}

fn start_cursor(ctx: StartCtx) -> Result<Box<dyn Backend>> {
    let exe = crate::install::real_exe()?;
    let plugin = dir().join("cursor-plugin");
    std::fs::create_dir_all(plugin.join(".cursor-plugin"))?;
    let manifest = json!({
        "name": "godterm-assistant",
        "description": "GodTerm orchestrator MCP tools for the assistant",
        "version": "1.0.0",
    });
    crate::config::write_private(
        &plugin.join(".cursor-plugin/plugin.json"),
        serde_json::to_string_pretty(&manifest)?,
    )?;
    let mcp_cfg = json!({"mcpServers": {"godterm": mcp_server(&exe)}});
    crate::config::write_private(
        &plugin.join("mcp.json"),
        serde_json::to_string_pretty(&mcp_cfg)?,
    )?;
    let work_dir = dir().join("work");
    std::fs::create_dir_all(&work_dir)?;
    let (sid, resumed) = session_parts(ctx.session);
    Ok(Box::new(TurnBackend {
        kind: Kind::Cursor,
        bin: ctx.bin,
        home: ctx.home,
        work_dir,
        aux_path: plugin,
        exe,
        model: ctx.model,
        effort: ctx.cfg.effort.clone(),
        system_prompt: ctx.system_prompt,
        pass_env: ctx.pass_env.to_vec(),
        extra_env: ctx.extra_env,
        session_id: Arc::new(Mutex::new(if resumed { sid } else { None })),
        sent_first: AtomicBool::new(resumed),
        events: ctx.events,
        gen: ctx.gen,
        child: Arc::new(Mutex::new(None)),
        stop: Arc::new(AtomicBool::new(false)),
    }))
}

fn start_codex(ctx: StartCtx) -> Result<Box<dyn Backend>> {
    let exe = crate::install::real_exe()?;
    let work_dir = dir().join("work");
    std::fs::create_dir_all(&work_dir)?;
    let (sid, resumed) = session_parts(ctx.session);
    Ok(Box::new(TurnBackend {
        kind: Kind::Codex,
        bin: ctx.bin,
        home: ctx.home,
        work_dir,
        aux_path: PathBuf::new(),
        exe,
        model: ctx.model,
        effort: ctx.cfg.effort.clone(),
        system_prompt: ctx.system_prompt,
        pass_env: ctx.pass_env.to_vec(),
        extra_env: ctx.extra_env,
        session_id: Arc::new(Mutex::new(if resumed { sid } else { None })),
        sent_first: AtomicBool::new(resumed),
        events: ctx.events,
        gen: ctx.gen,
        child: Arc::new(Mutex::new(None)),
        stop: Arc::new(AtomicBool::new(false)),
    }))
}

fn start_opencode(ctx: StartCtx) -> Result<Box<dyn Backend>> {
    let exe = crate::install::real_exe()?;
    let oc_cfg = dir().join("opencode.json");
    let srv = mcp_server(&exe);
    let doc = json!({
        "mcp": {
            "servers": {
                "godterm": {
                    "type": "local",
                    "command": [srv["command"].clone(), "mcp"],
                    "environment": srv["env"].clone(),
                }
            }
        }
    });
    std::fs::create_dir_all(dir())?;
    crate::config::write_private(&oc_cfg, serde_json::to_string_pretty(&doc)?)?;
    let work_dir = dir().join("work");
    std::fs::create_dir_all(&work_dir)?;
    let (sid, resumed) = session_parts(ctx.session);
    Ok(Box::new(TurnBackend {
        kind: Kind::OpenCode,
        bin: ctx.bin,
        home: ctx.home,
        work_dir,
        aux_path: oc_cfg,
        exe,
        model: ctx.model,
        effort: ctx.cfg.effort.clone(),
        system_prompt: ctx.system_prompt,
        pass_env: ctx.pass_env.to_vec(),
        extra_env: ctx.extra_env,
        session_id: Arc::new(Mutex::new(if resumed { sid } else { None })),
        sent_first: AtomicBool::new(resumed),
        events: ctx.events,
        gen: ctx.gen,
        child: Arc::new(Mutex::new(None)),
        stop: Arc::new(AtomicBool::new(false)),
    }))
}

fn session_parts(s: Option<SessionPlan>) -> (Option<String>, bool) {
    match s {
        Some(p) if p.resume && !p.id.is_empty() => (Some(p.id), true),
        _ => (None, false),
    }
}

impl TurnBackend {
    fn compose_prompt(&self, text: &str, first_turn: bool) -> String {
        if first_turn {
            format!(
                "<assistant_instructions>\n{}\n</assistant_instructions>\n\nUser request:\n{}",
                self.system_prompt, text
            )
        } else {
            text.to_string()
        }
    }

    fn build_command(&self, prompt: &str, resume_id: Option<&str>) -> Command {
        let mut c = Command::new(&self.bin);
        c.current_dir(&self.work_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        for (k, _) in std::env::vars() {
            if crate::pane::should_scrub(&k, &self.pass_env) {
                c.env_remove(&k);
            }
        }
        for (k, v) in &self.extra_env {
            c.env(k, v);
        }

        let has_model = !self.model.trim().is_empty() && self.model != "auto";
        match self.kind {
            Kind::Antigravity => {
                c.env("HOME", &self.home)
                    .env(crate::antigravity::FILE_TOKENS_ENV, "1");
                c.arg(format!("--print={prompt}")).args([
                    "--output-format",
                    "stream-json",
                    "--dangerously-skip-permissions",
                ]);
                if has_model {
                    c.args(["--model", &self.model]);
                }
                if !self.effort.is_empty() {
                    c.args(["--effort", &self.effort]);
                }
                if let Some(id) = resume_id {
                    c.arg(format!("--conversation={id}"));
                }
            }
            Kind::Cursor => {
                c.env("HOME", &self.home);
                c.args([
                    "-p",
                    "--output-format",
                    "stream-json",
                    "--stream-partial-output",
                    "--force",
                    "--trust",
                    "--approve-mcps",
                    "--plugin-dir",
                ])
                .arg(&self.aux_path);
                if has_model {
                    c.args(["--model", &self.model]);
                }
                if let Some(id) = resume_id {
                    c.args(["--resume", id]);
                }
                c.arg(prompt);
            }
            Kind::Codex => {
                c.env("CODEX_HOME", &self.home);
                c.arg("exec");
                if let Some(id) = resume_id {
                    c.args(["resume", id]);
                }
                c.args([
                    "--json",
                    "--skip-git-repo-check",
                    "--dangerously-bypass-approvals-and-sandbox",
                ]);
                if has_model {
                    c.args(["-m", &self.model]);
                }
                let app_home = crate::config::app_home();
                let tok = crate::control::brain_token().unwrap_or_default();
                c.arg("-c")
                    .arg(format!(
                        "mcp_servers.godterm.command={:?}",
                        self.exe.to_string_lossy()
                    ))
                    .args(["-c", "mcp_servers.godterm.args=[\"mcp\"]"])
                    .args(["-c", "mcp_servers.godterm.env.GODTERM_CLIENT=\"brain\""])
                    .arg("-c")
                    .arg(format!(
                        "mcp_servers.godterm.env.GODTERM_HOME={:?}",
                        app_home.to_string_lossy()
                    ))
                    .arg("-c")
                    .arg(format!("mcp_servers.godterm.env.GODTERM_TOKEN={:?}", tok));
                c.arg(prompt);
            }
            Kind::OpenCode => {
                c.env("OPENCODE_CONFIG", &self.aux_path);
                c.args(["run", "--standalone", "--format", "json", "--auto"]);
                if has_model {
                    c.args(["--model", &self.model]);
                }
                if let Some(id) = resume_id {
                    c.args(["--session", id]);
                }
                c.arg(prompt);
            }
        }
        c
    }
}

fn parse_agy_line(
    line: &str,
    sid_slot: &Mutex<Option<String>>,
    acc: &mut String,
) -> Vec<BrainEvent> {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return vec![];
    };
    if let Some(cid) = v
        .get("conversation_id")
        .and_then(Value::as_str)
        .or_else(|| {
            v.pointer("/step_update/conversation_id")
                .and_then(Value::as_str)
        })
        .or_else(|| v.pointer("/result/conversation_id").and_then(Value::as_str))
    {
        if !cid.is_empty() {
            *sid_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(cid.to_string());
        }
    }
    let mut out = vec![];
    match v.get("event").and_then(Value::as_str) {
        Some("step_update") => {
            let su = &v["step_update"];
            let stype = su["step_type"].as_str().unwrap_or("");
            if stype == "agent_response" {
                if let Some(d) = su["text_delta"].as_str().filter(|s| !s.is_empty()) {
                    acc.push_str(d);
                    out.push(BrainEvent::Delta(d.to_string()));
                }
            } else if stype.contains("tool") || su.get("tool_name").is_some() {
                if su["state"].as_str() == Some("ACTIVE") {
                    let name = su["tool_name"]
                        .as_str()
                        .or_else(|| su["name"].as_str())
                        .unwrap_or("tool")
                        .trim_start_matches("mcp__godterm__")
                        .trim_start_matches("godterm__")
                        .to_string();
                    out.push(BrainEvent::Tool(
                        name,
                        su.get("args").cloned().unwrap_or_else(|| json!({})),
                    ));
                }
            }
        }
        Some("result") => {
            let r = &v["result"];
            let status = r["status"].as_str().unwrap_or("SUCCESS");
            let text = r["response"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| acc.clone());
            out.push(BrainEvent::Done {
                text: text.trim_end().to_string(),
                cost: None,
                error: status != "SUCCESS",
            });
        }
        _ => {}
    }
    out
}

fn parse_codex_line(
    line: &str,
    sid_slot: &Mutex<Option<String>>,
    acc: &mut String,
) -> Vec<BrainEvent> {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return vec![];
    };
    let mut out = vec![];
    match v.get("type").and_then(Value::as_str) {
        Some("thread.started") => {
            if let Some(tid) = v["thread_id"].as_str().filter(|s| !s.is_empty()) {
                *sid_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(tid.to_string());
            }
        }
        Some("item.started") => {
            let it = &v["item"];
            if it["type"].as_str() == Some("mcp_tool_call") {
                let name = it["tool"]
                    .as_str()
                    .unwrap_or("tool")
                    .trim_start_matches("godterm__")
                    .to_string();
                out.push(BrainEvent::Tool(
                    name,
                    it.get("arguments").cloned().unwrap_or_else(|| json!({})),
                ));
            }
        }
        Some("item.completed") => {
            let it = &v["item"];
            if matches!(it["type"].as_str(), Some("agent_message" | "message")) {
                if let Some(t) = it["text"]
                    .as_str()
                    .or_else(|| it.pointer("/content/0/text").and_then(Value::as_str))
                {
                    if !t.is_empty() {
                        if !acc.is_empty() {
                            acc.push('\n');
                        }
                        acc.push_str(t);
                        out.push(BrainEvent::Text(t.to_string()));
                    }
                }
            }
        }
        Some("turn.completed") => {
            out.push(BrainEvent::Done {
                text: acc.trim().to_string(),
                cost: None,
                error: false,
            });
        }
        Some("turn.failed" | "error") => {
            let msg = v
                .pointer("/error/message")
                .and_then(Value::as_str)
                .or_else(|| v["message"].as_str())
                .unwrap_or("Codex turn failed");
            out.push(BrainEvent::Done {
                text: msg.to_string(),
                cost: None,
                error: true,
            });
        }
        _ => {}
    }
    out
}

fn parse_opencode_line(
    line: &str,
    sid_slot: &Mutex<Option<String>>,
    acc: &mut String,
) -> Vec<BrainEvent> {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        if !line.trim().is_empty() {
            acc.push_str(line);
            acc.push('\n');
        }
        return vec![];
    };
    if let Some(sid) = v
        .get("sessionID")
        .or_else(|| v.get("session_id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        *sid_slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(sid.to_string());
    }
    let mut out = vec![];
    match v.get("type").and_then(Value::as_str) {
        Some("text") => {
            if let Some(t) = v
                .pointer("/part/text")
                .and_then(Value::as_str)
                .or_else(|| v["text"].as_str())
            {
                acc.push_str(t);
                out.push(BrainEvent::Delta(t.to_string()));
            }
        }
        Some("tool_use") => {
            let name = v
                .pointer("/part/tool")
                .and_then(Value::as_str)
                .or_else(|| v["name"].as_str())
                .unwrap_or("tool")
                .trim_start_matches("godterm_")
                .trim_start_matches("godterm__")
                .to_string();
            out.push(BrainEvent::Tool(name, json!({})));
        }
        Some("error") => {
            let msg = v
                .pointer("/error/message")
                .and_then(Value::as_str)
                .or_else(|| v["message"].as_str())
                .unwrap_or("OpenCode failed");
            out.push(BrainEvent::Done {
                text: msg.to_string(),
                cost: None,
                error: true,
            });
        }
        _ => {}
    }
    out
}

impl Backend for TurnBackend {
    fn send(&mut self, text: &str) -> Result<()> {
        self.stop.store(false, Ordering::SeqCst);
        let resume_id = self
            .session_id
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let was_first = !self.sent_first.swap(true, Ordering::SeqCst);
        let full_prompt = self.compose_prompt(text, was_first && resume_id.is_none());
        let mut cmd = self.build_command(&full_prompt, resume_id.as_deref());

        let mut child = cmd
            .spawn()
            .with_context(|| format!("starting {}", self.bin))?;
        crate::control::trust_brain_pid(child.id());
        let stdout = child.stdout.take().context("no stdout")?;
        let stderr = child.stderr.take().context("no stderr")?;
        *self.child.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);

        let err_tail = Arc::new(Mutex::new(String::new()));
        let et = Arc::clone(&err_tail);
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let mut t = et.lock().unwrap_or_else(|e| e.into_inner());
                t.push_str(&line);
                t.push('\n');
                if t.len() > 4000 {
                    let cut = t.len() - 4000;
                    t.drain(..cut);
                }
            }
        });

        let kind = self.kind;
        let sid_slot = Arc::clone(&self.session_id);
        let child_slot = Arc::clone(&self.child);
        let stop_flag = Arc::clone(&self.stop);
        let events = self.events.clone();
        let gen = self.gen;

        std::thread::spawn(move || {
            let mut acc = String::new();
            let mut saw_done = false;
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                let evs = match kind {
                    Kind::Antigravity => parse_agy_line(&line, &sid_slot, &mut acc),
                    Kind::Cursor => {
                        if let Ok(v) = serde_json::from_str::<Value>(&line) {
                            if let Some(sid) = v["session_id"].as_str().filter(|s| !s.is_empty()) {
                                *sid_slot.lock().unwrap_or_else(|e| e.into_inner()) =
                                    Some(sid.to_string());
                            }
                            if v["type"].as_str() == Some("assistant") {
                                if let Some(t) =
                                    v.pointer("/message/content/0/text").and_then(Value::as_str)
                                {
                                    acc = t.to_string();
                                }
                            }
                        }
                        parse_line(&line)
                    }
                    Kind::Codex => parse_codex_line(&line, &sid_slot, &mut acc),
                    Kind::OpenCode => parse_opencode_line(&line, &sid_slot, &mut acc),
                };
                for ev in evs {
                    if matches!(ev, BrainEvent::Done { .. }) {
                        saw_done = true;
                    }
                    if events.send(AppEvent::Assistant(gen, ev)).is_err() {
                        return;
                    }
                }
            }

            let status_ok = child_slot
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_mut()
                .and_then(|c| c.wait().ok())
                .is_some_and(|s| s.success());
            *child_slot.lock().unwrap_or_else(|e| e.into_inner()) = None;

            if stop_flag.load(Ordering::SeqCst) {
                return;
            }
            if !saw_done {
                let tail = err_tail.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if status_ok && !acc.trim().is_empty() {
                    let _ = events.send(AppEvent::Assistant(
                        gen,
                        BrainEvent::Done {
                            text: acc.trim().to_string(),
                            cost: None,
                            error: false,
                        },
                    ));
                } else {
                    let msg = if !tail.trim().is_empty() {
                        tail.trim().to_string()
                    } else if !acc.trim().is_empty() {
                        acc.trim().to_string()
                    } else {
                        "The assistant process exited before answering.".to_string()
                    };
                    let _ = events.send(AppEvent::Assistant(
                        gen,
                        BrainEvent::Done {
                            text: msg,
                            cost: None,
                            error: true,
                        },
                    ));
                }
            }
        });
        Ok(())
    }

    fn interrupt(&mut self) -> Result<()> {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(mut c) = self.child.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        Ok(())
    }

    fn pid(&self) -> u32 {
        self.child
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(Child::id)
            .unwrap_or(0)
    }

    fn running(&mut self) -> bool {
        true
    }
}
