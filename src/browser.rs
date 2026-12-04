use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

pub const EXTENSION_ID: &str = "hhcmgoofomhgciiibhipgmgkgnoenaoi";

#[derive(Debug, Clone)]
pub struct Env {
    pub bin_dirs: Vec<PathBuf>,

    pub chrome_root: PathBuf,

    pub timeout: Duration,

    pub skill_sources: Vec<PathBuf>,
}

impl Env {
    pub fn real() -> Env {
        let home = crate::config::home_dir();
        let mut bin_dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        bin_dirs.push(home.join(".local").join("bin"));
        if let Some(d) = std::env::var_os("BSK_INSTALL_DIR").filter(|d| !d.is_empty()) {
            bin_dirs.push(PathBuf::from(d));
        }
        Env {
            bin_dirs,
            chrome_root: chrome_root(),
            timeout: Duration::from_secs(8),
            skill_sources: vec![
                home.join(".claude/skills/browser-skill"),
                home.join(".agents/skills/browser-skill"),
            ],
        }
    }
}

pub fn chrome_root() -> PathBuf {
    let home = crate::config::home_dir();
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Google/Chrome")
    } else if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData/Local"))
            .join("Google/Chrome/User Data")
    } else {
        home.join(".config/google-chrome")
    }
}

pub fn find_bsk(dirs: &[PathBuf]) -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) {
        &["bsk.exe", "bsk.cmd", "bsk"]
    } else {
        &["bsk"]
    };
    for d in dirs {
        for n in names {
            let p = d.join(n);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

#[derive(Debug, PartialEq)]
pub enum RunErr {
    Spawn(String),

    Timeout,
}

pub fn run_bsk(bin: &Path, args: &[&str], timeout: Duration) -> Result<(i32, String), RunErr> {
    let mut child = Command::new(bin)
        .args(args)
        .env("BSK_AUTO_START", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| RunErr::Spawn(e.to_string()))?;
    let mut out = child.stdout.take();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(o) = out.as_mut() {
            let mut buf = Vec::new();
            let _ = o.take(1 << 20).read_to_end(&mut buf);
            s = String::from_utf8_lossy(&buf).into_owned();
        }
        let _ = tx.send(s);
    });
    let t0 = Instant::now();
    let code = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.code().unwrap_or(-1),
            Ok(None) if t0.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunErr::Timeout);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(e) => return Err(RunErr::Spawn(e.to_string())),
        }
    };
    let text = rx.recv_timeout(Duration::from_secs(2)).unwrap_or_default();
    Ok((code, text))
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Browser {
    pub instance_id: String,

    pub label: String,
    pub browser_name: String,
    pub browser_version: String,
    pub extension_version: String,
    pub session_count: u64,
    pub connected_at_ms: u64,
    pub version_skew: bool,
    pub unresponsive: bool,
}

impl Browser {
    pub fn to_json(&self) -> Value {
        json!({
            "instance_id": self.instance_id,
            "label": self.label,
            "browser": self.browser_name,
            "browser_version": self.browser_version,
            "extension_version": self.extension_version,
            "sessions": self.session_count,
            "connected_at_ms": self.connected_at_ms,
            "version_skew": self.version_skew,
            "unresponsive": self.unresponsive,
        })
    }
}

fn browsers_of(v: &Value) -> Vec<Browser> {
    let Some(a) = v.as_array() else {
        return vec![];
    };
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    a.iter()
        .filter(|x| x.is_object())
        .map(|x| Browser {
            instance_id: s(x, "instance_id"),
            label: s(x, "label"),
            browser_name: s(x, "browser_name"),
            browser_version: s(x, "browser_version"),
            extension_version: s(x, "extension_version"),
            session_count: x.get("session_count").and_then(Value::as_u64).unwrap_or(0),
            connected_at_ms: x
                .get("connected_at_ms")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            version_skew: x
                .get("version_skew")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            unresponsive: x
                .get("unresponsive")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        })
        .filter(|b| !b.instance_id.is_empty())
        .collect()
}

pub fn parse_browsers(text: &str) -> Vec<Browser> {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return vec![];
    };
    match v.get("browsers") {
        Some(b) => browsers_of(b),
        None => browsers_of(&v),
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DaemonInfo {
    pub version: String,
    pub pid: u64,
    pub uptime_secs: u64,
    pub ws_port: u64,
    pub sessions: usize,
    pub browsers: Vec<Browser>,
}

pub fn parse_status(text: &str) -> Option<DaemonInfo> {
    let v: Value = serde_json::from_str(text).ok()?;
    let o = v.as_object()?;

    if !["daemon_version", "pid", "ws_port", "browsers", "sessions"]
        .iter()
        .any(|k| o.contains_key(*k))
    {
        return None;
    }
    let u = |k: &str| o.get(k).and_then(Value::as_u64).unwrap_or(0);
    Some(DaemonInfo {
        version: o
            .get("daemon_version")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        pid: u("pid"),
        uptime_secs: u("uptime_secs"),
        ws_port: u("ws_port"),
        sessions: o
            .get("sessions")
            .and_then(Value::as_array)
            .map_or(0, Vec::len),
        browsers: o.get("browsers").map(browsers_of).unwrap_or_default(),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct DoctorLine {
    pub status: String,
    pub name: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Doctor {
    pub lines: Vec<DoctorLine>,
}

impl Doctor {
    fn count(&self, pred: impl Fn(&str) -> bool) -> usize {
        self.lines.iter().filter(|l| pred(&l.status)).count()
    }
    pub fn ok(&self) -> usize {
        self.count(|s| s == "ok")
    }
    pub fn warn(&self) -> usize {
        self.count(|s| s.starts_with("warn"))
    }
    pub fn fail(&self) -> usize {
        self.count(|s| s.starts_with("fail") || s == "error")
    }

    pub fn summary(&self) -> String {
        if self.lines.is_empty() {
            return "no result".into();
        }
        let mut s = format!("{} ok", self.ok());
        if self.warn() > 0 {
            s += &format!(
                ", {} warning{}",
                self.warn(),
                if self.warn() == 1 { "" } else { "s" }
            );
        }
        if self.fail() > 0 {
            s += &format!(", {} failed", self.fail());
        }
        s
    }
    pub fn problems(&self) -> Vec<&DoctorLine> {
        self.lines
            .iter()
            .filter(|l| l.status != "ok" && l.status != "info")
            .collect()
    }
}

pub fn parse_doctor(text: &str) -> Doctor {
    const WORDS: &[&str] = &[
        "ok", "warn", "warning", "fail", "failed", "error", "info", "skip",
    ];
    let mut lines = vec![];
    for l in text.lines() {
        let l = l.trim();
        let Some(first) = l.split_whitespace().next() else {
            continue;
        };
        let status = first.to_lowercase();
        if !WORDS.contains(&status.as_str()) {
            continue;
        }
        let rest = l[first.len()..].trim_start();
        let (name, detail) = match rest.find("  ") {
            Some(i) => (rest[..i].trim(), rest[i..].trim()),
            None => (rest.trim(), ""),
        };
        lines.push(DoctorLine {
            status,
            name: name.to_string(),
            detail: detail.to_string(),
        });
    }
    Doctor { lines }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HarnessSkill {
    pub id: String,
    pub skills_dir: String,
    pub detected: bool,
    pub installed: bool,
}

pub fn parse_harnesses(text: &str) -> Vec<HarnessSkill> {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return vec![];
    };
    let arr = v.get("harnesses").unwrap_or(&v);
    let Some(a) = arr.as_array() else {
        return vec![];
    };
    a.iter()
        .filter_map(|h| {
            let id = h.get("id")?.as_str()?.to_string();
            Some(HarnessSkill {
                id,
                skills_dir: h
                    .get("skills_dir")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                detected: h.get("detected").and_then(Value::as_bool).unwrap_or(false),
                installed: h.get("installed").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChromeProfile {
    pub dir: String,
    pub name: String,
    pub user_name: String,
    pub gaia_name: String,
}

impl ChromeProfile {
    pub fn display(&self) -> String {
        let mut s = if self.name.is_empty() {
            self.dir.clone()
        } else {
            self.name.clone()
        };
        if !self.user_name.is_empty() {
            s += &format!(" ({})", self.user_name);
        }
        s
    }
}

pub fn parse_local_state(text: &str) -> Vec<ChromeProfile> {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return vec![];
    };
    let Some(m) = v
        .get("profile")
        .and_then(|p| p.get("info_cache"))
        .and_then(Value::as_object)
    else {
        return vec![];
    };
    let mut out: Vec<ChromeProfile> = m
        .iter()
        .filter(|(_, p)| p.is_object())
        .map(|(dir, p)| {
            let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            ChromeProfile {
                dir: dir.clone(),
                name: s("name"),
                user_name: s("user_name"),
                gaia_name: s("gaia_name"),
            }
        })
        .collect();

    out.sort_by_key(|p| {
        let n = p
            .dir
            .strip_prefix("Profile ")
            .and_then(|n| n.parse::<u32>().ok());
        (p.dir != "Default", n.unwrap_or(u32::MAX), p.dir.clone())
    });
    out
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExtPref {
    Missing,
    Enabled,
    Disabled,
}

pub fn parse_ext_pref(text: &str, id: &str) -> ExtPref {
    let Ok(v) = serde_json::from_str::<Value>(text) else {
        return ExtPref::Missing;
    };
    let Some(e) = v
        .get("extensions")
        .and_then(|e| e.get("settings"))
        .and_then(|s| s.get(id))
    else {
        return ExtPref::Missing;
    };
    let reasons = match e.get("disable_reasons") {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) != 0,
        Some(Value::Array(a)) => !a.is_empty(),
        _ => false,
    };
    let state_off = e.get("state").and_then(Value::as_u64) == Some(0);
    if reasons || state_off {
        ExtPref::Disabled
    } else {
        ExtPref::Enabled
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileExt {
    pub profile: ChromeProfile,

    pub installed: bool,

    pub enabled: Option<bool>,
}

impl ProfileExt {
    pub fn word(&self) -> &'static str {
        match (self.installed, self.enabled) {
            (false, None) => "not installed",
            (_, Some(false)) => "installed, disabled",
            (true, Some(true)) => "installed, enabled",
            (true, None) => "installed",
            (false, Some(true)) => "enabled (files not found)",
        }
    }
    pub fn present(&self) -> bool {
        self.installed || self.enabled.is_some()
    }
    pub fn to_json(&self) -> Value {
        json!({
            "profile_dir": self.profile.dir,
            "name": self.profile.name,
            "email": self.profile.user_name,
            "extension": self.word(),
            "installed": self.installed,
            "enabled": self.enabled,
        })
    }
}

pub fn chrome_extensions(root: &Path) -> Vec<ProfileExt> {
    chrome_extensions_checked(root).0
}

fn profiles_cache_path() -> PathBuf {
    crate::config::app_home()
        .join("cache")
        .join("chrome-profiles.json")
}

pub fn chrome_extensions_checked(root: &Path) -> (Vec<ProfileExt>, Option<String>) {
    let ls = root.join("Local State");
    let use_cache = !cfg!(test) && !crate::demo::active() && root == chrome_root();
    match std::fs::read_to_string(&ls) {
        Ok(text) => {
            let list: Vec<ProfileExt> = parse_local_state(&text)
                .into_iter()
                .map(|p| {
                    let d = root.join(&p.dir);
                    let installed = d.join("Extensions").join(EXTENSION_ID).is_dir();
                    let enabled = match std::fs::read_to_string(d.join("Secure Preferences")) {
                        Ok(t) => match parse_ext_pref(&t, EXTENSION_ID) {
                            ExtPref::Missing => None,
                            ExtPref::Enabled => Some(true),
                            ExtPref::Disabled => Some(false),
                        },
                        Err(_) => None,
                    };
                    ProfileExt {
                        profile: p,
                        installed,
                        enabled,
                    }
                })
                .collect();
            if use_cache && !list.is_empty() {
                let cp = profiles_cache_path();
                if let Some(parent) = cp.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let raw: Vec<Value> = list.iter().map(ProfileExt::to_json).collect();
                let _ = std::fs::write(&cp, serde_json::to_string(&raw).unwrap_or_default());
            }
            (list, None)
        }
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            let cached: Vec<ProfileExt> = if use_cache {
                std::fs::read_to_string(profiles_cache_path())
                    .ok()
                    .and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok())
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|v| {
                        Some(ProfileExt {
                            profile: ChromeProfile {
                                dir: v.get("profile_dir")?.as_str()?.to_string(),
                                name: v.get("name").and_then(Value::as_str).unwrap_or("").into(),
                                user_name: v
                                    .get("email")
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                                    .into(),
                                gaia_name: String::new(),
                            },
                            installed: v.get("installed").and_then(Value::as_bool).unwrap_or(false),
                            enabled: v.get("enabled").and_then(Value::as_bool),
                        })
                    })
                    .collect()
            } else {
                vec![]
            };
            let msg = "macOS blocked access to Chrome's profile list (~/Library/Application Support/Google/Chrome). Launch GodTerm via GodTerm.app or iTerm/Terminal, or allow GodTerm under System Settings → Privacy & Security → App Management / Full Disk Access.".to_string();
            (cached, Some(msg))
        }
        Err(_) => (vec![], None),
    }
}

pub fn skill_dir(home: &Path) -> PathBuf {
    home.join("skills").join("browser-skill")
}

pub fn skill_present(home: &Path) -> bool {
    skill_dir(home).join("SKILL.md").is_file()
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccountRef {
    pub number: usize,
    pub label: String,
    pub harness: String,
    pub dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccountSkill {
    pub account: AccountRef,
    pub installed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Daemon {
    NotInstalled,

    Stopped,
    Running(DaemonInfo),

    Unresponsive,
    Unknown(String),
}

impl Daemon {
    pub fn word(&self) -> &'static str {
        match self {
            Daemon::NotInstalled => "bsk not installed",
            Daemon::Stopped => "not running",
            Daemon::Running(_) => "running",
            Daemon::Unresponsive => "not answering",
            Daemon::Unknown(_) => "unknown",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub at: std::time::SystemTime,
    pub bsk_path: Option<PathBuf>,
    pub version: Option<String>,
    pub daemon: Daemon,
    pub browsers: Vec<Browser>,
    pub doctor: Option<Doctor>,
    pub harnesses: Vec<HarnessSkill>,
    pub profiles: Vec<ProfileExt>,
    pub profiles_error: Option<String>,
    pub accounts: Vec<AccountSkill>,
}

impl Snapshot {
    pub fn age_secs(&self) -> u64 {
        self.at.elapsed().map(|d| d.as_secs()).unwrap_or(0)
    }

    pub fn browsers_json(&self) -> Value {
        json!({
            "daemon": self.daemon.word(),
            "browsers": self.browsers.iter().map(Browser::to_json).collect::<Vec<_>>(),
            "count": self.browsers.len(),
            "note": "label is free text the user typed in the extension popup; it is not the Chrome profile name and the mapping cannot be detected: ask the user which browser when unclear. Use the instance_id with `bsk session start --browser <id>`.",
            "checked_secs_ago": self.age_secs(),
        })
    }

    pub fn to_json(&self) -> Value {
        let daemon = match &self.daemon {
            Daemon::Running(i) => json!({
                "state": "running", "version": i.version, "pid": i.pid,
                "uptime_secs": i.uptime_secs, "ws_port": i.ws_port, "sessions": i.sessions,
            }),
            Daemon::Unknown(why) => json!({"state": "unknown", "why": why}),
            d => json!({"state": d.word()}),
        };
        json!({
            "bsk": {
                "installed": self.bsk_path.is_some(),
                "path": self.bsk_path.as_ref().map(|p| crate::config::tilde(p)),
                "version": self.version,
            },
            "daemon": daemon,
            "browsers": self.browsers.iter().map(Browser::to_json).collect::<Vec<_>>(),
            "doctor": self.doctor.as_ref().map(|d| json!({
                "summary": d.summary(),
                "problems": d.problems().iter().map(|l| json!({"status": l.status, "check": l.name, "detail": l.detail})).collect::<Vec<_>>(),
            })),
            "skill_harnesses": self.harnesses.iter().map(|h| json!({
                "id": h.id, "skills_dir": h.skills_dir, "detected": h.detected, "installed": h.installed,
            })).collect::<Vec<_>>(),
            "godterm_accounts": self.accounts.iter().map(|a| json!({
                "account": a.account.number, "label": a.account.label,
                "harness": a.account.harness, "skill_installed": a.installed,
            })).collect::<Vec<_>>(),
            "chrome_profiles": self.profiles.iter().map(ProfileExt::to_json).collect::<Vec<_>>(),
            "chrome_profiles_error": self.profiles_error,
            "extension_id": EXTENSION_ID,
            "checked_secs_ago": self.age_secs(),
        })
    }
}

pub fn collect(env: &Env, accounts: &[AccountRef]) -> Snapshot {
    let bsk_path = find_bsk(&env.bin_dirs);
    let (profiles, profiles_error) = chrome_extensions_checked(&env.chrome_root);
    let mut snap = Snapshot {
        at: std::time::SystemTime::now(),
        bsk_path: bsk_path.clone(),
        version: None,
        daemon: Daemon::NotInstalled,
        browsers: vec![],
        doctor: None,
        harnesses: vec![],
        profiles,
        profiles_error,
        accounts: accounts
            .iter()
            .map(|a| AccountSkill {
                installed: skill_present(&a.dir),
                account: a.clone(),
            })
            .collect(),
    };
    let Some(bin) = bsk_path else {
        return snap;
    };
    let t = env.timeout;
    if let Ok((0, out)) = run_bsk(&bin, &["--version"], t) {
        snap.version = out
            .split_whitespace()
            .find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit()))
            .map(str::to_string);
    }
    snap.daemon = match run_bsk(&bin, &["status", "--json"], t) {
        Ok((0, out)) => match parse_status(&out) {
            Some(i) => Daemon::Running(i),
            None => Daemon::Unknown("status was not readable".into()),
        },
        Ok(_) => Daemon::Stopped,
        Err(RunErr::Timeout) => Daemon::Unresponsive,
        Err(RunErr::Spawn(e)) => Daemon::Unknown(e),
    };
    if let Daemon::Running(info) = &snap.daemon {
        snap.browsers = match run_bsk(&bin, &["browsers", "--json"], t) {
            Ok((0, out)) => parse_browsers(&out),
            _ => info.browsers.clone(),
        };
    }
    if let Ok((_, out)) = run_bsk(&bin, &["doctor"], t * 2) {
        let d = parse_doctor(&out);
        if !d.lines.is_empty() {
            snap.doctor = Some(d);
        }
    }
    if let Ok((0, out)) = run_bsk(&bin, &["install-skill", "--list", "--json"], t) {
        snap.harnesses = parse_harnesses(&out);
    }
    snap
}

fn read_varint(buf: &[u8], pos: &mut usize) -> Option<u64> {
    let mut val = 0u64;
    let mut shift = 0u32;
    while *pos < buf.len() && shift < 64 {
        let b = buf[*pos];
        *pos += 1;
        val |= ((b & 0x7f) as u64) << shift;
        if b & 0x80 == 0 {
            return Some(val);
        }
        shift += 7;
    }
    None
}

pub(crate) fn snappy_decompress(input: &[u8]) -> Option<Vec<u8>> {
    const MAX_OUT: usize = 4 * 1024 * 1024;
    let mut pos = 0usize;
    let expected = usize::try_from(read_varint(input, &mut pos)?).ok()?;
    if expected > MAX_OUT {
        return None;
    }
    let mut out = Vec::with_capacity(expected);
    while pos < input.len() {
        let tag = input[pos];
        pos += 1;
        match tag & 0x03 {
            0 => {
                let code = (tag >> 2) as usize;
                let len = if code < 60 {
                    code + 1
                } else {
                    let n = code - 59;
                    if pos + n > input.len() {
                        return None;
                    }
                    let mut v = 0usize;
                    for i in 0..n {
                        v |= (input[pos + i] as usize) << (8 * i);
                    }
                    pos += n;
                    v + 1
                };
                if pos + len > input.len() || out.len() + len > expected {
                    return None;
                }
                out.extend_from_slice(&input[pos..pos + len]);
                pos += len;
            }
            1 => {
                if pos >= input.len() {
                    return None;
                }
                let len = (((tag >> 2) & 0x07) as usize) + 4;
                let offset = (((tag >> 5) as usize) << 8) | (input[pos] as usize);
                pos += 1;
                if offset == 0 || offset > out.len() || out.len() + len > expected {
                    return None;
                }
                for _ in 0..len {
                    let b = out[out.len() - offset];
                    out.push(b);
                }
            }
            2 => {
                if pos + 2 > input.len() {
                    return None;
                }
                let len = ((tag >> 2) as usize) + 1;
                let offset = u16::from_le_bytes([input[pos], input[pos + 1]]) as usize;
                pos += 2;
                if offset == 0 || offset > out.len() || out.len() + len > expected {
                    return None;
                }
                for _ in 0..len {
                    let b = out[out.len() - offset];
                    out.push(b);
                }
            }
            _ => {
                if pos + 4 > input.len() {
                    return None;
                }
                let len = ((tag >> 2) as usize) + 1;
                let offset = u32::from_le_bytes([
                    input[pos],
                    input[pos + 1],
                    input[pos + 2],
                    input[pos + 3],
                ]) as usize;
                pos += 4;
                if offset == 0 || offset > out.len() || out.len() + len > expected {
                    return None;
                }
                for _ in 0..len {
                    let b = out[out.len() - offset];
                    out.push(b);
                }
            }
        }
    }
    (out.len() == expected).then_some(out)
}

fn read_ldb_block(file: &[u8], offset: u64, size: u64) -> Option<Vec<u8>> {
    let start = usize::try_from(offset).ok()?;
    let len = usize::try_from(size).ok()?;
    let end = start.checked_add(len)?;
    if end + 5 > file.len() {
        return None;
    }
    let raw = &file[start..end];
    match file[end] {
        0 => Some(raw.to_vec()),
        1 => snappy_decompress(raw),
        _ => None,
    }
}

fn extract_ldb_bytes(file: &[u8], out: &mut Vec<u8>) {
    const MAGIC: [u8; 8] = [0x57, 0xfb, 0x80, 0x8b, 0x24, 0x75, 0x47, 0xdb];
    if file.len() < 48 || file[file.len() - 8..] != MAGIC {
        out.extend_from_slice(file);
        return;
    }
    let footer = &file[file.len() - 48..file.len() - 8];
    let mut fp = 0usize;
    let Some(_meta_off) = read_varint(footer, &mut fp) else {
        out.extend_from_slice(file);
        return;
    };
    let Some(_meta_sz) = read_varint(footer, &mut fp) else {
        out.extend_from_slice(file);
        return;
    };
    let Some(idx_off) = read_varint(footer, &mut fp) else {
        out.extend_from_slice(file);
        return;
    };
    let Some(idx_sz) = read_varint(footer, &mut fp) else {
        out.extend_from_slice(file);
        return;
    };
    let Some(index) = read_ldb_block(file, idx_off, idx_sz) else {
        out.extend_from_slice(file);
        return;
    };
    if index.len() < 4 {
        return;
    }
    let n_restarts =
        u32::from_le_bytes(index[index.len() - 4..].try_into().unwrap_or([0; 4])) as usize;
    let entries_end = index.len().saturating_sub(4 + n_restarts.saturating_mul(4));
    let mut p = 0usize;
    while p < entries_end {
        let Some(_shared) = read_varint(&index, &mut p) else {
            break;
        };
        let Some(non_shared) = read_varint(&index, &mut p).and_then(|v| usize::try_from(v).ok())
        else {
            break;
        };
        let Some(val_len) = read_varint(&index, &mut p).and_then(|v| usize::try_from(v).ok())
        else {
            break;
        };
        if p + non_shared + val_len > entries_end {
            break;
        }
        p += non_shared;
        let val = &index[p..p + val_len];
        p += val_len;
        let mut vp = 0usize;
        if let (Some(boff), Some(bsz)) = (read_varint(val, &mut vp), read_varint(val, &mut vp)) {
            if let Some(block) = read_ldb_block(file, boff, bsz) {
                out.extend_from_slice(&block);
                out.push(b'\n');
            }
        }
    }
}

fn read_extension_storage(profile_dir: &Path) -> Vec<u8> {
    const MAX_FILE: u64 = 2 * 1024 * 1024;
    let dirs = [
        profile_dir
            .join("Local Extension Settings")
            .join(EXTENSION_ID),
        profile_dir
            .join("Sync Extension Settings")
            .join(EXTENSION_ID),
        profile_dir.join("IndexedDB").join(format!(
            "chrome-extension_{EXTENSION_ID}_0.indexeddb.leveldb"
        )),
    ];
    let mut blob = Vec::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
            if !matches!(ext, "log" | "ldb") {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.len() == 0 || meta.len() > MAX_FILE {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if ext == "ldb" {
                extract_ldb_bytes(&bytes, &mut blob);
            } else {
                blob.extend_from_slice(&bytes);
                blob.push(b'\n');
            }
        }
    }
    blob
}

fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Automatically maps connected BrowserSkill browsers (`instance_id` -> `profile_dir`)
/// by inspecting Chrome's per-profile extension storage for `EXTENSION_ID`.
/// Matches only when an `instance_id` or non-empty `label` appears in exactly one profile.
pub fn detect_profile_links(
    root: &Path,
    profiles: &[ProfileExt],
    browsers: &[Browser],
) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    if browsers.is_empty() || profiles.is_empty() {
        return out;
    }
    let blobs: Vec<(&str, Vec<u8>)> = profiles
        .iter()
        .filter(|p| p.installed && p.enabled != Some(false))
        .map(|p| {
            let dir = root.join(&p.profile.dir);
            (p.profile.dir.as_str(), read_extension_storage(&dir))
        })
        .filter(|(_, b)| !b.is_empty())
        .collect();
    if blobs.is_empty() {
        return out;
    }
    for b in browsers {
        let id = b.instance_id.trim();
        if id.len() >= 6 {
            let hits: Vec<&str> = blobs
                .iter()
                .filter(|(_, blob)| contains_ascii_ci(blob, id.as_bytes()))
                .map(|(dir, _)| *dir)
                .collect();
            if hits.len() == 1 {
                out.insert(id.to_string(), hits[0].to_string());
                continue;
            }
        }
        let label = b.label.trim();
        if !label.is_empty() {
            let hits: Vec<&str> = blobs
                .iter()
                .filter(|(_, blob)| contains_bytes(blob, label.as_bytes()))
                .map(|(dir, _)| *dir)
                .collect();
            if hits.len() == 1 {
                out.insert(id.to_string(), hits[0].to_string());
            }
        }
    }
    out
}
