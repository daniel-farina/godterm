use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

pub const SOURCE: &str = "godterm";
pub const MAX_PILLS: usize = 6;
pub const DONE_MS: u64 = 6_000;
pub const FAIL_MS: u64 = 60_000;
pub const MIN_WORK_MS: u64 = 5_000;
const NAME_MAX: usize = 28;
const RETRY: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Working,
    Needs,
    Failed,
    Rest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PillAction {
    pub title: String,
    pub open: Option<String>,
    pub post: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabIn {
    pub uid: u64,
    pub name: String,
    pub phase: Phase,
    pub harness: String,
    pub open: Option<String>,
    pub detail: Option<String>,
    pub actions: Vec<PillAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pill {
    pub id: String,
    pub kind: &'static str,
    pub text: String,
    pub zone: &'static str,
    pub ttl: u64,
    pub label: Option<String>,
    pub icon: Option<String>,
    pub open: Option<String>,
    pub detail: Option<String>,
    pub ephemeral: bool,
    pub actions: Vec<PillAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desired {
    pub strip: &'static str,
    pub pills: Vec<Pill>,
}

impl Default for Desired {
    fn default() -> Self {
        Desired {
            strip: "idle",
            pills: vec![],
        }
    }
}

struct Seen {
    phase: Phase,
    since: u64,
    done_at: Option<u64>,
    failed_at: Option<u64>,
}

#[derive(Default)]
pub struct Tracker {
    seen: HashMap<u64, Seen>,
}

fn clean(name: &str) -> String {
    let flat: String = name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let flat = flat.trim();
    if flat.chars().count() <= NAME_MAX {
        return flat.to_string();
    }
    let head: String = flat.chars().take(NAME_MAX - 3).collect();
    format!("{}...", head.trim_end())
}

fn harness_icon(harness: &str, kind: &str) -> &'static str {
    match kind {
        "needs" => "exclamationmark.bubble.fill",
        "blocked" => "exclamationmark.triangle.fill",
        "done" => "checkmark.circle.fill",
        _ => match harness {
            "claude" => "sparkles",
            "grok" => "bolt.fill",
            "antigravity" => "triangle.fill",
            "codex" => "terminal.fill",
            "cursor" => "cube.fill",
            "opencode" => "curlybraces",
            _ => "terminal.fill",
        },
    }
}

impl Tracker {
    pub fn observe(&mut self, tabs: &[TabIn], now: u64) -> Desired {
        self.seen
            .retain(|uid, _| tabs.iter().any(|t| t.uid == *uid));
        for t in tabs {
            match self.seen.get_mut(&t.uid) {
                None => {
                    self.seen.insert(
                        t.uid,
                        Seen {
                            phase: t.phase,
                            since: now,
                            done_at: None,
                            failed_at: None,
                        },
                    );
                }
                Some(s) if s.phase != t.phase => {
                    let worked = now.saturating_sub(s.since);
                    match t.phase {
                        Phase::Working => {
                            s.done_at = None;
                            s.failed_at = None;
                        }
                        Phase::Failed => {
                            s.done_at = None;
                            s.failed_at = Some(now);
                        }
                        Phase::Rest if s.phase == Phase::Working && worked >= MIN_WORK_MS => {
                            s.done_at = Some(now);
                        }
                        _ => {}
                    }
                    s.phase = t.phase;
                    s.since = now;
                }
                Some(_) => {}
            }
        }

        let mut ranked: Vec<(u8, Pill)> = vec![];
        for t in tabs {
            let Some(s) = self.seen.get(&t.uid) else {
                continue;
            };
            let name = clean(&t.name);
            let id = format!("t{}", t.uid);
            let recent =
                |at: Option<u64>, window: u64| at.is_some_and(|a| now.saturating_sub(a) < window);
            let made = match t.phase {
                Phase::Needs => Some((0, "needs", format!("{name} needs you"), 0)),
                Phase::Failed if recent(s.failed_at, FAIL_MS) => {
                    Some((1, "blocked", format!("{name} failed"), FAIL_MS / 1000))
                }
                Phase::Working => Some((2, "working", name.clone(), 0)),
                Phase::Rest if recent(s.done_at, DONE_MS) => {
                    Some((3, "done", format!("{name} finished"), DONE_MS / 1000))
                }
                _ => None,
            };
            if let Some((rank, kind, text, ttl)) = made {
                let icon = harness_icon(&t.harness, kind);
                ranked.push((
                    rank,
                    Pill {
                        id,
                        kind,
                        text,
                        zone: "center",
                        ttl,
                        label: Some(name),
                        icon: Some(icon.into()),
                        open: t.open.clone(),
                        detail: t.detail.clone(),
                        ephemeral: true,
                        actions: t.actions.clone(),
                    },
                ));
            }
        }
        ranked.sort_by_key(|(r, _)| *r);
        let has = |k: &str| ranked.iter().any(|(_, p)| p.kind == k);
        let strip = if has("blocked") {
            "blocked"
        } else if has("needs") {
            "needs"
        } else if has("working") {
            "working"
        } else if has("done") {
            "done"
        } else {
            "idle"
        };
        let extra = ranked.len().saturating_sub(MAX_PILLS);
        let mut pills: Vec<Pill> = ranked.into_iter().take(MAX_PILLS).map(|(_, p)| p).collect();
        if extra > 0 {
            pills.push(Pill {
                id: "more".into(),
                kind: "info",
                text: format!("+{extra}"),
                zone: "center",
                ttl: 0,
                label: Some("More tabs".into()),
                icon: Some("square.grid.2x2.fill".into()),
                open: None,
                detail: Some(format!("{extra} more active GodTerm tabs")),
                ephemeral: true,
                actions: vec![],
            });
        }
        Desired { strip, pills }
    }
}

fn pill_line(p: &Pill) -> String {
    let mut obj = serde_json::Map::new();
    obj.insert("op".into(), json!("pill"));
    obj.insert("source".into(), json!(SOURCE));
    obj.insert("id".into(), json!(p.id));
    obj.insert("kind".into(), json!(p.kind));
    obj.insert("text".into(), json!(p.text));
    obj.insert("zone".into(), json!(p.zone));
    obj.insert("ttl".into(), json!(p.ttl));
    if let Some(l) = &p.label {
        obj.insert("label".into(), json!(l));
    }
    if let Some(ic) = &p.icon {
        obj.insert("icon".into(), json!(ic));
    }
    if let Some(u) = &p.open {
        obj.insert("open".into(), json!(u));
    }
    if let Some(d) = &p.detail {
        obj.insert("detail".into(), json!(d));
    }
    if p.ephemeral {
        obj.insert("ephemeral".into(), json!(true));
    }
    if !p.actions.is_empty() {
        let acts: Vec<serde_json::Value> = p
            .actions
            .iter()
            .map(|a| {
                let mut m = serde_json::Map::new();
                m.insert("title".into(), json!(a.title));
                if let Some(o) = &a.open {
                    m.insert("open".into(), json!(o));
                }
                if let Some(po) = &a.post {
                    m.insert("post".into(), json!(po));
                }
                serde_json::Value::Object(m)
            })
            .collect();
        obj.insert("actions".into(), serde_json::Value::Array(acts));
    }
    serde_json::Value::Object(obj).to_string()
}

pub fn clear_line() -> String {
    json!({"op": "clear", "source": SOURCE}).to_string()
}

pub fn diff(old: &Desired, new: &Desired) -> Vec<String> {
    let mut out = vec![];
    for p in &old.pills {
        if !new.pills.iter().any(|n| n.id == p.id) {
            out.push(json!({"op": "pill_rm", "source": SOURCE, "id": p.id}).to_string());
        }
    }
    for p in &new.pills {
        if !old.pills.contains(p) {
            out.push(pill_line(p));
        }
    }
    if old.strip != new.strip {
        out.push(json!({"op": "strip", "source": SOURCE, "effect": new.strip}).to_string());
    }
    out
}

pub fn full(new: &Desired) -> Vec<String> {
    let mut out = vec![clear_line()];
    out.extend(diff(&Desired::default(), new));
    out
}

pub fn socket_path(env: Option<std::ffi::OsString>, home: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(e) = env.filter(|e| !e.is_empty()) {
        return Some(PathBuf::from(e));
    }
    home.map(|h| h.join("Library/Application Support/Glowline/glowline.sock"))
}

pub fn default_socket() -> Option<PathBuf> {
    let env = std::env::var_os("GLOWLINE_SOCK");
    let home = if cfg!(test) || !cfg!(target_os = "macos") {
        None
    } else {
        std::env::var_os("HOME").map(PathBuf::from)
    };
    socket_path(env, home)
}

type Stamp = (u64, u64, i64, i64);

#[cfg(unix)]
fn stamp_of(path: &Path) -> Option<Stamp> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let m = std::fs::metadata(path).ok()?;
    m.file_type()
        .is_socket()
        .then(|| (m.dev(), m.ino(), m.ctime(), m.ctime_nsec()))
}

#[cfg(unix)]
fn deliver(path: &Path, lines: &[String]) -> bool {
    use std::io::Write;
    let Ok(mut s) = std::os::unix::net::UnixStream::connect(path) else {
        return false;
    };
    let _ = s.set_write_timeout(Some(Duration::from_millis(300)));
    let mut body = lines.join("\n");
    body.push('\n');
    s.write_all(body.as_bytes()).is_ok() && s.flush().is_ok()
}

#[cfg(not(unix))]
fn stamp_of(_path: &Path) -> Option<Stamp> {
    None
}

#[cfg(not(unix))]
fn deliver(_path: &Path, _lines: &[String]) -> bool {
    false
}

enum Msg {
    State(Desired),
    Clear,
}

pub struct Client {
    tx: Sender<Msg>,
    done: Receiver<()>,
}

impl Client {
    pub fn start(path: PathBuf) -> Client {
        let (tx, rx) = channel();
        let (done_tx, done) = channel();
        let spawned = std::thread::Builder::new()
            .name("glowline".into())
            .spawn(move || {
                worker(&path, rx);
                let _ = done_tx.send(());
            });
        if let Err(e) = spawned {
            crate::log::info(&format!("glowline: no sender thread: {e}"));
        }
        Client { tx, done }
    }

    pub fn send(&self, d: Desired) {
        let _ = self.tx.send(Msg::State(d));
    }

    pub fn shutdown(self) {
        let _ = self.tx.send(Msg::Clear);
        drop(self.tx);
        let _ = self.done.recv_timeout(Duration::from_millis(600));
    }
}

fn worker(path: &Path, rx: Receiver<Msg>) {
    let mut sent: Option<Desired> = None;
    let mut stamp: Option<Stamp> = None;
    let mut want: Option<Desired> = None;
    loop {
        match rx.recv_timeout(RETRY) {
            Ok(Msg::State(d)) => want = Some(d),
            Ok(Msg::Clear) => {
                want = None;
                if sent.is_some() && stamp_of(path) == stamp {
                    deliver(path, &[clear_line()]);
                }
                sent = None;
                stamp = None;
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        let Some(w) = &want else {
            continue;
        };
        let live = stamp_of(path);
        if live.is_none() {
            sent = None;
            stamp = None;
            continue;
        }
        let lines = match &sent {
            Some(s) if stamp == live => diff(s, w),
            _ => full(w),
        };
        if lines.is_empty() {
            continue;
        }
        if deliver(path, &lines) {
            sent = Some(w.clone());
            stamp = live;
        } else {
            sent = None;
            stamp = None;
        }
    }
}
