use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde_json::{json, Value};

use crate::web::tap::Outbox;

const MAX_RAW_SNAPSHOT: usize = 256 * 1024;
const MAX_LOG_BYTES: usize = 512 * 1024;
const MAX_JSONL_BYTES: usize = 512 * 1024;
const SCROLLBACK_LINES: usize = 3000;
const DEFAULT_COLS: u16 = 100;
const DEFAULT_ROWS: u16 = 22;

#[derive(Clone)]
pub struct Ctx {
    pub uid: u64,
    pub cwd: PathBuf,
}

struct ShellState {
    parser: vt100::Parser,
    raw: VecDeque<u8>,
    clean_tail: VecDeque<u8>,
    seq: u64,
    running: bool,
    exit_code: Option<u32>,
    cols: u16,
    rows: u16,
    last_actor: String,
    last_activity_ms: u64,
    command_count: u64,
    user_line: String,
    dirty_for_app: bool,
}

struct ShellSession {
    uid: u64,
    cwd: PathBuf,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    child: Mutex<Option<Box<dyn Child + Send + Sync>>>,
    clients: Mutex<HashMap<u64, Arc<Outbox>>>,
    state: Mutex<ShellState>,
    cv: Condvar,
    closed: AtomicBool,
    out_gen: AtomicU64,
}

#[derive(Default)]
struct Registry {
    sessions: HashMap<u64, Arc<ShellSession>>,
    changed: bool,
}

fn registry() -> &'static Mutex<Registry> {
    static R: OnceLock<Mutex<Registry>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Registry::default()))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn history_dir() -> PathBuf {
    crate::config::app_home().join("tab-terminals")
}

pub fn log_path(uid: u64) -> PathBuf {
    history_dir().join(format!("t{uid}.log"))
}

pub fn jsonl_path(uid: u64) -> PathBuf {
    history_dir().join(format!("t{uid}.jsonl"))
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b {
            i += 1;
            if i >= bytes.len() {
                break;
            }
            match bytes[i] {
                b'[' => {
                    i += 1;
                    while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                        i += 1;
                    }
                    if i < bytes.len() {
                        i += 1;
                    }
                }
                b']' => {
                    i += 1;
                    while i < bytes.len() {
                        if bytes[i] == 0x07 {
                            i += 1;
                            break;
                        }
                        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
                            i += 2;
                            break;
                        }
                        i += 1;
                    }
                }
                b'(' | b')' | b'*' | b'+' => {
                    i = (i + 2).min(bytes.len());
                }
                _ => {
                    i += 1;
                }
            }
            continue;
        }
        if bytes[i] == b'\r' {
            i += 1;
            continue;
        }
        if bytes[i] == 0x07 || bytes[i] == 0x08 {
            i += 1;
            continue;
        }
        let ch = input[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn append_capped(path: &Path, data: &[u8], cap: usize) {
    if data.is_empty() {
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.len() as usize + data.len() > cap {
            if let Ok(existing) = std::fs::read(path) {
                let keep = cap / 2;
                let start = existing.len().saturating_sub(keep);
                let mut trimmed = existing[start..].to_vec();
                if let Some(pos) = trimmed.iter().position(|&b| b == b'\n') {
                    trimmed.drain(..=pos);
                }
                trimmed.extend_from_slice(data);
                let _ = crate::config::write_private(path, trimmed);
                return;
            }
        }
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(data);
    }
}

fn record_event(uid: u64, actor: &str, kind: &str, text: &str, cwd: &Path) {
    let line = json!({
        "ts_ms": now_ms(),
        "actor": actor,
        "kind": kind,
        "text": text,
        "cwd": cwd.to_string_lossy(),
    })
    .to_string();
    let mut bytes = line.into_bytes();
    bytes.push(b'\n');
    append_capped(&jsonl_path(uid), &bytes, MAX_JSONL_BYTES);
}

fn real_user_home() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if let Some(ref h) = home {
        let s = h.to_string_lossy();
        if !s.contains("/.godterm/accounts/") && !s.contains("\\.godterm\\accounts\\") {
            return Some(h.clone());
        }
    }
    dirs::home_dir()
}

fn default_shell_cmd(cwd: &Path) -> CommandBuilder {
    #[cfg(windows)]
    let mut cmd = {
        let shell = std::env::var("COMSPEC").unwrap_or_else(|_| "powershell.exe".into());
        CommandBuilder::new(shell)
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let shell = std::env::var("SHELL")
            .ok()
            .filter(|s| !s.trim().is_empty() && Path::new(s).exists())
            .or_else(|| {
                for cand in ["/bin/zsh", "/bin/bash", "/bin/sh"] {
                    if Path::new(cand).exists() {
                        return Some(cand.to_string());
                    }
                }
                None
            })
            .unwrap_or_else(|| "/bin/sh".to_string());
        let mut c = CommandBuilder::new(&shell);
        if shell.ends_with("zsh") || shell.ends_with("bash") {
            c.arg("-l");
        }
        c
    };

    if cwd.is_dir() {
        cmd.cwd(cwd);
    } else if let Some(h) = real_user_home() {
        cmd.cwd(h);
    }
    if let Some(h) = real_user_home() {
        cmd.env("HOME", h);
    }
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("GODTERM_TAB_SHELL", "1");
    cmd.env("DO_NOT_TRACK", "1");
    cmd
}

impl ShellSession {
    fn spawn(uid: u64, cwd: PathBuf, cols: u16, rows: u16, actor: &str) -> Result<Arc<Self>, String> {
        let cols = cols.clamp(20, 400);
        let rows = rows.clamp(6, 200);
        let pty = native_pty_system();
        let pair = pty
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("openpty failed: {e}"))?;

        let cmd = default_shell_cmd(&cwd);
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("spawn shell failed: {e}"))?;
        drop(pair.slave);

        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("pty reader failed: {e}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("pty writer failed: {e}"))?;

        let session = Arc::new(Self {
            uid,
            cwd: cwd.clone(),
            writer: Mutex::new(Some(writer)),
            master: Mutex::new(Some(pair.master)),
            child: Mutex::new(Some(child)),
            clients: Mutex::new(HashMap::new()),
            state: Mutex::new(ShellState {
                parser: vt100::Parser::new(rows, cols, SCROLLBACK_LINES),
                raw: VecDeque::with_capacity(64 * 1024),
                clean_tail: VecDeque::with_capacity(32 * 1024),
                seq: 0,
                running: true,
                exit_code: None,
                cols,
                rows,
                last_actor: actor.to_string(),
                last_activity_ms: now_ms(),
                command_count: 0,
                user_line: String::new(),
                dirty_for_app: true,
            }),
            cv: Condvar::new(),
            closed: AtomicBool::new(false),
            out_gen: AtomicU64::new(0),
        });

        record_event(uid, actor, "open", "", &cwd);

        let s_read = Arc::clone(&session);
        let _ = std::thread::Builder::new()
            .name(format!("tab-shell-{uid}"))
            .spawn(move || s_read.read_loop(reader));

        Ok(session)
    }

    fn read_loop(self: Arc<Self>, mut reader: Box<dyn Read + Send>) {
        let mut buf = [0u8; 8192];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    let chunk = &buf[..n];
                    let text_lossy = String::from_utf8_lossy(chunk);
                    let clean = strip_ansi(&text_lossy);
                    if !clean.is_empty() {
                        append_capped(&log_path(self.uid), clean.as_bytes(), MAX_LOG_BYTES);
                    }
                    {
                        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
                        crate::pane::process_guarded(&mut st.parser, chunk, SCROLLBACK_LINES);
                        for &b in chunk {
                            if st.raw.len() >= MAX_RAW_SNAPSHOT {
                                st.raw.pop_front();
                            }
                            st.raw.push_back(b);
                        }
                        for &b in clean.as_bytes() {
                            if st.clean_tail.len() >= 64 * 1024 {
                                st.clean_tail.pop_front();
                            }
                            st.clean_tail.push_back(b);
                        }
                        st.seq = st.seq.wrapping_add(1);
                        st.last_activity_ms = now_ms();
                    }
                    self.out_gen.fetch_add(1, Ordering::Relaxed);
                    self.cv.notify_all();

                    let outs: Vec<Arc<Outbox>> = {
                        let cl = self.clients.lock().unwrap_or_else(|e| e.into_inner());
                        cl.values().cloned().collect()
                    };
                    for out in outs {
                        out.shell_output(self.uid, chunk);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }

        let code = self
            .child
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
            .and_then(|c| c.wait().ok())
            .map(|s| s.exit_code());

        {
            let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
            st.running = false;
            st.exit_code = code;
            st.last_activity_ms = now_ms();
            st.dirty_for_app = true;
        }
        self.cv.notify_all();
        record_event(
            self.uid,
            "system",
            "exit",
            &code.map(|c| format!("exit {c}")).unwrap_or_else(|| "exited".into()),
            &self.cwd,
        );

        let msg = json!({
            "t": "shell",
            "op": "exited",
            "tab": self.uid,
            "code": code,
        })
        .to_string();
        let outs: Vec<Arc<Outbox>> = {
            let cl = self.clients.lock().unwrap_or_else(|e| e.into_inner());
            cl.values().cloned().collect()
        };
        for out in outs {
            out.text(msg.clone());
        }
        if let Ok(mut reg) = registry().lock() {
            reg.changed = true;
        }
    }

    fn write_bytes(&self, bytes: &[u8], actor: &str, record_input: bool) -> Result<(), String> {
        let mut w_guard = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        let Some(w) = w_guard.as_mut() else {
            return Err("shell is closed".into());
        };
        w.write_all(bytes)
            .and_then(|_| w.flush())
            .map_err(|e| format!("write to shell failed: {e}"))?;
        drop(w_guard);

        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.last_actor = actor.to_string();
        st.last_activity_ms = now_ms();
        if record_input && actor == "user" {
            let s = String::from_utf8_lossy(bytes);
            for ch in s.chars() {
                match ch {
                    '\r' | '\n' => {
                        let cmd = st.user_line.trim().to_string();
                        st.user_line.clear();
                        if !cmd.is_empty() {
                            st.command_count += 1;
                            record_event(self.uid, "user", "input", &cmd, &self.cwd);
                        }
                    }
                    '\x7f' | '\x08' => {
                        st.user_line.pop();
                    }
                    '\x03' | '\x15' => {
                        st.user_line.clear();
                    }
                    c if !c.is_control() => {
                        if st.user_line.len() < 4096 {
                            st.user_line.push(c);
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn resize(&self, cols: u16, rows: u16) {
        let cols = cols.clamp(20, 400);
        let rows = rows.clamp(6, 200);
        if let Some(m) = self.master.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = m.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            });
        }
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.cols != cols || st.rows != rows {
            st.cols = cols;
            st.rows = rows;
            st.parser.screen_mut().set_size(rows, cols);
        }
    }

    fn subscribe(&self, client: u64, out: Arc<Outbox>) {
        self.clients
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(client, out);
    }

    fn unsubscribe(&self, client: u64) {
        self.clients
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&client);
    }

    fn snapshot_payload(&self) -> (String, u16, u16, bool) {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let raw_bytes: Vec<u8> = st.raw.iter().copied().collect();
        let snap = String::from_utf8_lossy(&raw_bytes).into_owned();
        (snap, st.cols, st.rows, st.running)
    }

    fn screen_text(&self, max_lines: Option<usize>) -> (String, (u16, u16), bool) {
        let st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let screen = st.parser.screen();
        let mut text = screen.contents();
        if let Some(limit) = max_lines {
            let lines: Vec<&str> = text.lines().collect();
            if lines.len() > limit {
                text = lines[lines.len() - limit..].join("\n");
            }
        }
        (text, screen.cursor_position(), st.running)
    }

    fn wait_for_settle(&self, start_seq: u64, wait_ms: u64) -> String {
        let max_wait = Duration::from_millis(wait_ms.clamp(100, 30_000));
        let settle = Duration::from_millis(350);
        let deadline = Instant::now() + max_wait;
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut seen_seq = start_seq;
        let mut last_change = Instant::now();
        let mut got_any = st.seq != start_seq;
        let start_tail_len = st.clean_tail.len();

        while Instant::now() < deadline && st.running {
            let rem = deadline.saturating_duration_since(Instant::now());
            let step = if got_any {
                let since = last_change.elapsed();
                if since >= settle {
                    break;
                }
                (settle - since).min(rem)
            } else {
                rem.min(Duration::from_millis(250))
            };
            let (guard, _) = self
                .cv
                .wait_timeout(st, step)
                .unwrap_or_else(|e| e.into_inner());
            st = guard;
            if st.seq != seen_seq {
                seen_seq = st.seq;
                got_any = true;
                last_change = Instant::now();
            }
        }

        let tail: Vec<u8> = st.clean_tail.iter().copied().collect();
        let slice = if tail.len() > start_tail_len {
            &tail[start_tail_len..]
        } else {
            let keep = tail.len().min(8192);
            &tail[tail.len() - keep..]
        };
        String::from_utf8_lossy(slice).into_owned()
    }

    fn kill(&self) {
        self.closed.store(true, Ordering::Relaxed);
        if let Some(mut child) = self.child.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.writer.lock().unwrap_or_else(|e| e.into_inner()).take();
        self.master.lock().unwrap_or_else(|e| e.into_inner()).take();
        self.clients.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        st.running = false;
        self.cv.notify_all();
    }
}

fn get_or_spawn(ctx: &Ctx, cols: u16, rows: u16, actor: &str, restart_if_exited: bool) -> Result<Arc<ShellSession>, String> {
    let existing = {
        let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
        reg.sessions.get(&ctx.uid).cloned()
    };
    if let Some(s) = existing {
        let running = s.state.lock().unwrap_or_else(|e| e.into_inner()).running;
        if running || !restart_if_exited {
            return Ok(s);
        }
        s.kill();
    }
    let s = ShellSession::spawn(ctx.uid, ctx.cwd.clone(), cols, rows, actor)?;
    {
        let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
        reg.sessions.insert(ctx.uid, Arc::clone(&s));
        reg.changed = true;
    }
    Ok(s)
}

pub fn live_uids() -> Vec<u64> {
    let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
    let mut out: Vec<u64> = reg
        .sessions
        .iter()
        .filter_map(|(&uid, s)| {
            let running = s.state.lock().unwrap_or_else(|e| e.into_inner()).running;
            running.then_some(uid)
        })
        .collect();
    out.sort_unstable();
    out
}

pub fn drop_client(client: u64) {
    let sessions: Vec<Arc<ShellSession>> = {
        let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
        reg.sessions.values().cloned().collect()
    };
    for s in sessions {
        s.unsubscribe(client);
    }
}

pub fn tick(live_tabs: &[u64]) -> bool {
    let live_set: HashSet<u64> = live_tabs.iter().copied().collect();
    let mut removed = Vec::new();
    let changed = {
        let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
        let dead: Vec<u64> = reg
            .sessions
            .keys()
            .copied()
            .filter(|u| !live_set.contains(u))
            .collect();
        for u in dead {
            if let Some(s) = reg.sessions.remove(&u) {
                removed.push(s);
                reg.changed = true;
            }
        }
        std::mem::take(&mut reg.changed)
    };
    for s in removed {
        s.kill();
    }
    changed
}

pub fn write_binary_input(uid: u64, bytes: &[u8]) {
    let sess = {
        let reg = registry().lock().unwrap_or_else(|e| e.into_inner());
        reg.sessions.get(&uid).cloned()
    };
    if let Some(s) = sess {
        let _ = s.write_bytes(bytes, "user", true);
    }
}

fn read_history_entries(uid: u64, limit: usize, search: Option<&str>) -> Vec<Value> {
    let Ok(raw) = std::fs::read_to_string(jsonl_path(uid)) else {
        return vec![];
    };
    let needle = search.map(|s| s.to_lowercase());
    let mut items: Vec<Value> = raw
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| {
            let Some(ref q) = needle else { return true };
            v.get("text")
                .and_then(Value::as_str)
                .map(|t| t.to_lowercase().contains(q))
                .unwrap_or(false)
        })
        .collect();
    if items.len() > limit {
        items.drain(..items.len() - limit);
    }
    items
}

fn read_history_log_tail(uid: u64, max_chars: usize, search: Option<&str>) -> String {
    let Ok(raw) = std::fs::read_to_string(log_path(uid)) else {
        return String::new();
    };
    let text = if let Some(q) = search {
        let ql = q.to_lowercase();
        raw.lines()
            .filter(|l| l.to_lowercase().contains(&ql))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        raw
    };
    if text.len() <= max_chars {
        return text;
    }
    let mut start = text.len() - max_chars;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    text[start..].to_string()
}

pub fn handle_web(ctx: &Ctx, client: u64, out: &Arc<Outbox>, v: &Value) {
    let op = v["op"].as_str().unwrap_or("");
    let id = v["id"].clone();
    let reply = |mut body: Value| {
        if let Some(o) = body.as_object_mut() {
            o.insert("t".into(), json!("shell"));
            o.insert("id".into(), id.clone());
            o.insert("tab".into(), json!(ctx.uid));
            o.insert("op".into(), json!(op));
        }
        out.text(body.to_string());
    };

    match op {
        "open" => {
            let cols = v["cols"].as_u64().unwrap_or(DEFAULT_COLS as u64) as u16;
            let rows = v["rows"].as_u64().unwrap_or(DEFAULT_ROWS as u64) as u16;
            match get_or_spawn(ctx, cols, rows, "user", true) {
                Ok(s) => {
                    s.subscribe(client, Arc::clone(out));
                    if cols >= 20 && rows >= 6 {
                        s.resize(cols, rows);
                    }
                    let (snap, c, r, running) = s.snapshot_payload();
                    reply(json!({
                        "ok": true,
                        "cols": c,
                        "rows": r,
                        "running": running,
                        "cwd": s.cwd.to_string_lossy(),
                        "snapshot": snap,
                        "history_path": log_path(ctx.uid).to_string_lossy(),
                    }));
                }
                Err(e) => reply(json!({"ok": false, "error": e})),
            }
        }
        "restart" => {
            let cols = v["cols"].as_u64().unwrap_or(DEFAULT_COLS as u64) as u16;
            let rows = v["rows"].as_u64().unwrap_or(DEFAULT_ROWS as u64) as u16;
            if let Some(old) = registry()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .sessions
                .remove(&ctx.uid)
            {
                old.kill();
            }
            match get_or_spawn(ctx, cols, rows, "user", true) {
                Ok(s) => {
                    s.subscribe(client, Arc::clone(out));
                    let (snap, c, r, running) = s.snapshot_payload();
                    reply(json!({
                        "ok": true,
                        "cols": c,
                        "rows": r,
                        "running": running,
                        "cwd": s.cwd.to_string_lossy(),
                        "snapshot": snap,
                        "history_path": log_path(ctx.uid).to_string_lossy(),
                    }));
                }
                Err(e) => reply(json!({"ok": false, "error": e})),
            }
        }
        "input" => {
            let data = v["data"].as_str().unwrap_or("");
            let sess = registry()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .sessions
                .get(&ctx.uid)
                .cloned();
            if let Some(s) = sess {
                let _ = s.write_bytes(data.as_bytes(), "user", true);
            }
        }
        "resize" => {
            let cols = v["cols"].as_u64().unwrap_or(DEFAULT_COLS as u64) as u16;
            let rows = v["rows"].as_u64().unwrap_or(DEFAULT_ROWS as u64) as u16;
            let sess = registry()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .sessions
                .get(&ctx.uid)
                .cloned();
            if let Some(s) = sess {
                s.resize(cols, rows);
            }
        }
        "close" => {
            let sess = registry()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .sessions
                .get(&ctx.uid)
                .cloned();
            if let Some(s) = sess {
                s.unsubscribe(client);
            }
            reply(json!({"ok": true}));
        }
        "kill" => {
            let old = {
                let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
                let old = reg.sessions.remove(&ctx.uid);
                if old.is_some() {
                    reg.changed = true;
                }
                old
            };
            if let Some(s) = old {
                s.kill();
            }
            reply(json!({"ok": true}));
        }
        "history" => {
            let limit = v["limit"].as_u64().unwrap_or(50).min(200) as usize;
            let max_chars = v["max_chars"].as_u64().unwrap_or(16_000).min(64_000) as usize;
            let search = v["search"].as_str().filter(|s| !s.trim().is_empty());
            reply(json!({
                "ok": true,
                "events": read_history_entries(ctx.uid, limit, search),
                "output_tail": read_history_log_tail(ctx.uid, max_chars, search),
                "history_path": log_path(ctx.uid).to_string_lossy(),
                "events_path": jsonl_path(ctx.uid).to_string_lossy(),
            }));
        }
        _ => reply(json!({"ok": false, "error": format!("unknown shell op: {op}")})),
    }
}

fn named_key_bytes(key: &str) -> Option<&'static [u8]> {
    match key.to_ascii_lowercase().as_str() {
        "enter" | "return" => Some(b"\r"),
        "tab" => Some(b"\t"),
        "esc" | "escape" => Some(b"\x1b"),
        "ctrl+c" | "control+c" | "c-c" => Some(b"\x03"),
        "ctrl+d" | "control+d" | "c-d" => Some(b"\x04"),
        "ctrl+z" | "control+z" | "c-z" => Some(b"\x1a"),
        "ctrl+l" | "control+l" | "c-l" => Some(b"\x0c"),
        "up" | "arrowup" => Some(b"\x1b[A"),
        "down" | "arrowdown" => Some(b"\x1b[B"),
        "right" | "arrowright" => Some(b"\x1b[C"),
        "left" | "arrowleft" => Some(b"\x1b[D"),
        "backspace" => Some(b"\x7f"),
        _ => None,
    }
}

pub fn run(ctx: &Ctx, args: &Value) -> Value {
    let action = args["action"].as_str().unwrap_or("status");
    let custom_cwd = args["cwd"]
        .as_str()
        .map(PathBuf::from)
        .filter(|p| p.is_dir());
    let eff_ctx = Ctx {
        uid: ctx.uid,
        cwd: custom_cwd.unwrap_or_else(|| ctx.cwd.clone()),
    };

    match action {
        "status" => {
            let sess = registry()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .sessions
                .get(&ctx.uid)
                .cloned();
            let recent = read_history_entries(ctx.uid, 10, None);
            if let Some(s) = sess {
                let st = s.state.lock().unwrap_or_else(|e| e.into_inner());
                json!({
                    "ok": true,
                    "result": {
                        "open": true,
                        "running": st.running,
                        "exit_code": st.exit_code,
                        "cwd": s.cwd.to_string_lossy(),
                        "cols": st.cols,
                        "rows": st.rows,
                        "last_actor": st.last_actor,
                        "command_count": st.command_count,
                        "recent_commands": recent,
                        "history_path": log_path(ctx.uid).to_string_lossy(),
                        "events_path": jsonl_path(ctx.uid).to_string_lossy(),
                    }
                })
            } else {
                json!({
                    "ok": true,
                    "result": {
                        "open": false,
                        "running": false,
                        "cwd": eff_ctx.cwd.to_string_lossy(),
                        "recent_commands": recent,
                        "history_path": log_path(ctx.uid).to_string_lossy(),
                        "events_path": jsonl_path(ctx.uid).to_string_lossy(),
                    }
                })
            }
        }
        "open" => {
            let cols = args["cols"].as_u64().unwrap_or(DEFAULT_COLS as u64) as u16;
            let rows = args["rows"].as_u64().unwrap_or(DEFAULT_ROWS as u64) as u16;
            match get_or_spawn(&eff_ctx, cols, rows, "agent", true) {
                Ok(s) => {
                    let seq = s.state.lock().unwrap_or_else(|e| e.into_inner()).seq;
                    let _ = s.wait_for_settle(seq, 600);
                    let (screen, cursor, running) = s.screen_text(None);
                    json!({
                        "ok": true,
                        "result": {
                            "open": true,
                            "running": running,
                            "cwd": s.cwd.to_string_lossy(),
                            "cursor": {"row": cursor.0, "col": cursor.1},
                            "screen": screen,
                            "history_path": log_path(ctx.uid).to_string_lossy(),
                        }
                    })
                }
                Err(e) => json!({"ok": false, "error": e}),
            }
        }
        "run" => {
            let cmd = args["command"].as_str().unwrap_or("").trim_end_matches(['\r', '\n']);
            if cmd.is_empty() {
                return json!({"ok": false, "error": "command is required for action=run"});
            }
            let wait_ms = args["wait_ms"].as_u64().unwrap_or(2500).clamp(150, 30_000);
            let s = match get_or_spawn(&eff_ctx, DEFAULT_COLS, DEFAULT_ROWS, "agent", true) {
                Ok(s) => s,
                Err(e) => return json!({"ok": false, "error": e}),
            };
            let start_seq = s.state.lock().unwrap_or_else(|e| e.into_inner()).seq;
            record_event(ctx.uid, "agent", "run", cmd, &s.cwd);
            {
                let mut st = s.state.lock().unwrap_or_else(|e| e.into_inner());
                st.command_count += 1;
            }
            let line = format!("{cmd}\r");
            if let Err(e) = s.write_bytes(line.as_bytes(), "agent", false) {
                return json!({"ok": false, "error": e});
            }
            let new_output = s.wait_for_settle(start_seq, wait_ms);
            let (screen, cursor, running) = s.screen_text(None);
            json!({
                "ok": true,
                "result": {
                    "running": running,
                    "cwd": s.cwd.to_string_lossy(),
                    "cursor": {"row": cursor.0, "col": cursor.1},
                    "new_output": new_output,
                    "screen": screen,
                    "history_path": log_path(ctx.uid).to_string_lossy(),
                }
            })
        }
        "send" => {
            let text = args["text"].as_str().unwrap_or("");
            let key = args["key"].as_str().unwrap_or("");
            if text.is_empty() && key.is_empty() {
                return json!({"ok": false, "error": "text or key is required for action=send"});
            }
            let wait_ms = args["wait_ms"].as_u64().unwrap_or(600).clamp(100, 15_000);
            let s = match get_or_spawn(&eff_ctx, DEFAULT_COLS, DEFAULT_ROWS, "agent", true) {
                Ok(s) => s,
                Err(e) => return json!({"ok": false, "error": e}),
            };
            let start_seq = s.state.lock().unwrap_or_else(|e| e.into_inner()).seq;
            let mut payload = Vec::new();
            if !text.is_empty() {
                payload.extend_from_slice(text.as_bytes());
            }
            if !key.is_empty() {
                let Some(kb) = named_key_bytes(key) else {
                    return json!({"ok": false, "error": format!("unknown key '{key}' (try Enter, Tab, Esc, Ctrl+C, Ctrl+D, Ctrl+Z, Up, Down)")});
                };
                payload.extend_from_slice(kb);
            }
            record_event(
                ctx.uid,
                "agent",
                "send",
                &format!(
                    "{}{}",
                    text,
                    if key.is_empty() {
                        String::new()
                    } else {
                        format!("<{key}>")
                    }
                ),
                &s.cwd,
            );
            if let Err(e) = s.write_bytes(&payload, "agent", false) {
                return json!({"ok": false, "error": e});
            }
            let new_output = s.wait_for_settle(start_seq, wait_ms);
            let (screen, cursor, running) = s.screen_text(None);
            json!({
                "ok": true,
                "result": {
                    "running": running,
                    "cwd": s.cwd.to_string_lossy(),
                    "cursor": {"row": cursor.0, "col": cursor.1},
                    "new_output": new_output,
                    "screen": screen,
                    "history_path": log_path(ctx.uid).to_string_lossy(),
                }
            })
        }
        "read" => {
            let lines = args["lines"].as_u64().map(|n| n.clamp(1, 500) as usize);
            let sess = registry()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .sessions
                .get(&ctx.uid)
                .cloned();
            let recent_commands = read_history_entries(ctx.uid, 20, None);
            let recent_log = read_history_log_tail(ctx.uid, 6000, None);
            if let Some(s) = sess {
                let (screen, cursor, running) = s.screen_text(lines);
                json!({
                    "ok": true,
                    "result": {
                        "open": true,
                        "running": running,
                        "cwd": s.cwd.to_string_lossy(),
                        "cursor": {"row": cursor.0, "col": cursor.1},
                        "screen": screen,
                        "recent_commands": recent_commands,
                        "recent_log": recent_log,
                        "history_path": log_path(ctx.uid).to_string_lossy(),
                    }
                })
            } else {
                json!({
                    "ok": true,
                    "result": {
                        "open": false,
                        "running": false,
                        "cwd": eff_ctx.cwd.to_string_lossy(),
                        "screen": "",
                        "recent_commands": recent_commands,
                        "recent_log": recent_log,
                        "history_path": log_path(ctx.uid).to_string_lossy(),
                    }
                })
            }
        }
        "history" => {
            let limit = args["limit"].as_u64().unwrap_or(50).clamp(1, 200) as usize;
            let max_chars = args["max_chars"].as_u64().unwrap_or(16_000).clamp(500, 64_000) as usize;
            let search = args["search"].as_str().filter(|s| !s.trim().is_empty());
            json!({
                "ok": true,
                "result": {
                    "events": read_history_entries(ctx.uid, limit, search),
                    "output_tail": read_history_log_tail(ctx.uid, max_chars, search),
                    "history_path": log_path(ctx.uid).to_string_lossy(),
                    "events_path": jsonl_path(ctx.uid).to_string_lossy(),
                }
            })
        }
        "close" => {
            let old = {
                let mut reg = registry().lock().unwrap_or_else(|e| e.into_inner());
                let old = reg.sessions.remove(&ctx.uid);
                if old.is_some() {
                    reg.changed = true;
                }
                old
            };
            if let Some(s) = old {
                s.kill();
            }
            json!({
                "ok": true,
                "result": {
                    "closed": true,
                    "history_path": log_path(ctx.uid).to_string_lossy(),
                }
            })
        }
        other => json!({"ok": false, "error": format!("unknown tab_terminal action '{other}'")}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_ansi_removes_csi_and_osc() {
        let s = "\x1b[32mhello\x1b[0m \x1b]0;title\x07world\r\n";
        assert_eq!(strip_ansi(s), "hello world\n");
    }

    #[test]
    fn named_keys_map_cleanly() {
        assert_eq!(named_key_bytes("Ctrl+C"), Some(&b"\x03"[..]));
        assert_eq!(named_key_bytes("enter"), Some(&b"\r"[..]));
        assert_eq!(named_key_bytes("Tab"), Some(&b"\t"[..]));
        assert_eq!(named_key_bytes("Up"), Some(&b"\x1b[A"[..]));
        assert_eq!(named_key_bytes("invalid_key"), None);
    }

    #[test]
    fn tab_terminal_run_read_and_history_work_end_to_end() {
        let _guard = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let uid = 9_876_543;
        let tmp = std::env::temp_dir().join(format!("godterm-shell-test-{}", now_ms()));
        let _ = std::fs::create_dir_all(&tmp);
        let ctx = Ctx {
            uid,
            cwd: tmp.clone(),
        };
        let _ = std::fs::remove_file(log_path(uid));
        let _ = std::fs::remove_file(jsonl_path(uid));

        let open_res = run(&ctx, &json!({"action": "open"}));
        assert_eq!(open_res["ok"], true, "open failed: {open_res}");

        let run_res = run(
            &ctx,
            &json!({"action": "run", "command": "echo GODTERM_SHELL_OK_123", "wait_ms": 2500}),
        );
        assert_eq!(run_res["ok"], true, "run failed: {run_res}");
        let combined = format!(
            "{}\n{}",
            run_res["result"]["screen"].as_str().unwrap_or(""),
            run_res["result"]["new_output"].as_str().unwrap_or("")
        );
        assert!(
            combined.contains("GODTERM_SHELL_OK_123"),
            "expected echo output, got: {combined}"
        );

        let read_res = run(&ctx, &json!({"action": "read"}));
        assert_eq!(read_res["ok"], true);
        assert_eq!(read_res["result"]["open"], true);

        let hist_res = run(&ctx, &json!({"action": "history", "search": "GODTERM_SHELL_OK_123"}));
        assert_eq!(hist_res["ok"], true);
        assert!(hist_res["result"]["events"]
            .as_array()
            .is_some_and(|a| !a.is_empty()));
        assert!(hist_res["result"]["output_tail"]
            .as_str()
            .unwrap_or("")
            .contains("GODTERM_SHELL_OK_123"));

        let close_res = run(&ctx, &json!({"action": "close"}));
        assert_eq!(close_res["ok"], true);

        // History remains readable after closing the shell.
        let after_hist = run(&ctx, &json!({"action": "history"}));
        assert_eq!(after_hist["ok"], true);
        assert!(after_hist["result"]["output_tail"]
            .as_str()
            .unwrap_or("")
            .contains("GODTERM_SHELL_OK_123"));

        let _ = std::fs::remove_file(log_path(uid));
        let _ = std::fs::remove_file(jsonl_path(uid));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
