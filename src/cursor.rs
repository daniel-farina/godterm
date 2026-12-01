use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CRED_STORE_ENV: &str = "AGENT_CLI_CREDENTIAL_STORE";
pub const CONFIG_DIR_ENV: &str = "CURSOR_CONFIG_DIR";

fn same(a: &Path, b: &Path) -> bool {
    a == b
        || match (a.canonicalize(), b.canonicalize()) {
            (Ok(x), Ok(y)) => x == y,
            _ => false,
        }
}

pub fn isolated(home: &Path) -> bool {
    cfg!(unix) && !crate::demo::active() && !same(home, &crate::config::home_dir())
}

pub fn cursor_dir(home: &Path) -> PathBuf {
    if home.file_name().is_some_and(|n| n == ".cursor") {
        home.to_path_buf()
    } else if home.join("chats").is_dir() || home.join("projects").is_dir() {
        home.to_path_buf()
    } else {
        home.join(".cursor")
    }
}

pub fn auth_path(home: &Path) -> PathBuf {
    home.join(".cursor").join("auth.json")
}

fn whoami_cache_path(home: &Path) -> PathBuf {
    cursor_dir(home).join("godterm-whoami.json")
}

pub fn prepare_home(home: &Path) {
    if !isolated(home) {
        return;
    }
    let _ = std::fs::create_dir_all(home.join(".cursor"));
    #[cfg(unix)]
    if !cfg!(test) {
        link_home(&crate::config::home_dir(), home);
    }
}

#[cfg(unix)]
pub fn link_home(real: &Path, home: &Path) -> usize {
    let app = crate::config::app_home();
    let app_name = (app.parent() == Some(real))
        .then(|| app.file_name().map(|n| n.to_os_string()))
        .flatten();
    let mut made = 0;
    if let Ok(rd) = std::fs::read_dir(home) {
        for e in rd.flatten() {
            let p = e.path();
            let Ok(target) = std::fs::read_link(&p) else {
                continue;
            };
            if target.parent() == Some(real) && !target.exists() {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
    let Ok(rd) = std::fs::read_dir(real) else {
        return 0;
    };
    for e in rd.flatten() {
        let name = e.file_name();
        if name == ".cursor"
            || name == ".Trash"
            || app_name.as_ref().is_some_and(|a| *a == name)
        {
            continue;
        }
        let to = home.join(&name);
        if to.symlink_metadata().is_ok() {
            continue;
        }
        if std::os::unix::fs::symlink(e.path(), &to).is_ok() {
            made += 1;
        }
    }
    made
}

pub fn launch(home: &Path, login_only: bool) -> Vec<(String, String)> {
    if crate::demo::active() {
        return vec![];
    }
    prepare_home(home);
    let mut env = vec![];
    if isolated(home) {
        env.push((CRED_STORE_ENV.to_string(), "file".to_string()));
        env.push((
            CONFIG_DIR_ENV.to_string(),
            home.join(".cursor").to_string_lossy().into_owned(),
        ));
    }
    if login_only {
        // Print the loginDeepControl URL so GodTerm's Accounts flow surfaces
        // "Open sign-in page" cleanly on both desktop and remote mobile browsers.
        env.push(("NO_OPEN_BROWSER".to_string(), "1".to_string()));
    }
    env
}

fn read_auth(home: &Path) -> Option<Value> {
    let p = if home.file_name().is_some_and(|n| n == ".cursor") {
        home.join("auth.json")
    } else {
        auth_path(home)
    };
    let bytes = std::fs::read(p).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn logged_in(home: &Path) -> bool {
    read_auth(home).is_some_and(|v| {
        v["accessToken"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
            || v["apiKey"].as_str().is_some_and(|s| !s.trim().is_empty())
    })
}

pub fn email(home: &Path) -> Option<String> {
    let v = read_auth(home)?;
    if let Some(e) = v["email"].as_str().filter(|s| s.contains('@')) {
        return Some(e.to_string());
    }
    if let Some(tok) = v["accessToken"].as_str() {
        if let Some(e) = jwt_email(tok) {
            return Some(e);
        }
    }
    cached_whoami(home).0
}

pub fn plan_label(home: &Path) -> Option<String> {
    if !logged_in(home) {
        return None;
    }
    Some(
        cached_whoami(home)
            .1
            .map(|team| format!("Cursor ({team})"))
            .unwrap_or_else(|| "cursor".to_string()),
    )
}

fn cached_whoami(home: &Path) -> (Option<String>, Option<String>) {
    let ap = if home.file_name().is_some_and(|n| n == ".cursor") {
        home.join("auth.json")
    } else {
        auth_path(home)
    };
    let Ok(auth_meta) = std::fs::metadata(&ap) else {
        return (None, None);
    };
    let auth_sec = auth_meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cp = whoami_cache_path(home);
    if let Ok(bytes) = std::fs::read(&cp) {
        if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
            if v["auth_mtime"].as_u64() == Some(auth_sec) {
                let em = v["email"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let tm = v["team"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                return (em, tm);
            }
        }
    }
    if cfg!(test) || crate::demo::active() {
        return (None, None);
    }
    static INFLIGHT: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    let set = INFLIGHT.get_or_init(|| Mutex::new(HashSet::new()));
    let key = home.to_path_buf();
    {
        let mut g = set.lock().unwrap_or_else(|e| e.into_inner());
        if !g.insert(key.clone()) {
            return (None, None);
        }
    }
    let cp_clone = cp.clone();
    std::thread::spawn(move || {
        let bin = crate::harness::Harness::Cursor.bin(None);
        let mut cmd = std::process::Command::new(bin);
        cmd.arg("status");
        if isolated(&key) {
            cmd.env("HOME", &key)
                .env(CRED_STORE_ENV, "file")
                .env(CONFIG_DIR_ENV, key.join(".cursor"));
        }
        if let Ok(out) = cmd.output() {
            let txt = String::from_utf8_lossy(&out.stdout);
            let mut em = None;
            let mut tm = None;
            for line in txt.lines() {
                let l = line.trim();
                if let Some(rest) = l.split("Logged in as ").nth(1) {
                    let addr = rest.trim();
                    if addr.contains('@') {
                        em = Some(addr.to_string());
                    }
                } else if let Some(rest) = l.strip_prefix("Team:") {
                    let name = rest.split('(').next().unwrap_or(rest).trim();
                    if !name.is_empty() {
                        tm = Some(name.to_string());
                    }
                }
            }
            let _ = std::fs::write(
                &cp_clone,
                serde_json::json!({
                    "auth_mtime": auth_sec,
                    "email": em,
                    "team": tm,
                })
                .to_string(),
            );
        }
        if let Some(s) = INFLIGHT.get() {
            s.lock().unwrap_or_else(|e| e.into_inner()).remove(&key);
        }
    });
    (None, None)
}

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in s.bytes() {
        if b == b'=' {
            break;
        }
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

fn jwt_email(tok: &str) -> Option<String> {
    let payload = tok.split('.').nth(1)?;
    let decoded = b64_decode(payload)?;
    let claims: Value = serde_json::from_slice(&decoded).ok()?;
    for k in ["email", "upn", "preferred_username", "sub"] {
        if let Some(s) = claims[k].as_str().filter(|s| s.contains('@')) {
            return Some(s.to_string());
        }
    }
    None
}

pub fn logout(home: &Path) -> bool {
    if !isolated(home) {
        return false;
    }
    let _ = std::fs::remove_file(whoami_cache_path(home));
    let p = auth_path(home);
    !p.exists() || std::fs::remove_file(p).is_ok()
}

pub fn find_chat_dir(home: &Path, id: &str) -> Option<(String, PathBuf)> {
    if !crate::harness::Harness::safe_session_id(id) {
        return None;
    }
    let chats = cursor_dir(home).join("chats");
    let rd = std::fs::read_dir(chats).ok()?;
    for bucket in rd.flatten() {
        if !bucket.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let cand = bucket.path().join(id);
        if cand.join("store.db").is_file() || cand.join("meta.json").is_file() {
            let bname = bucket.file_name().to_string_lossy().into_owned();
            return Some((bname, cand));
        }
    }
    None
}

pub fn has_chat_db(home: &Path, id: &str) -> bool {
    find_chat_dir(home, id).is_some_and(|(_, d)| d.join("store.db").is_file())
}

/// Copies a Cursor session (`id`) from `from` (e.g. `~/.cursor` or another slot)
/// into `to` (`~/.godterm/accounts/cursor-1`).
/// Returns `Ok(true)` if a native `cursor-agent` SQLite chat (`store.db`) now
/// exists in `to` (so `--resume <id>` works natively), or `Ok(false)` if only a
/// Cursor Desktop IDE `.jsonl` transcript exists.
pub fn copy_session(from: &Path, to: &Path, id: &str) -> Result<bool, String> {
    if !crate::harness::Harness::safe_session_id(id) || id.contains("..") {
        return Err("invalid Cursor session id".into());
    }
    if same(from, to) || same(&cursor_dir(from), &cursor_dir(to)) {
        return Ok(has_chat_db(to, id));
    }
    let dst_root = cursor_dir(to);
    std::fs::create_dir_all(&dst_root).map_err(|e| format!("{}: {e}", dst_root.display()))?;

    if let Some((bucket, src_chat)) = find_chat_dir(from, id) {
        let dst_chat = dst_root.join("chats").join(bucket).join(id);
        std::fs::create_dir_all(&dst_chat).map_err(|e| format!("{}: {e}", dst_chat.display()))?;
        for e in std::fs::read_dir(&src_chat)
            .map_err(|e| format!("{}: {e}", src_chat.display()))?
            .flatten()
        {
            if e.file_type().is_ok_and(|t| t.is_file()) {
                let dst_file = dst_chat.join(e.file_name());
                std::fs::copy(e.path(), &dst_file)
                    .map_err(|err| format!("{}: {err}", dst_file.display()))?;
            }
        }
        return Ok(dst_chat.join("store.db").is_file());
    }

    // Check if it's a Cursor Desktop IDE transcript in projects/*/agent-transcripts/<id>/<id>.jsonl
    let src_projects = cursor_dir(from).join("projects");
    if let Ok(rd) = std::fs::read_dir(&src_projects) {
        for p in rd.flatten() {
            let src_jsonl = p
                .path()
                .join("agent-transcripts")
                .join(id)
                .join(format!("{id}.jsonl"));
            if src_jsonl.is_file() {
                let dst_dir = dst_root
                    .join("projects")
                    .join(p.file_name())
                    .join("agent-transcripts")
                    .join(id);
                std::fs::create_dir_all(&dst_dir)
                    .map_err(|e| format!("{}: {e}", dst_dir.display()))?;
                let dst_jsonl = dst_dir.join(format!("{id}.jsonl"));
                std::fs::copy(&src_jsonl, &dst_jsonl)
                    .map_err(|e| format!("{}: {e}", dst_jsonl.display()))?;
                return Ok(false);
            }
        }
    }

    Ok(has_chat_db(to, id))
}

/// Discovers the active `cursor-agent` chat ID & optional title for a running
/// tab in `cwd` started around `started_at`.
pub fn active_chat(
    home: &Path,
    cwd: &Path,
    started_at: SystemTime,
) -> Option<(String, Option<String>)> {
    let chats = cursor_dir(home).join("chats");
    let rd = std::fs::read_dir(chats).ok()?;
    let floor_ms = started_at
        .checked_sub(Duration::from_secs(15))
        .unwrap_or(UNIX_EPOCH)
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let canon_cwd = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    let mut best: Option<(u64, String, Option<String>)> = None;

    for bucket in rd.flatten() {
        let Ok(sub) = std::fs::read_dir(bucket.path()) else {
            continue;
        };
        for entry in sub.flatten() {
            let meta_path = entry.path().join("meta.json");
            let Ok(bytes) = std::fs::read(&meta_path) else {
                continue;
            };
            let Ok(v) = serde_json::from_slice::<Value>(&bytes) else {
                continue;
            };
            let Some(mcwd) = v["cwd"].as_str() else {
                continue;
            };
            let mc = Path::new(mcwd)
                .canonicalize()
                .unwrap_or_else(|_| PathBuf::from(mcwd));
            if mc != canon_cwd {
                continue;
            }
            let updated = v["updatedAtMs"]
                .as_u64()
                .or_else(|| v["createdAtMs"].as_u64())
                .unwrap_or(0);
            if updated < floor_ms {
                continue;
            }
            let id = entry.file_name().to_string_lossy().into_owned();
            if !crate::harness::Harness::safe_session_id(&id) {
                continue;
            }
            let title = v["title"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            if best.as_ref().is_none_or(|(b, _, _)| updated > *b) {
                best = Some((updated, id, title));
            }
        }
    }
    best.map(|(_, id, title)| (id, title))
}

impl crate::app::App {
    pub(crate) fn cursor_tick(&mut self) {
        for si in 0..self.panes.len() {
            let Some(a) = self.panes[si].account else {
                continue;
            };
            let Some(cfg) = self.cfg.accounts.get(a) else {
                continue;
            };
            if cfg.harness() != crate::harness::Harness::Cursor {
                continue;
            }
            let dir = cfg.config_dir();
            for t in self.panes[si].tabs.iter_mut() {
                if t.harness != crate::harness::Harness::Cursor
                    || !t.is_running()
                    || matches!(t.kind, crate::pane::LaunchKind::Login)
                {
                    continue;
                }
                if let Some((id, _)) = active_chat(&dir, &t.cwd, t.started) {
                    if t.set_session(Some(id), "cursor-agent created its chat meta.json") {
                        self.state_dirty = true;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_auth_file_detects_login_jwt_email_and_logout() {
        let tmp = std::env::temp_dir().join(format!("godterm-cursor-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join(".cursor")).unwrap();
        assert!(!logged_in(&tmp));
        assert_eq!(email(&tmp), None);

        // {"email":"dev@example.com","sub":"user_123"} in base64url no-pad
        let payload = "eyJlbWFpbCI6ImRldkBleGFtcGxlLmNvbSIsInN1YiI6InVzZXJfMTIzIn0";
        let fake_jwt = format!("eyJhbGciOiJIUzI1NiJ9.{payload}.sig");
        std::fs::write(
            auth_path(&tmp),
            serde_json::json!({"accessToken": fake_jwt, "refreshToken": "ref"}).to_string(),
        )
        .unwrap();

        assert!(logged_in(&tmp));
        assert_eq!(email(&tmp).as_deref(), Some("dev@example.com"));
        if isolated(&tmp) {
            assert!(logout(&tmp));
            assert!(!logged_in(&tmp));
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn copy_session_copies_cli_chat_store_and_active_chat_matches_cwd() {
        let root = std::env::temp_dir().join(format!("godterm-cursor-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let from = root.join("main/.cursor");
        let to = root.join("slot");
        let work = root.join("proj");
        std::fs::create_dir_all(&work).unwrap();
        let id = "7717a131-24d7-4d87-ab27-04290e07d013";
        let chat = from.join("chats/abcd1234").join(id);
        std::fs::create_dir_all(&chat).unwrap();
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        std::fs::write(
            chat.join("meta.json"),
            serde_json::json!({
                "schemaVersion": 1,
                "createdAtMs": now_ms,
                "updatedAtMs": now_ms,
                "hasConversation": true,
                "title": "Test Chat",
                "cwd": work.to_string_lossy(),
            })
            .to_string(),
        )
        .unwrap();
        std::fs::write(chat.join("store.db"), b"sqlite-mock").unwrap();

        let native = copy_session(&from, &to, id).unwrap();
        assert!(native);
        assert!(has_chat_db(&to, id));
        let found = active_chat(&to, &work, SystemTime::now());
        assert_eq!(
            found,
            Some((id.to_string(), Some("Test Chat".to_string())))
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
