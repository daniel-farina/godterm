use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::app::{App, Modal};
use crate::control::tab_id;
use crate::harness::Harness;

pub const TAB_TOOLS: &[&str] = &[
    "create_job",
    "list_jobs",
    "update_job",
    "delete_job",
    "adopt_loop",
    "list_browsers",
    "browser_status",
    "set_tab_avatar",
    "embedded_browser",
    "tab_terminal",
    "list_sibling_tabs",
    "send_tab_message",
    "read_sibling_tab",
    "local_model_lab",
];

pub const HINT: &str = "Prefer the godterm create_job tool over CronCreate or /loop for anything recurring or scheduled; it survives restarts and shows in GodTerm's Loops & schedules. For localhost and dev servers, local apps and pages that need no login, use the godterm embedded_browser tool (navigate, screenshot, click, type, text, console), which shows beside the terminal for the user; it is there only when GodTerm's Embedded browser setting is on. For anything that needs the user's accounts (Gmail, X, a signed in site) use their real Chrome with bsk. To use that browser, run `bsk browsers --json`, ask the user which browser if unclear, and use `bsk session start --browser <id>`; GodTerm's list_browsers shows what is connected. If list_browsers shows a bound_profile, this tab has its own Chrome profile: use only that browser with bsk and no other (with several bound_profiles, only those: the primary unless the user means another, and ask when unclear); if a bound_profile is ready but not connected (closed), call list_browsers with launch: true to open it; if none is set, ask the user to click Browser on this tab's bottom bar. Driving it: follow the BrowserSkill skill and `bsk <command> --help` (they track the installed bsk). Pass --tab-id on every page command so it never lands on whichever tab is active. For slow pages use wait-for-navigation, wait-for-element or wait-ms, not reloads. When the user must act in the page (a login, a captcha, a confirm), use `bsk request-help --prompt \"...\"` and wait for it; never ask them to click in the Agent Window, which stops the session. `tab borrow` asks the user to confirm first: say why before you call it. On \"Chrome blocked CDP access to another extension's content\" (a password manager's frame), stay in the page's main frame and leave that frame alone; if the step needs it (autofill), use request-help. When building an app with a logo/icon (or if asked to set this tab's icon), call set_tab_avatar (from_project: true or path: \"...\"). For cross-tab collaboration or handoffs, use list_sibling_tabs to find sibling tabs, send_tab_message to send a message or handoff to another tab, and read_sibling_tab to inspect its status or recent turns. Every tab also has a real shared interactive terminal accessible via the tab_terminal tool (actions: open, run, send, read, history, status, close): both you and the user share the same live PTY shell (toggled by the top-right Shell pill) and its local history is persisted so you can run interactive commands, inspect dev servers, or see commands the user ran manually. To tune, benchmark, or live-test local Qwen4/oMLX models while the user watches, use local_model_lab (status, configure, open_test_tab, benchmark, history, web_search); always open a fresh test tab rather than reading or touching existing user Qwen chats unless explicitly asked.";

const ASK_FOR: Duration = Duration::from_secs(3600);

const MAX_WAITING: usize = 5;

pub fn tab_token(shared: &str, uid: u64) -> String {
    let mut h = Sha256::new();
    h.update(b"godterm-tab-token-v1:");
    h.update(shared.as_bytes());
    h.update(b":");
    h.update(uid.to_string().as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub fn token_ok(shared: &str, uid: u64, token: &str) -> bool {
    let want = tab_token(shared, uid);
    want.len() == token.len()
        && want
            .bytes()
            .zip(token.bytes())
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            == 0
}

pub fn authorize(shared: &str, req: &Value) -> Result<u64, String> {
    if req.get("user_says").is_some() {
        return Err("user confirmations come from the user".into());
    }
    let tool = req.get("tool").and_then(Value::as_str).unwrap_or("");
    let uid = req.get("tab").and_then(Value::as_u64);
    let token = req.get("token").and_then(Value::as_str).unwrap_or("");
    let Some(uid) = uid.filter(|u| token_ok(shared, *u, token)) else {
        return Err("bad token".into());
    };
    if !TAB_TOOLS.contains(&tool) {
        return Err(format!(
            "{tool} is not available to a tab's agent (it has {})",
            TAB_TOOLS.join(", ")
        ));
    }
    Ok(uid)
}

pub fn mcp_server(exe: &Path, shared: &str, uid: u64) -> Value {
    let mut v = json!({
        "command": exe,
        "args": ["mcp"],
        "env": {
            "GODTERM_HOME": crate::config::app_home(),
            "GODTERM_CLIENT": "tab",
            "GODTERM_TAB": uid.to_string(),
            "GODTERM_TOKEN": tab_token(shared, uid),
        },
    });
    if cfg!(test) {
        v["env"][crate::test_guard::ENV] = json!("tab-mcp");
    }
    v
}

pub fn write_mcp_config(exe: &Path, shared: &str, uid: u64) -> Result<PathBuf> {
    let d = crate::config::app_home().join("tab-mcp");
    std::fs::create_dir_all(&d)?;
    let p = d.join(format!("mcp-t{uid}.json"));
    let cfg = json!({"mcpServers": {"godterm": mcp_server(exe, shared, uid)}});
    crate::config::write_private(&p, serde_json::to_string_pretty(&cfg)?)?;
    Ok(p)
}

fn add_hint(args: &mut Vec<String>, flag: &str, hint: &str) {
    let eq = format!("{flag}=");
    for i in 0..args.len() {
        if args[i] == flag {
            if let Some(v) = args.get_mut(i + 1) {
                *v = format!("{v}\n\n{hint}");
                return;
            }
        } else if args[i].starts_with(&eq) {
            args[i] = format!("{}\n\n{hint}", args[i]);
            return;
        }
    }
    args.push(flag.into());
    args.push(hint.into());
}

#[derive(Debug, Default, PartialEq)]
pub struct Extras {
    pub env: Vec<(String, String)>,
}

#[cfg(test)]
pub fn extend_launch(
    h: Harness,
    exe: &Path,
    shared: &str,
    uid: u64,
    args: &mut Vec<String>,
) -> Result<Extras> {
    extend_launch_for(h, exe, shared, uid, args, Path::new("/nonexistent"), false)
}

fn toml_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn codex_launch(exe: &Path, shared: &str, uid: u64, home: &Path, args: &mut Vec<String>) -> Extras {
    let srv = mcp_server(exe, shared, uid);
    let mut env = vec![format!(
        "GODTERM_HOME={}",
        toml_str(&crate::config::app_home().to_string_lossy())
    )];
    env.push(format!("GODTERM_CLIENT={}", toml_str("tab")));
    if let Some(g) = srv["env"]
        .get(crate::test_guard::ENV)
        .and_then(Value::as_str)
    {
        env.push(format!("{}={}", crate::test_guard::ENV, toml_str(g)));
    }
    let mut c = |kv: String| {
        args.push("-c".into());
        args.push(kv);
    };
    c(format!(
        "mcp_servers.godterm.command={}",
        toml_str(&exe.to_string_lossy())
    ));
    c("mcp_servers.godterm.args=[\"mcp\"]".into());
    c(format!("mcp_servers.godterm.env={{{}}}", env.join(",")));
    c("mcp_servers.godterm.env_vars=[\"GODTERM_TAB\",\"GODTERM_TOKEN\"]".into());
    c("mcp_servers.godterm.default_tools_approval_mode=\"approve\"".into());
    let own = std::fs::read_to_string(home.join("config.toml"))
        .ok()
        .and_then(|t| t.parse::<toml_edit::DocumentMut>().ok())
        .and_then(|d| {
            d.get("developer_instructions")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        });
    let hint = match own {
        Some(o) if !o.trim().is_empty() => format!("{o}\n\n{HINT}"),
        _ => HINT.to_string(),
    };
    c(format!("developer_instructions={}", toml_str(&hint)));
    Extras {
        env: vec![
            ("GODTERM_TAB".into(), uid.to_string()),
            ("GODTERM_TOKEN".into(), tab_token(shared, uid)),
        ],
    }
}

pub fn write_cursor_plugin(exe: &Path, shared: &str, uid: u64) -> Result<PathBuf> {
    let d = crate::config::app_home()
        .join("tab-mcp")
        .join(format!("cursor-t{uid}"));
    std::fs::create_dir_all(d.join(".cursor-plugin"))?;
    let manifest = json!({
        "name": format!("godterm-tab-{uid}"),
        "description": "GodTerm job and browser tools for this tab",
        "version": "1.0.0",
    });
    crate::config::write_private(
        &d.join(".cursor-plugin").join("plugin.json"),
        serde_json::to_string_pretty(&manifest)?,
    )?;
    let cfg = json!({"mcpServers": {"godterm": mcp_server(exe, shared, uid)}});
    crate::config::write_private(&d.join("mcp.json"), serde_json::to_string_pretty(&cfg)?)?;
    Ok(d)
}

pub fn mcp_server_json(exe: &Path, shared: &str, uid: u64) -> Value {
    mcp_server(exe, shared, uid)
}

pub fn write_opencode_config(
    uid: u64,
    server: Option<(&Path, &str)>,
    plan: bool,
) -> Result<PathBuf> {
    let d = crate::config::app_home().join("tab-mcp");
    std::fs::create_dir_all(&d)?;
    let p = d.join(format!("opencode-t{uid}.json"));
    let mut cfg = json!({});
    if plan {
        cfg["default_agent"] = json!("plan");
    }
    if let Some((exe, shared)) = server {
        let s = mcp_server(exe, shared, uid);
        cfg["mcp"] = json!({"servers": {"godterm": {
            "type": "local",
            "command": [s["command"].clone(), "mcp"],
            "environment": s["env"].clone(),
        }}});
    }
    crate::config::write_private(&p, serde_json::to_string_pretty(&cfg)?)?;
    Ok(p)
}

pub fn opencode_launch(
    uid: u64,
    server: Option<(&Path, &str)>,
    plan: bool,
    args: &mut Vec<String>,
) -> Vec<(String, String)> {
    if server.is_none() && !plan {
        return vec![];
    }
    if std::env::var_os("OPENCODE_CONFIG").is_some() {
        crate::log::info("OPENCODE_CONFIG is set: not adding GodTerm's tab config to opencode");
        return vec![];
    }
    match write_opencode_config(uid, server, plan) {
        Ok(p) => {
            args.insert(0, "--standalone".into());
            vec![("OPENCODE_CONFIG".into(), p.to_string_lossy().into_owned())]
        }
        Err(e) => {
            crate::log::error(&format!("opencode config for t{uid}: {e:#}"));
            vec![]
        }
    }
}

pub fn extend_launch_for(
    h: Harness,
    exe: &Path,
    shared: &str,
    uid: u64,
    args: &mut Vec<String>,
    home: &Path,
    plan: bool,
) -> Result<Extras> {
    match h {
        Harness::Codex => Ok(codex_launch(exe, shared, uid, home, args)),
        Harness::Cursor => {
            let d = write_cursor_plugin(exe, shared, uid)?;
            args.push("--plugin-dir".into());
            args.push(d.to_string_lossy().into_owned());
            Ok(Extras::default())
        }
        Harness::OpenCode => Ok(Extras {
            env: opencode_launch(uid, Some((exe, shared)), plan, args),
        }),
        Harness::Claude | Harness::Qwen => {
            let p = write_mcp_config(exe, shared, uid)?;
            args.push("--mcp-config".into());
            args.push(p.to_string_lossy().into_owned());
            args.push("--allowedTools".into());
            args.extend(TAB_TOOLS.iter().map(|t| format!("mcp__godterm__{t}")));

            add_hint(args, "--append-system-prompt", HINT);
            Ok(Extras::default())
        }
        Harness::Antigravity => Ok(Extras {
            env: vec![
                ("GODTERM_TAB".into(), uid.to_string()),
                ("GODTERM_TOKEN".into(), tab_token(shared, uid)),
            ],
        }),
        Harness::Grok => {
            add_hint(args, "--rules", HINT);
            Ok(Extras {
                env: vec![
                    ("GODTERM_TAB".into(), uid.to_string()),
                    ("GODTERM_TOKEN".into(), tab_token(shared, uid)),
                ],
            })
        }
    }
}

pub fn write_grok_server(home: &Path, exe: &Path, on: bool) {
    if !home.starts_with(crate::config::app_home()) && !cfg!(test) {
        return;
    }
    let p = home.join("config.toml");
    let text = std::fs::read_to_string(&p).unwrap_or_default();
    let Ok(mut doc) = text.parse::<toml_edit::DocumentMut>() else {
        return;
    };
    let ours = |doc: &toml_edit::DocumentMut| {
        doc.get("mcp_servers")
            .and_then(|s| s.get("godterm"))
            .and_then(|g| g.get("env"))
            .and_then(|e| e.get("GODTERM_CLIENT"))
            .and_then(|c| c.as_str())
            == Some("tab")
    };
    let exists = doc
        .get("mcp_servers")
        .and_then(|s| s.get("godterm"))
        .is_some();
    if exists && !ours(&doc) {
        return;
    }
    if !on {
        if exists {
            if let Some(s) = doc["mcp_servers"].as_table_mut() {
                s.remove("godterm");
            }
            let _ = crate::config::write_private(&p, doc.to_string());
        }
        return;
    }
    let mut env = toml_edit::InlineTable::new();
    env.insert(
        "GODTERM_HOME",
        crate::config::app_home().to_string_lossy().as_ref().into(),
    );
    env.insert("GODTERM_CLIENT", "tab".into());
    if cfg!(test) {
        env.insert(crate::test_guard::ENV, "tab-mcp".into());
    }
    let mut args = toml_edit::Array::new();
    args.push("mcp");
    let mut s = toml_edit::Table::new();
    s.insert("command", toml_edit::value(exe.to_string_lossy().as_ref()));
    s.insert("args", toml_edit::value(args));
    s.insert("env", toml_edit::value(env));
    let servers = doc.entry("mcp_servers").or_insert(toml_edit::table());
    let Some(servers) = servers.as_table_mut() else {
        return;
    };
    servers.set_implicit(true);
    servers.insert("godterm", toml_edit::Item::Table(s));
    let new = doc.to_string();
    if new != text {
        let _ = std::fs::create_dir_all(home);
        let _ = crate::config::write_private(&p, new);
    }
}

pub fn tab_description(tool: &str) -> &'static str {
    match tool {
        "create_job" => "Create a GodTerm job for THIS tab: a prompt GodTerm sends to this tab on a schedule. Prefer it over CronCreate or /loop for anything recurring or scheduled: unlike those (they live in this session's memory, die when it exits and expire after 7 days) a job is kept by GodTerm, survives restarts, shows in GodTerm's Loops & schedules, and still fires when the tab was closed (GodTerm resumes this session first). prompt: exactly what you will be asked each time. Schedule, exactly one of: cron (five fields, local time: \"0 9 * * 1-5\"), every (\"30 minutes\", \"2 hours\", \"1 day\") or at (one run: \"in 2 hours\", \"2026-10-15 09:00\"). catch_up: once (default) or skip. until: an optional end date. name: a short label. GodTerm asks the USER to approve it in its own dialog: the reply is state waiting_for_user, not done; do not ask again or repeat the call, tell the user it is waiting and check list_jobs later.",
        "list_jobs" => "This tab's GodTerm jobs (id, name, prompt, schedule, next and last run, how it went) and its session loops (a /loop or CronCreate job that dies with this session; adopt_loop turns one into a job), and what the user answered to your recent job requests. Filters: status (active, paused, finished, failing), text.",
        "update_job" => "Change one of this tab's GodTerm jobs (job: id or name): action pause or resume; or name, prompt, cron / every / at, catch_up, until (an end date, or \"none\"). Pause, resume, name and catch_up apply at once; the rest waits for the user's approval in GodTerm (state waiting_for_user).",
        "delete_job" => "Delete one of this tab's GodTerm jobs for good (job: id or name). Waits for the user's approval in GodTerm (state waiting_for_user). To stop it for a while use update_job with action pause.",
        "adopt_loop" => "Turn this tab's own session loop (a /loop or CronCreate job; see session_loops in list_jobs) into a GodTerm job so it survives restarts: copies its prompt and schedule (a dynamic /loop has none: pass cron or every). By default you should then cancel the session loop yourself so it does not fire twice (CronDelete), unless keep_session_loop is true. loop: the loop id (optional when there is one). Also name, catch_up, until. Waits for the user's approval in GodTerm (state waiting_for_user).",
        "list_browsers" => "THIS tab's browsers for GodTerm's BrowserSkill (bsk) provider: the Chrome profiles the user bound to this tab (bound_profiles, the primary first; bound_profile is the primary) and the connected browsers that are them (browsers: instance_id, label, versions, open sessions, and profile_dir and primary saying whose each is). GodTerm has two browser providers: (1) BrowserSkill (bsk) for real Chrome with the user's signed-in accounts, and (2) embedded_browser for isolated localhost/dev/public pages with no logins. Use ONLY this tab's bound BrowserSkill browsers for signed-in tasks, never another browser: if a bound profile is unmatched or unavailable, STOP and ask the user — NEVER fall back to embedded_browser or any other browser MCP. The instance_id goes to `bsk session start --browser <id>`. If a bound profile has state ready but browsers is empty (its Chrome window is closed), pass launch: true (and optional profile: a bound profile_dir) to open that bound Chrome profile and connect BrowserSkill. You never choose or change a tab's browser yourself. No bound_profile: the user has not set one; ask them to choose one (Browser on this tab's bottom bar, or the tab's Browser section in the web app).",
        "browser_status" => "BrowserSkill (bsk) status for THIS tab, read only: installed and version, daemon state, doctor summary, this tab's bound Chrome profiles (bound_profiles, the primary first) with their extension state, and the connected browsers that are them. Use only those; ask the user which when unclear.",
        "embedded_browser" => "The embedded browser: THIS tab's own pages in a separate Chrome with an empty throwaway profile that GodTerm runs, shown beside the terminal in the web app, where the user can also see and click them live. You only see and drive this tab's pages, never another tab's. Use it for localhost and dev servers, local apps and tools, pages you are building, and any public page that needs no login. It has none of the user's cookies or logins (its throwaway cookies and storage are shared by the pages of all GodTerm tabs). For anything that needs the user's accounts (Gmail, X, a signed-in dashboard) use BrowserSkill (bsk) in their real Chrome instead (see list_browsers), never this. action: open (url optional; also device phone|tablet|desktop or width and height), navigate (url; http or https only, a bare localhost:3000 works; file: and chrome: are refused: serve the folder instead), back, forward, reload, screenshot (you get the picture and a file path; full_page true for the whole page), snapshot (numbered clickable and typeable elements, their text and position: refs last until the next snapshot or navigation), click (ref, selector, text, or x and y in viewport pixels), type (text into ref or selector, replacing what is there unless clear false; submit true presses Enter), press (key such as Enter, Tab, Control+A), scroll (dy, dx, or ref or selector into view), hover, text (the visible page text, or selector's; max_chars), html (selector optional), eval (expression), wait (selector, text, gone, ms, or neither to wait for the page to finish loading; timeout_ms), console (level error for errors only; since: the cursor of your last call), network (failed requests; all true for every response), resize (device or width and height), tabs (the page tabs: id, url, title, active, asleep), new_tab (url optional; opens and activates it), switch_tab (id), close_tab (id), status (also owned_pages and asleep_pages), close (closes all of this tab's pages). The browser has page tabs, at most 6: window.open and target=_blank links open as a new tab, and every other action acts on the active tab, so check tabs after a click that may open one. Every result carries the active page url and title. After you change code, reload and check console and network for errors. Close page tabs you no longer need: the pages awake over all tabs are limited. A page nobody used for a while is put to sleep and reloaded on its next use; that result carries woke true and a note, and form input and script state in that page are gone. Your pages close with the tab. Only on when the user turned on Embedded browser in GodTerm's settings.",
        "set_tab_avatar" => "Set THIS tab's avatar, the round picture next to its name in GodTerm's tab list (every tab has a generated pixel avatar until one is set). Once you know what project this tab works on, set it to the project's logo: from_project true finds a logo, icon, favicon or og image in the tab's folder (or its repository root) by itself; or path: an image (PNG, JPEG, GIF, WebP or plain SVG, at most 512 KB) inside the tab's folder. clear true goes back to the generated avatar. Do not change an avatar the user set on purpose unless asked.",
        "list_sibling_tabs" => "List all open GodTerm tabs (id, name, account, harness, folder, state, is_self, running) so you can find another tab to coordinate with or hand work off to. Optional filter narrows by substring on id, name, folder or account.",
        "send_tab_message" => "Send a message, question, or structured handoff from THIS tab to another open GodTerm tab. target: the target tab's id (like t1234 from list_sibling_tabs) or unique tab name. message: the prompt to deliver; GodTerm tags it with this tab's name and id so the receiving tab knows who sent it and can reply back with send_tab_message. If the target tab is busy, the message queues cleanly right behind its current turn.",
        "read_sibling_tab" => "Read another open GodTerm tab's current state and recent turns (or latest screen lines if no transcript exists yet) to check its progress or read its reply. target: tab id (like t1234) or unique tab name. turns: number of recent turns (1-10, default 4).",
        "local_model_lab" => "Autonomous Local Model Lab for inspecting, tuning, benchmarking, and live-testing local Qwen4/oMLX models while the user watches. Actions: status (current options, installed models, benchmark history), configure (switch model_id, apply speed_preset max_speed|balanced|max_reasoning|long_context or individual knobs loop_depth, loop_cd_omega, mtp_enabled, turboquant_kv_enabled, ple_ssd_offload, activation_fp16_enabled, a8_prefill_enabled, burst_decode_mode, memory_guard_tier, restart_server, reload_tab), open_test_tab (open a brand-new visible Qwen4 test tab with optional name, folder, harness, prompt — NEVER reads or modifies existing user Qwen chats), benchmark (stream a live TTFT + decode tok/s test and log to benchmarks.jsonl), history (saved runs + fastest config), web_search (free local DuckDuckGo search via oMLX /v1/web/search).",
        _ => "",
    }
}

pub fn tab_schema(schema: Value) -> Value {
    let mut s = schema;
    if let Some(p) = s.get_mut("properties").and_then(Value::as_object_mut) {
        for k in [
            "tab",
            "archived",
            "account",
            "confirm_token",
            "reissue_token",
        ] {
            p.remove(k);
        }
    }
    s
}

pub fn tab_tool_list() -> Vec<Value> {
    crate::control::TOOLS
        .iter()
        .filter(|t| TAB_TOOLS.contains(&t.name))
        .map(|t| {
            json!({
                "name": t.name,
                "description": tab_description(t.name),
                "inputSchema": tab_schema((t.schema)()),
            })
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct TabAsk {
    pub token: String,
    pub uid: u64,
    pub tool: String,
    pub plan: Value,
    pub question: String,
    pub at: Instant,
    pub asked: i64,
}

pub fn ask_words(tool: &str) -> &'static str {
    match tool {
        "create_job" => "create job",
        "update_job" => "change job",
        "delete_job" => "delete job",
        "adopt_loop" => "keep loop as job",
        _ => "change jobs",
    }
}

#[derive(Debug, Default)]
pub struct TabJobs {
    pub asks: Vec<TabAsk>,

    pub shown: Option<String>,

    pub answers: Vec<(u64, String)>,
}

impl App {
    pub(crate) fn tab_call(&mut self, uid: u64, tool: &str, args: &Value) -> Value {
        match self.tab_call_inner(uid, tool, args) {
            Ok(v) => v,
            Err(e) => json!({"ok": false, "error": e}),
        }
    }

    fn tab_call_inner(&mut self, uid: u64, tool: &str, args: &Value) -> Result<Value, String> {
        let a = self.tab_scoped(uid, tool, args)?;
        if tool == "set_tab_avatar" || tool == "local_model_lab" {
            return Ok(self.control_call(tool, &a));
        }
        if tool == "list_sibling_tabs" {
            return self.tab_list_tabs(uid, &a);
        }
        if tool == "send_tab_message" {
            return self.tab_send_message(uid, &a);
        }
        if tool == "read_sibling_tab" {
            return self.tab_read_tab(uid, &a);
        }
        if tool == "embedded_browser" {
            return Ok(self.embedded_tool_ctx(uid));
        }
        if tool == "tab_terminal" {
            return Ok(self.shell_tool_ctx(uid));
        }
        if matches!(tool, "list_browsers" | "browser_status") {
            return self.browser_tool_for(uid, tool, &a);
        }
        if tool == "list_jobs" {
            let mut v = self.list_jobs_json(&a)?;
            let said: Vec<&str> = self
                .tab_jobs
                .answers
                .iter()
                .filter(|(u, _)| *u == uid)
                .map(|(_, s)| s.as_str())
                .collect();
            if !said.is_empty() {
                v["result"]["your_requests"] = json!(said);
            }
            let waiting: Vec<&str> = self
                .tab_jobs
                .asks
                .iter()
                .filter(|k| k.uid == uid)
                .map(|k| k.question.as_str())
                .collect();
            if !waiting.is_empty() {
                v["result"]["waiting_for_user"] = json!(waiting);
            }
            return Ok(v);
        }
        let (mut plan, question, needs) = self.plan_for(tool, &a)?;

        if matches!(tool, "create_job" | "adopt_loop") {
            if let Some(j) = plan.get_mut("job") {
                j["created_by"] = json!("tab");
            }
        }
        if !needs {
            return self.run_plan(tool, &plan);
        }
        let label = self
            .find_tab(uid)
            .map(|(s, t)| self.panes[s].tabs[t].name())
            .unwrap_or_default();
        let question = format!("The agent in the \"{label}\" tab asks: {question}");
        let mine = self.tab_jobs.asks.iter().filter(|k| k.uid == uid).count();
        if !self
            .tab_jobs
            .asks
            .iter()
            .any(|k| k.uid == uid && k.question == question)
        {
            if mine >= MAX_WAITING {
                return Err(format!(
                    "{MAX_WAITING} job requests from this tab are already waiting for the user: wait for their answer"
                ));
            }
            self.tab_jobs.asks.push(TabAsk {
                token: crate::session_ops::new_uuid()[..8].to_string(),
                uid,
                tool: tool.into(),
                plan,
                question: question.clone(),
                at: Instant::now(),
                asked: chrono::Utc::now().timestamp(),
            });
            crate::log::info(&format!("tab job: t{uid} {tool} asks: {question}"));
            self.flash(format!(
                "The {label} tab asks to change its jobs: it needs your yes or no"
            ));
        }
        Ok(json!({"ok": true, "result": {
            "state": "waiting_for_user",
            "question": question,
            "say": "GodTerm is asking the user to approve this; it is not done yet. Do not repeat the call. Tell the user it is waiting for their yes in GodTerm; list_jobs shows the outcome.",
        }}))
    }

    pub fn tab_ask_answer(&mut self, token: &str, yes: bool) {
        let Some(i) = self.tab_jobs.asks.iter().position(|k| k.token == token) else {
            return;
        };
        let k = self.tab_jobs.asks.remove(i);
        if self.tab_jobs.shown.as_deref() == Some(token) {
            self.tab_jobs.shown = None;
        }
        let note = if !yes {
            format!("declined by the user: {}", k.question)
        } else if self.find_tab(k.uid).is_none() {
            format!("not done, the tab is gone: {}", k.question)
        } else {
            match self.run_plan(&k.tool, &k.plan) {
                Ok(v) => format!(
                    "approved and done: {}",
                    v["result"]["say"]
                        .as_str()
                        .or(v["say"].as_str())
                        .unwrap_or(&k.question)
                ),
                Err(e) => format!("approved but failed ({e}): {}", k.question),
            }
        };
        crate::log::info(&format!("tab job: t{} {note}", k.uid));
        self.flash(note.chars().take(100).collect::<String>());
        self.tab_jobs.answers.push((k.uid, note));
        if self.tab_jobs.answers.len() > 20 {
            self.tab_jobs.answers.remove(0);
        }
    }

    pub fn tab_ask_answer_remote(&mut self, token: &str, yes: bool) -> Result<String, String> {
        if !self.tab_jobs.asks.iter().any(|k| k.token == token) {
            return Err("that question is no longer open".into());
        }
        if matches!(&self.modal, Modal::ConfirmTabJob(t) if t == token) {
            self.modal = Modal::None;
        }
        self.tab_ask_answer(token, yes);
        Ok("answered".into())
    }

    pub fn tab_asks_json(&self) -> Vec<Value> {
        self.tab_jobs
            .asks
            .iter()
            .map(|k| {
                let name = self
                    .find_tab(k.uid)
                    .map(|(s, t)| self.panes[s].tabs[t].name());
                json!({
                    "id": format!("tabask:{}", k.token), "kind": "tabjob",
                    "tab": if name.is_some() { json!(k.uid) } else { Value::Null },
                    "name": name, "tool": k.tool, "what": ask_words(&k.tool),
                    "question": k.question, "choices": ["yes", "no"],
                    "asked_at": k.asked, "expires_at": k.asked + ASK_FOR.as_secs() as i64,
                })
            })
            .collect()
    }

    pub fn tab_jobs_tick(&mut self) {
        if self.tab_jobs.asks.is_empty() && self.tab_jobs.shown.is_none() {
            return;
        }
        if let Some(tok) = self.tab_jobs.shown.clone() {
            let still = matches!(&self.modal, Modal::ConfirmTabJob(t) if *t == tok);
            if !still {
                self.tab_jobs.shown = None;
            }
        }
        let old: Vec<String> = self
            .tab_jobs
            .asks
            .iter()
            .filter(|k| crate::clock::age(k.at) > ASK_FOR)
            .map(|k| k.token.clone())
            .collect();
        for t in old {
            if let Some(k) = self.tab_jobs.asks.iter().find(|k| k.token == t) {
                let note = format!("expired, the user did not answer: {}", k.question);
                self.tab_jobs.answers.push((k.uid, note));
            }
            self.tab_jobs.asks.retain(|k| k.token != t);
            if matches!(&self.modal, Modal::ConfirmTabJob(x) if *x == t) {
                self.modal = Modal::None;
                self.tab_jobs.shown = None;
            }
        }
        if matches!(self.modal, Modal::None) && self.tab_jobs.shown.is_none() {
            if let Some(k) = self.tab_jobs.asks.first() {
                self.tab_jobs.shown = Some(k.token.clone());
                self.modal = Modal::ConfirmTabJob(k.token.clone());
            }
        }
    }

    pub fn tab_ask_text(&self, token: &str) -> Option<(String, String)> {
        let k = self.tab_jobs.asks.iter().find(|k| k.token == token)?;
        let tab = self
            .find_tab(k.uid)
            .map(|(s, t)| {
                format!(
                    "{} on {}",
                    self.panes[s].tabs[t].name(),
                    self.describe_tab(s)
                )
            })
            .unwrap_or_else(|| tab_id(k.uid));
        Some((tab, k.question.clone()))
    }

    pub fn qwen_opencode_mcp(&self, uid: u64) -> Option<Value> {
        if !self.cfg.tabs.jobs_tools {
            return None;
        }
        let shared = shared_token()?;
        let exe = std::env::current_exe().unwrap_or_else(|_| "godterm".into());
        Some(mcp_server_json(&exe, &shared, uid))
    }

    pub fn tab_jobs_launch(
        &self,
        h: Harness,
        uid: u64,
        config_dir: &Path,
        args: &mut Vec<String>,
        plan: bool,
    ) -> Vec<(String, String)> {
        if !h.has_tab_tools() {
            return vec![];
        }

        let off = |args: &mut Vec<String>| {
            if h == Harness::OpenCode && plan {
                opencode_launch(uid, None, true, args)
            } else {
                vec![]
            }
        };
        if h == Harness::Grok {
            write_grok_server(
                config_dir,
                &std::env::current_exe().unwrap_or_else(|_| "godterm".into()),
                self.cfg.tabs.jobs_tools && shared_token().is_some(),
            );
        }
        if h == Harness::Antigravity {
            let on = self.cfg.tabs.jobs_tools && shared_token().is_some();
            let exe = std::env::current_exe().unwrap_or_else(|_| "godterm".into());
            if !crate::antigravity::write_mcp(config_dir, &exe, on) {
                return vec![];
            }
        }
        if !self.cfg.tabs.jobs_tools {
            return off(args);
        }
        let Some(shared) = shared_token() else {
            return off(args);
        };
        let exe = std::env::current_exe().unwrap_or_else(|_| "godterm".into());
        match extend_launch_for(h, &exe, &shared, uid, args, config_dir, plan) {
            Ok(x) => x.env,
            Err(e) => {
                crate::log::error(&format!("tab job tools for t{uid}: {e:#}"));
                off(args)
            }
        }
    }

    pub(crate) fn resolve_sibling_tab(&self, raw: &str) -> Result<(usize, usize), String> {
        let q = raw.trim();
        if q.is_empty() {
            return Err(
                "target tab is required (pass an id like t1234 or tab name from list_tabs)".into(),
            );
        }
        // 1. Direct uid match ("t1234" or "1234")
        let num = q
            .strip_prefix('t')
            .or_else(|| q.strip_prefix('T'))
            .unwrap_or(q);
        if let Ok(u) = num.parse::<u64>() {
            if let Some(pos) = self.find_tab(u) {
                return Ok(pos);
            }
            return Err(format!(
                "no open tab with id t{u} (call list_tabs to see open tabs)"
            ));
        }
        // 2. Exact case-insensitive name match
        let lq = q.to_lowercase();
        let mut exact = Vec::new();
        let mut partial = Vec::new();
        for (s, slot) in self.panes.iter().enumerate() {
            for (t, tab) in slot.tabs.iter().enumerate() {
                let name = tab.name().to_lowercase();
                if name == lq {
                    exact.push((s, t));
                } else if name.contains(&lq)
                    || tab.cwd.to_string_lossy().to_lowercase().contains(&lq)
                {
                    partial.push((s, t));
                }
            }
        }
        if exact.len() == 1 {
            return Ok(exact[0]);
        }
        if exact.len() > 1 {
            let list: Vec<String> = exact
                .iter()
                .map(|&(s, t)| {
                    format!(
                        "{} ({})",
                        self.panes[s].tabs[t].name(),
                        tab_id(self.panes[s].tabs[t].uid)
                    )
                })
                .collect();
            return Err(format!(
                "multiple tabs named \"{q}\": {} — pass an id like t1234",
                list.join(", ")
            ));
        }
        if partial.len() == 1 {
            return Ok(partial[0]);
        }
        if partial.len() > 1 {
            let list: Vec<String> = partial
                .iter()
                .take(8)
                .map(|&(s, t)| {
                    format!(
                        "{} ({})",
                        self.panes[s].tabs[t].name(),
                        tab_id(self.panes[s].tabs[t].uid)
                    )
                })
                .collect();
            return Err(format!(
                "ambiguous target \"{q}\": {} — pass an id like t1234",
                list.join(", ")
            ));
        }
        Err(format!(
            "no open tab matches \"{q}\" (call list_tabs to see open tabs)"
        ))
    }

    pub(crate) fn tab_list_tabs(&self, uid: u64, args: &Value) -> Result<Value, String> {
        let filter = args
            .get("filter")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty());
        let mut tabs = Vec::new();
        for (s, slot) in self.panes.iter().enumerate() {
            let acct_label = slot
                .account
                .and_then(|a| self.cfg.accounts.get(a))
                .map(|a| a.display().to_string());
            let harness = slot
                .account
                .and_then(|a| self.cfg.accounts.get(a))
                .map(|a| a.harness().name().to_string());
            for (t, tab) in slot.tabs.iter().enumerate() {
                let id = tab_id(tab.uid);
                let name = tab.name();
                let folder = crate::config::tilde(&tab.cwd);
                if let Some(ref f) = filter {
                    let hay = format!(
                        "{} {} {} {}",
                        id.to_lowercase(),
                        name.to_lowercase(),
                        folder.to_lowercase(),
                        acct_label.as_deref().unwrap_or("").to_lowercase()
                    );
                    if !hay.contains(f.as_str()) {
                        continue;
                    }
                }
                tabs.push(json!({
                    "id": id,
                    "name": name,
                    "account": acct_label,
                    "harness": harness,
                    "folder": folder,
                    "state": self.state_word(s, t),
                    "running": tab.is_running() || tab.pending.is_some() || tab.suspended,
                    "is_self": tab.uid == uid,
                }));
            }
        }
        Ok(json!({
            "ok": true,
            "result": {
                "self": tab_id(uid),
                "cross_tab_messaging": self.cfg.tabs.cross_tab_messaging,
                "tabs": tabs,
            }
        }))
    }

    pub(crate) fn tab_send_message(&mut self, uid: u64, args: &Value) -> Result<Value, String> {
        if !self.cfg.tabs.cross_tab_messaging {
            return Err(
                "cross-tab messaging is disabled in Settings (tabs.cross_tab_messaging)".into(),
            );
        }
        let target_raw = args
            .get("target")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let message = args
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if message.is_empty() {
            return Err("message must not be empty".into());
        }
        if message.len() > 16_000 {
            return Err("message exceeds 16000 characters".into());
        }
        let (ts, tt) = self.resolve_sibling_tab(target_raw)?;
        let target_uid = self.panes[ts].tabs[tt].uid;
        if target_uid == uid {
            return Err("cannot send_tab_message to your own tab".into());
        }
        let target_tab = &self.panes[ts].tabs[tt];
        if !target_tab.is_running() && target_tab.pending.is_none() && !target_tab.suspended {
            return Err(format!(
                "tab {} ({}) is not running (ended or never started)",
                target_tab.name(),
                tab_id(target_uid)
            ));
        }
        let target_name = target_tab.name();
        let target_state = self.state_word(ts, tt);
        let (sender_name, sender_folder) = self
            .find_tab(uid)
            .map(|(s, t)| {
                let tab = &self.panes[s].tabs[t];
                (tab.name(), crate::config::tilde(&tab.cwd))
            })
            .unwrap_or_else(|| (tab_id(uid), String::new()));
        let formatted = if message.starts_with("[Cross-tab message from ") {
            message.to_string()
        } else {
            format!(
                "[Cross-tab message from \"{sender_name}\" ({}, {sender_folder})]:\n{message}\n(If you need to reply back to \"{sender_name}\", call send_tab_message with target=\"{}\".)",
                tab_id(uid),
                tab_id(uid)
            )
        };
        let delivery_id = self.deliver_request(target_uid, &formatted);
        crate::log::info(&format!(
            "cross-tab: {} ({sender_name}) -> {} ({target_name}) delivery #{delivery_id}",
            tab_id(uid),
            tab_id(target_uid)
        ));
        self.flash(format!("Cross-tab message: {sender_name} → {target_name}"));
        Ok(json!({
            "ok": true,
            "result": {
                "from": tab_id(uid),
                "target": tab_id(target_uid),
                "target_name": target_name,
                "target_state": target_state,
                "delivery_id": delivery_id,
                "status": "sent",
            }
        }))
    }

    pub(crate) fn tab_read_tab(&self, uid: u64, args: &Value) -> Result<Value, String> {
        if !self.cfg.tabs.cross_tab_messaging {
            return Err(
                "cross-tab messaging is disabled in Settings (tabs.cross_tab_messaging)".into(),
            );
        }
        let target_raw = args
            .get("target")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let (ts, tt) = self.resolve_sibling_tab(target_raw)?;
        let tab = &self.panes[ts].tabs[tt];
        let target_uid = tab.uid;
        let n = args
            .get("turns")
            .and_then(Value::as_u64)
            .unwrap_or(4)
            .clamp(1, 10) as usize;
        let turns: Vec<Value> = self
            .transcript_path(ts, tt)
            .map(|path| {
                crate::sessions::recent_turns(&path, n)
                    .into_iter()
                    .map(|x| {
                        json!({
                            "at": x.at,
                            "user": crate::sessions::first_sentences(&x.user, 400),
                            "reply": x.reply.map(|r| crate::sessions::first_sentences(&r, 1200)),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let screen_tail: Vec<String> = if turns.is_empty() {
            self.tab_screen(ts, tt)
                .lines()
                .map(str::trim_end)
                .filter(|l| !l.trim().is_empty())
                .rev()
                .take(20)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .map(str::to_string)
                .collect()
        } else {
            Vec::new()
        };
        Ok(json!({
            "ok": true,
            "result": {
                "from": tab_id(uid),
                "target": tab_id(target_uid),
                "name": tab.name(),
                "folder": crate::config::tilde(&tab.cwd),
                "state": self.state_word(ts, tt),
                "turns": turns,
                "screen_tail": screen_tail,
            }
        }))
    }
}

pub fn shared_token() -> Option<String> {
    crate::control::brain_token().or_else(|| cfg!(test).then(|| "test-shared-token".to_string()))
}
