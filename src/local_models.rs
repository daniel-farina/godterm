use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock};
use std::time::{Duration, Instant};

use crate::qwen4;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledLocalModel {
    pub id: String,
    pub path: String,
    pub is_symlink: bool,
    pub size_gb: f64,
    pub model_type: String, // "vlm" | "llm" | "audio_tts" | "unknown"
    pub max_model_len: Option<u64>,
    pub quant: String,
    pub active: bool,
    pub loaded_in_server: bool,
    pub is_chat_capable: bool,
    #[serde(default)]
    pub downloading: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogModel {
    pub repo_id: String,
    pub local_id: String,
    pub name: String,
    pub family: String,
    pub quant: String,
    pub est_gb: f64,
    pub min_ram_gb: u64,
    pub ram_fit: String, // "great" | "tight" | "needs_ple" | "too_large"
    pub summary: String,
    pub tag: String,
    pub hf_url: String,
    pub installed: bool,
    pub downloads: Option<u64>,
    pub likes: Option<u64>,
    pub trending_score: Option<f64>,
    pub gated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelStats {
    pub model_id: String,
    pub total_turns: u64,
    pub success_turns: u64,
    pub failed_turns: u64,
    pub oom_aborts: u64,
    pub throttled_events: u64,
    pub success_rate_pct: f64,
    pub avg_tok_per_sec: f64,
    pub peak_tok_per_sec: f64,
    pub total_output_tokens: u64,
    pub total_gpu_minutes: f64,
    pub max_context_tokens: u64,
    pub avg_cache_hit_pct: f64,
    pub last_used: String,
    pub installed: bool,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelHistoryEntry {
    pub model_id: String,
    pub at: String,
    pub action: String, // "selected" | "downloaded" | "deleted"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadJobSnapshot {
    pub running: bool,
    pub done: bool,
    pub ok: bool,
    pub repo_id: String,
    pub local_id: String,
    pub stage: String,
    pub progress_pct: u8,
    #[serde(default)]
    pub downloaded_bytes: u64,
    #[serde(default)]
    pub total_bytes: u64,
    #[serde(default)]
    pub speed_mb_s: f64,
    #[serde(default)]
    pub eta_secs: Option<u64>,
    #[serde(default)]
    pub files_done: u32,
    #[serde(default)]
    pub files_total: u32,
    #[serde(default)]
    pub resumed: bool,
    #[serde(default)]
    pub cancelled: bool,
    pub needs_hf_token: bool,
    pub error: Option<String>,
    pub logs: Vec<String>,
}

impl Default for DownloadJobSnapshot {
    fn default() -> Self {
        Self {
            running: false,
            done: false,
            ok: false,
            repo_id: String::new(),
            local_id: String::new(),
            stage: "idle".into(),
            progress_pct: 0,
            downloaded_bytes: 0,
            total_bytes: 0,
            speed_mb_s: 0.0,
            eta_secs: None,
            files_done: 0,
            files_total: 0,
            resumed: false,
            cancelled: false,
            needs_hf_token: false,
            error: None,
            logs: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ActiveDownloadRecord {
    repo_id: String,
    local_id: String,
    dest: String,
    #[serde(default)]
    total_bytes: u64,
    #[serde(default)]
    files_total: u32,
    started_at: String,
}

static DL_CHILD_PID: AtomicU32 = AtomicU32::new(0);
static DL_CANCEL_REQUESTED: AtomicBool = AtomicBool::new(false);
static DL_AUTO_RESUME_ONCE: Once = Once::new();

fn active_download_path() -> PathBuf {
    qwen4::qwen_root().join("active-download.json")
}

fn save_active_download(rec: &ActiveDownloadRecord) {
    let dir = qwen4::qwen_root();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_string_pretty(rec) {
        let _ = crate::config::write_private(&active_download_path(), s);
    }
}

fn load_active_download() -> Option<ActiveDownloadRecord> {
    std::fs::read_to_string(active_download_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

fn clear_active_download() {
    let _ = std::fs::remove_file(active_download_path());
}

fn measure_download_progress(dest: &Path) -> (u64, u32) {
    fn walk(dir: &Path, in_cache: bool, depth: u8, bytes: &mut u64, files: &mut u32) {
        if depth > 6 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let name = entry.file_name();
            let name_s = name.to_string_lossy();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.is_dir() {
                let child_in_cache = in_cache || name_s == ".cache";
                walk(&p, child_in_cache, depth + 1, bytes, files);
            } else if meta.is_file() {
                if in_cache {
                    if name_s.ends_with(".incomplete") {
                        *bytes = bytes.saturating_add(meta.len());
                    }
                } else if !name_s.starts_with('.') {
                    *bytes = bytes.saturating_add(meta.len());
                    *files = files.saturating_add(1);
                }
            }
        }
    }
    let mut bytes = 0u64;
    let mut files = 0u32;
    walk(dest, false, 0, &mut bytes, &mut files);
    (bytes, files)
}

/// Automatically resume an interrupted Hugging Face model download once after a GodTerm restart.
pub fn maybe_resume_interrupted_download() {
    if cfg!(test) {
        return;
    }
    DL_AUTO_RESUME_ONCE.call_once(|| {
        let already_running = dl_state().lock().unwrap_or_else(|e| e.into_inner()).running;
        if already_running {
            return;
        }
        if let Some(rec) = load_active_download() {
            if !rec.repo_id.trim().is_empty() {
                let _ = download_model_inner(
                    &rec.repo_id,
                    None,
                    true,
                    rec.total_bytes,
                    rec.files_total,
                );
            }
        }
    });
}

fn terminate_pid(pid: u32) {
    if pid == 0 {
        return;
    }
    #[cfg(unix)]
    unsafe {
        let _ = libc::kill(pid as libc::pid_t, libc::SIGTERM);
    }
    #[cfg(windows)]
    {
        let mut c = Command::new("taskkill");
        c.args(["/F", "/T", "/PID", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        qwen4::hide_console_window(&mut c);
        let _ = c.status();
    }
}

pub fn cancel_download(delete_partial: bool) -> Result<Value, String> {
    DL_CANCEL_REQUESTED.store(true, Ordering::SeqCst);
    let pid = DL_CHILD_PID.swap(0, Ordering::SeqCst);
    terminate_pid(pid);
    let rec = load_active_download();
    clear_active_download();

    let (repo_id, local_id) = {
        let mut st = dl_state().lock().unwrap_or_else(|e| e.into_inner());
        let repo = st.repo_id.clone();
        let lid = st.local_id.clone();
        st.running = false;
        st.done = true;
        st.ok = false;
        st.cancelled = true;
        st.stage = "cancelled".into();
        st.speed_mb_s = 0.0;
        st.eta_secs = None;
        st.error = None;
        st.logs.push(if delete_partial {
            "Download cancelled and partial files removed.".into()
        } else {
            "Download paused/cancelled — partial files kept on disk so clicking Download resumes where you left off.".into()
        });
        (repo, lid)
    };

    if delete_partial {
        if let Some(r) = rec {
            let p = PathBuf::from(&r.dest);
            if p.is_dir() && !r.local_id.is_empty() {
                let _ = std::fs::remove_dir_all(&p);
            }
        }
    }

    Ok(json!({
        "cancelled": true,
        "repo_id": repo_id,
        "local_id": local_id,
        "delete_partial": delete_partial,
        "say": if delete_partial {
            "Cancelled download and deleted partial files."
        } else {
            "Cancelled download (partial files kept for instant resume)."
        }
    }))
}

#[derive(Debug, Clone, Serialize)]
pub struct HfSearchResponse {
    pub query: String,
    pub sort: String,
    pub mlx_only: bool,
    pub results: Vec<CatalogModel>,
    pub needs_hf_token: bool,
    pub error: Option<String>,
}

fn dl_state() -> &'static Mutex<DownloadJobSnapshot> {
    static STATE: OnceLock<Mutex<DownloadJobSnapshot>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(DownloadJobSnapshot::default()))
}

pub fn download_job_snapshot() -> DownloadJobSnapshot {
    dl_state().lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn log_dl(stage: &str, pct: u8, line: impl Into<String>) {
    let line = line.into();
    let mut st = dl_state().lock().unwrap_or_else(|e| e.into_inner());
    st.stage = stage.to_string();
    st.progress_pct = pct;
    st.logs.push(line);
    if st.logs.len() > 160 {
        let drop_n = st.logs.len() - 160;
        st.logs.drain(..drop_n);
    }
}

pub fn resolve_hf_token(override_tok: Option<&str>) -> Option<String> {
    if let Some(t) = override_tok.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(t.to_string());
    }
    if let Some(t) = qwen4::load_prefs()
        .hf_token
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        return Some(t);
    }
    if let Ok(t) = std::env::var("HF_TOKEN") {
        let t = t.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    let home = qwen4::discovery_home();
    for p in [
        home.join(".cache/huggingface/token"),
        home.join(".huggingface/token"),
    ] {
        if let Ok(t) = std::fs::read_to_string(&p) {
            let t = t.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}

pub fn mask_token(tok: &str) -> String {
    let chars: Vec<char> = tok.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let head: String = chars[..5].iter().collect();
    let tail: String = chars[chars.len() - 3..].iter().collect();
    format!("{head}…{tail}")
}

fn verify_hf_token_live(token: &str) -> Result<Option<String>, String> {
    if cfg!(test) {
        return Ok(None);
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .timeout_connect(Some(Duration::from_secs(3)))
        .http_status_as_error(false)
        .build()
        .into();
    match agent
        .get("https://huggingface.co/api/whoami-v2")
        .header("User-Agent", "GodTerm/0.5")
        .header("Authorization", &format!("Bearer {token}"))
        .call()
    {
        Ok(mut resp) => {
            let code = resp.status().as_u16();
            if code == 401 || code == 403 {
                return Err(
                    "Hugging Face rejected that token (401/403). Create a Read token at huggingface.co/settings/tokens and try again."
                        .into(),
                );
            }
            if code == 200 {
                let user = resp.body_mut().read_json::<Value>().ok().and_then(|v| {
                    v.get("name")
                        .or_else(|| v.get("fullname"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                });
                return Ok(user);
            }
            Ok(None)
        }
        Err(_) => Ok(None), // offline or transient network error: still allow saving
    }
}

pub fn clear_stale_auth_error() {
    let mut st = dl_state().lock().unwrap_or_else(|e| e.into_inner());
    if !st.running && (st.needs_hf_token || st.error.is_some()) {
        st.needs_hf_token = false;
        if st.done && !st.ok {
            st.done = false;
            st.error = None;
            st.stage = "idle".into();
        }
    }
}

pub fn set_hf_token(token: &str) -> Result<Value, String> {
    let trimmed = token.trim();
    if !trimmed.is_empty() && trimmed.chars().any(|c| c.is_whitespace()) {
        return Err("Token cannot contain spaces or line breaks.".into());
    }
    let verified_user = if trimmed.is_empty() {
        None
    } else {
        verify_hf_token_live(trimmed)?
    };
    let mut prefs = qwen4::load_prefs();
    if trimmed.is_empty() {
        prefs.hf_token = None;
    } else {
        prefs.hf_token = Some(trimmed.to_string());
    }
    qwen4::save_prefs(&prefs).map_err(|e| format!("saving HF token: {e:#}"))?;
    if !trimmed.is_empty() {
        clear_stale_auth_error();
    }
    let eff = resolve_hf_token(None);
    let say = if trimmed.is_empty() {
        "Cleared saved Hugging Face token.".to_string()
    } else if let Some(ref u) = verified_user {
        format!("Verified & saved Hugging Face token for @{u}.")
    } else {
        "Saved Hugging Face read token privately (0600).".to_string()
    };
    Ok(json!({
        "hf_token_configured": eff.is_some(),
        "hf_token_masked": eff.as_deref().map(mask_token),
        "hf_user": verified_user,
        "say": say
    }))
}

fn history_path() -> PathBuf {
    qwen4::qwen_root().join("model-history.json")
}

pub fn load_history() -> Vec<ModelHistoryEntry> {
    std::fs::read_to_string(history_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn append_history(model_id: &str, action: &str) {
    let mut list = load_history();
    list.insert(
        0,
        ModelHistoryEntry {
            model_id: model_id.to_string(),
            at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            action: action.to_string(),
        },
    );
    if list.len() > 60 {
        list.truncate(60);
    }
    let dir = qwen4::qwen_root();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_string_pretty(&list) {
        let _ = crate::config::write_private(&history_path(), s);
    }
}

pub fn infer_quant_tag(id: &str) -> String {
    let low = id.to_ascii_lowercase();
    for (pat, label) in [
        ("oq8e", "oQ8e"),
        ("oq6e", "oQ6e"),
        ("oq4e", "oQ4e"),
        ("oq3e", "oQ3e"),
        ("8bit", "8-bit"),
        ("6bit", "6-bit"),
        ("5bit", "5-bit"),
        ("4bit", "4-bit"),
        ("3bit", "3-bit"),
        ("2bit", "2-bit"),
        ("1bit", "1-bit"),
        ("bf16", "bf16"),
        ("fp16", "fp16"),
        ("fp8", "FP8"),
        ("awq", "AWQ"),
        ("gptq", "GPTQ"),
        ("q8_0", "Q8_0"),
        ("q6_k", "Q6_K"),
        ("q5_k", "Q5_K"),
        ("q4_k", "Q4_K"),
        ("q3_k", "Q3_K"),
        ("iq4", "IQ4"),
        ("gguf", "GGUF"),
        ("mlx", "MLX"),
    ] {
        if low.contains(pat) {
            return label.to_string();
        }
    }
    if qwen4::is_apple_silicon() {
        "MLX".to_string()
    } else {
        "HF".to_string()
    }
}

pub fn compute_ram_fit(est_gb: f64, ram_gb: u64) -> String {
    if ram_gb == 0 || est_gb <= 0.0 {
        return "great".to_string();
    }
    let r = ram_gb as f64;
    if est_gb <= r * 0.55 {
        "great".to_string()
    } else if est_gb <= r * 0.72 {
        "tight".to_string()
    } else if est_gb <= r * 0.88 {
        "needs_ple".to_string()
    } else {
        "too_large".to_string()
    }
}

fn dir_size_bytes(path: &Path, depth: u8) -> u64 {
    if depth > 4 {
        return 0;
    }
    let Ok(rd) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total: u64 = 0;
    for entry in rd.flatten() {
        let p = entry.path();
        if let Ok(meta) = std::fs::metadata(&p) {
            if meta.is_file() {
                total = total.saturating_add(meta.len());
            } else if meta.is_dir() {
                total = total.saturating_add(dir_size_bytes(&p, depth + 1));
            }
        }
    }
    total
}

fn looks_like_model_dir(p: &Path) -> bool {
    let real = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    if !real.is_dir() {
        return false;
    }
    if real.join("config.json").is_file() || real.join("model.safetensors.index.json").is_file() {
        return true;
    }
    let Ok(rd) = std::fs::read_dir(&real) else {
        return false;
    };
    for e in rd.flatten() {
        let low = e.file_name().to_string_lossy().to_ascii_lowercase();
        if low.ends_with(".safetensors") || low.ends_with(".gguf") {
            return true;
        }
        // Also recognize nested GGUF quant folders (e.g. unsloth/Qwen4-35B-A3B-GGUF/Q4_K_M/*.gguf)
        let child = e.path();
        if child.is_dir() {
            if let Ok(sub) = std::fs::read_dir(&child) {
                if sub.flatten().any(|se| {
                    se.file_name()
                        .to_string_lossy()
                        .to_ascii_lowercase()
                        .ends_with(".gguf")
                }) {
                    return true;
                }
            }
        }
    }
    false
}

fn is_chat_model_type(model_type: &str, id: &str) -> bool {
    let mt = model_type.to_ascii_lowercase();
    let low = id.to_ascii_lowercase();
    if mt.contains("tts")
        || mt.contains("asr")
        || mt.contains("audio")
        || mt.contains("embed")
        || mt.contains("rerank")
    {
        return false;
    }
    if low.contains("-tts")
        || low.contains("pocket-tts")
        || low.contains("whisper")
        || low.contains("parakeet")
        || low.contains("embed")
    {
        return false;
    }
    true
}

fn fetch_omlx_models_detail(base_url: &str) -> (bool, BTreeMap<String, (String, Option<u64>)>) {
    let endpoint = format!("{}/v1/models", base_url.trim_end_matches('/'));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_millis(1500)))
        .timeout_connect(Some(Duration::from_millis(900)))
        .http_status_as_error(false)
        .build()
        .into();

    let mut map = BTreeMap::new();
    let mut running = false;
    if let Ok(mut resp) = agent.get(&endpoint).call() {
        if resp.status().as_u16() == 200 {
            running = true;
            if let Ok(v) = resp.body_mut().read_json::<Value>() {
                if let Some(arr) = v.get("data").and_then(Value::as_array) {
                    for item in arr {
                        if let Some(id) = item.get("id").and_then(Value::as_str) {
                            if !id.is_empty() {
                                let mt = item
                                    .get("model_type")
                                    .and_then(Value::as_str)
                                    .unwrap_or("llm")
                                    .to_string();
                                let max_len = item.get("max_model_len").and_then(Value::as_u64);
                                map.insert(id.to_string(), (mt, max_len));
                            }
                        }
                    }
                }
            }
        }
    }
    (running, map)
}

pub fn list_installed_models() -> (bool, Vec<InstalledLocalModel>) {
    let home = qwen4::discovery_home();
    let app_home = crate::config::app_home();
    let base = qwen4::resolve_base_url_for(&home);
    let active_id = qwen4::active_model_id();
    let (running, server_map) = fetch_omlx_models_detail(&base);

    let mut dirs = qwen4::omlx_model_dirs(&home);
    for extra in [
        home.join("models/omlx/models"),
        home.join("qwen4/models"),
        app_home.join("qwen4/models"),
    ] {
        if !dirs.contains(&extra) {
            dirs.push(extra);
        }
    }

    let active_dl_id = {
        let st = dl_state().lock().unwrap_or_else(|e| e.into_inner());
        if st.running && !st.local_id.is_empty() {
            Some(st.local_id.clone())
        } else {
            None
        }
    };
    let mut by_id: BTreeMap<String, InstalledLocalModel> = BTreeMap::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if name.starts_with('.') || by_id.contains_key(&name) {
                continue;
            }
            if !looks_like_model_dir(&p) {
                continue;
            }
            let is_symlink = std::fs::symlink_metadata(&p)
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            let real = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            let bytes = dir_size_bytes(&real, 0);
            let size_gb = ((bytes as f64 / 1_073_741_824.0) * 10.0).round() / 10.0;
            let (server_mt, max_len) = server_map
                .get(&name)
                .cloned()
                .unwrap_or_else(|| ("llm".to_string(), None));
            let loaded_in_server = server_map.contains_key(&name);
            let chat_capable = is_chat_model_type(&server_mt, &name);
            by_id.insert(
                name.clone(),
                InstalledLocalModel {
                    id: name.clone(),
                    path: p.to_string_lossy().into_owned(),
                    is_symlink,
                    size_gb,
                    model_type: server_mt,
                    max_model_len: max_len,
                    quant: infer_quant_tag(&name),
                    active: name == active_id,
                    loaded_in_server,
                    is_chat_capable: chat_capable,
                    downloading: active_dl_id.as_deref() == Some(name.as_str()),
                },
            );
        }
    }

    // Also include any live server models not discovered in standard dirs
    for (id, (mt, max_len)) in &server_map {
        if !by_id.contains_key(id) {
            let chat_capable = is_chat_model_type(mt, id);
            by_id.insert(
                id.clone(),
                InstalledLocalModel {
                    id: id.clone(),
                    path: String::new(),
                    is_symlink: false,
                    size_gb: 0.0,
                    model_type: mt.clone(),
                    max_model_len: *max_len,
                    quant: infer_quant_tag(id),
                    active: id == &active_id,
                    loaded_in_server: true,
                    is_chat_capable: chat_capable,
                    downloading: active_dl_id.as_deref() == Some(id.as_str()),
                },
            );
        }
    }

    let mut list: Vec<InstalledLocalModel> = by_id.into_values().collect();
    list.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then(b.is_chat_capable.cmp(&a.is_chat_capable))
            .then(a.id.cmp(&b.id))
    });
    (running, list)
}

pub fn select_active_model(model_id: &str) -> Result<Value, String> {
    let trimmed = model_id.trim();
    if trimmed.is_empty() {
        return Err("model_id is required".into());
    }
    let home = qwen4::discovery_home();
    let mut prefs = qwen4::load_prefs();
    prefs.model = Some(trimmed.to_string());
    qwen4::save_prefs(&prefs).map_err(|e| format!("saving prefs: {e:#}"))?;

    // Only touch ~/.omlx/model_settings.json on macOS or when ~/.omlx already exists.
    let omlx_root = home.join(".omlx");
    if qwen4::current_platform() == "macos" || omlx_root.exists() {
        let mpath = qwen4::omlx_model_settings_path(&home);
        let mut doc: Value = std::fs::read_to_string(&mpath)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| json!({"version": 3, "models": {}}));
        if !doc.is_object() {
            doc = json!({"version": 3, "models": {}});
        }
        if doc.get("models").and_then(Value::as_object).is_none() {
            doc["models"] = json!({});
        }
        if let Some(models_obj) = doc["models"].as_object_mut() {
            for (k, v) in models_obj.iter_mut() {
                if let Some(o) = v.as_object_mut() {
                    o.insert("is_default".into(), json!(k == trimmed));
                }
            }
            let mut entry = models_obj
                .get(trimmed)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            entry.insert("trust_remote_code".into(), json!(true));
            entry.insert("is_default".into(), json!(true));
            let low = trimmed.to_ascii_lowercase();
            if low.contains("mtp") && !entry.contains_key("mtp_enabled") {
                entry.insert("mtp_enabled".into(), json!(true));
            }
            if low.contains("qwen4") && !entry.contains_key("qwen4_ple_ssd_offload") {
                let ram_gb = qwen4::detect_ram_gb(qwen4::current_platform());
                entry.insert(
                    "qwen4_ple_ssd_offload".into(),
                    json!(ram_gb > 0 && ram_gb < 64),
                );
            }
            models_obj.insert(trimmed.to_string(), Value::Object(entry));
        }
        if let Some(parent) = mpath.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(
            &mpath,
            serde_json::to_string_pretty(&doc).unwrap_or_default(),
        );
    }

    // Regenerate cross-OS launcher scripts (start-linux.sh / start-windows.ps1) with the selected model.
    let _ = qwen4::write_platform_scripts_for(&qwen4::qwen_root(), qwen4::DEFAULT_PORT, trimmed);

    // Check if the running local server already exposes this model (if not, caller should reload it).
    let needs_server_reload = if cfg!(test) {
        false
    } else {
        let (running, server_map) = fetch_omlx_models_detail(&qwen4::base_url());
        running && !server_map.contains_key(trimmed)
    };

    append_history(trimmed, "selected");
    Ok(json!({
        "active_model": trimmed,
        "needs_server_reload": needs_server_reload,
        "say": if qwen4::is_apple_silicon() {
            format!("Switched active local MLX model to {trimmed}.")
        } else {
            format!("Switched active local model to {trimmed}.")
        }
    }))
}

pub fn curated_catalog_for(
    platform: &str,
    apple_silicon: bool,
    ram_gb: u64,
    installed_ids: &HashSet<String>,
) -> Vec<CatalogModel> {
    struct Entry {
        repo_id: &'static str,
        name: &'static str,
        family: &'static str,
        quant: &'static str,
        est_gb: f64,
        min_ram_gb: u64,
        tag: &'static str,
        summary: &'static str,
        downloads: u64,
        likes: u64,
    }
    const APPLE_SILICON_ITEMS: &[Entry] = &[
        Entry {
            repo_id: "mlx-community/Qwen4-35B-A3B-oQ6e-mtp",
            name: "Qwen4 35B-A3B (oQ6e MTP)",
            family: "Qwen4",
            quant: "oQ6e",
            est_gb: 45.0,
            min_ram_gb: 64,
            tag: "Flagship",
            summary: "1M ctx multimodal MoE (3.8B active) · best coding accuracy + Looped T=2",
            downloads: 20_000,
            likes: 30,
        },
        Entry {
            repo_id: "mlx-community/Qwen4-35B-A3B-oQ4e-mtp",
            name: "Qwen4 35B-A3B (oQ4e MTP)",
            family: "Qwen4",
            quant: "oQ4e",
            est_gb: 31.0,
            min_ram_gb: 48,
            tag: "Most Popular Qwen4",
            summary: "#1 downloaded Qwen4 MLX quant · fast 4-bit MTP with PLE SSD offload",
            downloads: 66_400,
            likes: 167,
        },
        Entry {
            repo_id: "mlx-community/Qwen4-35B-A3B-oQ8e-mtp",
            name: "Qwen4 35B-A3B (oQ8e MTP)",
            family: "Qwen4",
            quant: "oQ8e",
            est_gb: 58.0,
            min_ram_gb: 96,
            tag: "Max Precision",
            summary: "Near-lossless 8-bit Qwen4 MTP for 96–192+ GB Apple Silicon",
            downloads: 13_400,
            likes: 30,
        },
        Entry {
            repo_id: "mlx-community/Qwen4-35B-A3B-oQ3e-mtp",
            name: "Qwen4 35B-A3B (oQ3e MTP)",
            family: "Qwen4",
            quant: "oQ3e",
            est_gb: 23.0,
            min_ram_gb: 32,
            tag: "Compact",
            summary: "Ultra-lean 3-bit Qwen4 MTP built for 32–48 GB Macs",
            downloads: 5_600,
            likes: 12,
        },
        Entry {
            repo_id: "dsif2012/Qwen4-35B-A3B-Uncensored-oQ4e-mtp",
            name: "Qwen4 35B-A3B Uncensored (oQ4e)",
            family: "Qwen4 Uncensored",
            quant: "oQ4e",
            est_gb: 31.0,
            min_ram_gb: 48,
            tag: "Abliterated",
            summary: "MLX counterpart to Qwen4-35B-A3B-Uncensored · multimodal, unrestricted",
            downloads: 9_200,
            likes: 19,
        },
        Entry {
            repo_id: "orcarouter/Qwen4-35B-A3B-abliterated-MLX",
            name: "Qwen4 35B-A3B Abliterated MLX",
            family: "Qwen4 Uncensored",
            quant: "MLX",
            est_gb: 32.0,
            min_ram_gb: 48,
            tag: "Trending",
            summary: "Top-trending abliterated Qwen4 MLX variant on Hugging Face",
            downloads: 4_500,
            likes: 111,
        },
        Entry {
            repo_id: "lmstudio-community/Qwen3.8-27B-MLX-4bit",
            name: "Qwen3.8 27B (MLX 4-bit)",
            family: "Qwen3.8",
            quant: "4-bit",
            est_gb: 16.0,
            min_ram_gb: 24,
            tag: "2.3M Downloads",
            summary: "Most downloaded dense 27B MLX reasoning & coding model on HF",
            downloads: 2_290_000,
            likes: 119,
        },
        Entry {
            repo_id: "mlx-community/Qwen3.8-27B-4bit",
            name: "Qwen3.8 27B (mlx-community 4-bit)",
            family: "Qwen3.8",
            quant: "4-bit",
            est_gb: 16.0,
            min_ram_gb: 24,
            tag: "1.27M Downloads",
            summary: "Official mlx-community 4-bit Qwen3.8-27B with strong tool calling",
            downloads: 1_273_000,
            likes: 266,
        },
        Entry {
            repo_id: "lmstudio-community/gemma-4-E4B-it-MLX-4bit",
            name: "Gemma 4 E4B Instruct (4-bit)",
            family: "Gemma 4",
            quant: "4-bit",
            est_gb: 5.5,
            min_ram_gb: 16,
            tag: "Ultra Fast",
            summary: "1.23M+ downloads · super fast multimodal helper for 16–32 GB Macs",
            downloads: 1_235_000,
            likes: 34,
        },
        Entry {
            repo_id: "prism-ml/Ternary-Bonsai-27B-mlx-2bit",
            name: "Ternary Bonsai 27B (2-bit MLX)",
            family: "Bonsai",
            quant: "2-bit",
            est_gb: 8.5,
            min_ram_gb: 16,
            tag: "2-bit Extreme",
            summary: "954k+ downloads · 27B capability packed into ~8.5 GB MLX footprint",
            downloads: 954_000,
            likes: 212,
        },
    ];

    const CROSS_OS_ITEMS: &[Entry] = &[
        Entry {
            repo_id: "unsloth/Qwen4-35B-A3B-GGUF",
            name: "Qwen4 35B-A3B (GGUF)",
            family: "Qwen4",
            quant: "GGUF",
            est_gb: 24.0,
            min_ram_gb: 32,
            tag: "Recommended GGUF",
            summary:
                "llama.cpp / llama-server GGUF · fast CUDA, ROCm & CPU hybrid on Linux & Windows",
            downloads: 185_000,
            likes: 420,
        },
        Entry {
            repo_id: "Qwen/Qwen4-35B-A3B",
            name: "Qwen4 35B-A3B (Official vLLM)",
            family: "Qwen4",
            quant: "bf16",
            est_gb: 70.0,
            min_ram_gb: 80,
            tag: "Official vLLM",
            summary: "Official Qwen4 35B-A3B MoE (3.8B active) for Linux CUDA / ROCm / WSL2 vLLM",
            downloads: 340_000,
            likes: 890,
        },
        Entry {
            repo_id: "HauhauCS/Qwen4-35B-A3B-Uncensored-Aggressive",
            name: "Qwen4 35B-A3B Uncensored Aggressive",
            family: "Qwen4 Uncensored",
            quant: "GGUF",
            est_gb: 24.0,
            min_ram_gb: 32,
            tag: "Abliterated",
            summary:
                "Uncensored Qwen4 35B-A3B community release · compatible with llama-server & vLLM",
            downloads: 64_000,
            likes: 310,
        },
        Entry {
            repo_id: "unsloth/Qwen3.8-27B-GGUF",
            name: "Qwen3.8 27B (GGUF)",
            family: "Qwen3.8",
            quant: "GGUF",
            est_gb: 17.0,
            min_ram_gb: 24,
            tag: "Popular Dense",
            summary: "Strong dense 27B coding & reasoning GGUF for llama-server & Ollama",
            downloads: 920_000,
            likes: 510,
        },
        Entry {
            repo_id: "unsloth/gemma-4-E4B-it-GGUF",
            name: "Gemma 4 E4B Instruct (GGUF)",
            family: "Gemma 4",
            quant: "GGUF",
            est_gb: 5.5,
            min_ram_gb: 12,
            tag: "Ultra Fast",
            summary:
                "Compact multimodal helper GGUF · fast even on 12–16 GB RAM or CPU-only setups",
            downloads: 780_000,
            likes: 245,
        },
        Entry {
            repo_id: "Qwen/Qwen3-Coder-30B-A3B-Instruct",
            name: "Qwen3 Coder 30B-A3B Instruct",
            family: "Qwen3 Coder",
            quant: "bf16",
            est_gb: 60.0,
            min_ram_gb: 64,
            tag: "Coding MoE",
            summary: "Dedicated coding MoE with native tool calling for vLLM / SGLang",
            downloads: 610_000,
            likes: 430,
        },
    ];

    let items = if platform == "macos" && apple_silicon {
        APPLE_SILICON_ITEMS
    } else {
        CROSS_OS_ITEMS
    };

    items
        .iter()
        .map(|it| {
            let local_id = it
                .repo_id
                .rsplit('/')
                .next()
                .unwrap_or(it.repo_id)
                .to_string();
            let installed = installed_ids.contains(&local_id)
                || installed_ids.contains(&it.repo_id.replace('/', "--"));
            CatalogModel {
                repo_id: it.repo_id.to_string(),
                local_id,
                name: it.name.to_string(),
                family: it.family.to_string(),
                quant: it.quant.to_string(),
                est_gb: it.est_gb,
                min_ram_gb: it.min_ram_gb,
                ram_fit: compute_ram_fit(it.est_gb, ram_gb),
                summary: it.summary.to_string(),
                tag: it.tag.to_string(),
                hf_url: format!("https://huggingface.co/{}", it.repo_id),
                installed,
                downloads: Some(it.downloads),
                likes: Some(it.likes),
                trending_score: None,
                gated: false,
            }
        })
        .collect()
}

pub fn curated_catalog(ram_gb: u64, installed_ids: &HashSet<String>) -> Vec<CatalogModel> {
    curated_catalog_for(
        qwen4::current_platform(),
        qwen4::is_apple_silicon(),
        ram_gb,
        installed_ids,
    )
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn estimate_size_gb_from_id(id: &str) -> f64 {
    let low = id.to_ascii_lowercase();
    let params_b: f64 = if low.contains("72b") || low.contains("70b") {
        70.0
    } else if low.contains("35b") {
        35.0
    } else if low.contains("32b") {
        32.0
    } else if low.contains("27b") {
        27.0
    } else if low.contains("14b") {
        14.0
    } else if low.contains("8b") || low.contains("7b") {
        8.0
    } else if low.contains("4b") || low.contains("e4b") {
        4.5
    } else if low.contains("2b") || low.contains("1.7b") {
        2.0
    } else {
        16.0
    };
    let bpw: f64 = if low.contains("oq8") || low.contains("8bit") || low.contains("q8") {
        1.15
    } else if low.contains("oq6") || low.contains("6bit") || low.contains("q6") {
        0.85
    } else if low.contains("5bit") {
        0.72
    } else if low.contains("oq4") || low.contains("4bit") || low.contains("q4") {
        0.60
    } else if low.contains("oq3") || low.contains("3bit") {
        0.48
    } else if low.contains("2bit") {
        0.32
    } else if low.contains("1bit") {
        0.20
    } else if low.contains("bf16") || low.contains("fp16") {
        2.1
    } else {
        0.65
    };
    // Qwen4 includes ~20.5B PLE table (~12-18 GB extra)
    let ple_extra = if low.contains("qwen4") { 14.0 } else { 0.0 };
    (((params_b * bpw) + ple_extra) * 10.0).round() / 10.0
}

pub fn parse_hf_search_items(
    arr: &[Value],
    ram_gb: u64,
    installed_ids: &HashSet<String>,
) -> Vec<CatalogModel> {
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(repo_id) = item.get("id").and_then(Value::as_str) else {
            continue;
        };
        let local_id = repo_id.rsplit('/').next().unwrap_or(repo_id).to_string();
        let author = repo_id.split('/').next().unwrap_or("hf");
        let downloads = item.get("downloads").and_then(Value::as_u64).unwrap_or(0);
        let likes = item.get("likes").and_then(Value::as_u64).unwrap_or(0);
        let trending = item.get("trendingScore").and_then(Value::as_f64);
        let gated = match item.get("gated") {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => !s.is_empty() && s != "false",
            _ => false,
        };
        let pipeline = item
            .get("pipeline_tag")
            .and_then(Value::as_str)
            .unwrap_or("text-generation");
        let est_gb = item
            .pointer("/safetensors/total")
            .and_then(Value::as_u64)
            .map(|p| ((p as f64 * 0.65 / 1_000_000_000.0) * 10.0).round() / 10.0)
            .filter(|gb| *gb > 0.5)
            .unwrap_or_else(|| estimate_size_gb_from_id(repo_id));
        let quant = infer_quant_tag(repo_id);
        let installed = installed_ids.contains(&local_id)
            || installed_ids.contains(&repo_id.replace('/', "--"));
        let tag = if gated {
            "Gated (Token)".to_string()
        } else if let Some(ts) = trending.filter(|t| *t >= 20.0) {
            format!("Trending {:.0}", ts)
        } else {
            quant.clone()
        };
        let summary = format!("by {author} · {pipeline}");
        out.push(CatalogModel {
            repo_id: repo_id.to_string(),
            local_id: local_id.clone(),
            name: local_id,
            family: author.to_string(),
            quant,
            est_gb,
            min_ram_gb: (est_gb * 1.35).ceil() as u64,
            ram_fit: compute_ram_fit(est_gb, ram_gb),
            summary,
            tag,
            hf_url: format!("https://huggingface.co/{repo_id}"),
            installed,
            downloads: Some(downloads),
            likes: Some(likes),
            trending_score: trending,
            gated,
        });
    }
    out
}

pub fn search_hf_models(query: &str, sort: &str, mlx_only: bool, limit: usize) -> HfSearchResponse {
    let q = query.trim();
    let sort_key = match sort.trim().to_ascii_lowercase().as_str() {
        "likes" => "likes",
        "trending" | "trendingscore" | "trending_score" => "trendingScore",
        _ => "downloads",
    };
    let lim = limit.clamp(1, 30);
    let ram_gb = qwen4::detect_ram_gb(qwen4::current_platform());
    let (_, installed) = list_installed_models();
    let installed_ids: HashSet<String> = installed.iter().map(|m| m.id.clone()).collect();

    let mut url =
        format!("https://huggingface.co/api/models?sort={sort_key}&direction=-1&limit={lim}");
    if mlx_only {
        url.push_str("&filter=mlx");
    }
    if !q.is_empty() {
        url.push_str("&search=");
        url.push_str(&urlencode(q));
    }

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .timeout_connect(Some(Duration::from_secs(5)))
        .http_status_as_error(false)
        .build()
        .into();

    let mut req = agent.get(&url).header("User-Agent", "GodTerm/0.5");
    if let Some(tok) = resolve_hf_token(None) {
        req = req.header("Authorization", &format!("Bearer {tok}"));
    }

    match req.call() {
        Ok(mut resp) => {
            let code = resp.status().as_u16();
            if code == 401 || code == 403 {
                return HfSearchResponse {
                    query: q.to_string(),
                    sort: sort_key.to_string(),
                    mlx_only,
                    results: vec![],
                    needs_hf_token: true,
                    error: Some(
                        "Hugging Face returned 401/403 — please add a Hugging Face Read Token."
                            .into(),
                    ),
                };
            }
            if code != 200 {
                return HfSearchResponse {
                    query: q.to_string(),
                    sort: sort_key.to_string(),
                    mlx_only,
                    results: vec![],
                    needs_hf_token: false,
                    error: Some(format!("Hugging Face API returned HTTP {code}")),
                };
            }
            match resp.body_mut().read_json::<Value>() {
                Ok(Value::Array(arr)) => HfSearchResponse {
                    query: q.to_string(),
                    sort: sort_key.to_string(),
                    mlx_only,
                    results: parse_hf_search_items(&arr, ram_gb, &installed_ids),
                    needs_hf_token: false,
                    error: None,
                },
                Ok(_) => HfSearchResponse {
                    query: q.to_string(),
                    sort: sort_key.to_string(),
                    mlx_only,
                    results: vec![],
                    needs_hf_token: false,
                    error: Some("Unexpected Hugging Face response shape".into()),
                },
                Err(e) => HfSearchResponse {
                    query: q.to_string(),
                    sort: sort_key.to_string(),
                    mlx_only,
                    results: vec![],
                    needs_hf_token: false,
                    error: Some(format!("Parsing HF response failed: {e}")),
                },
            }
        }
        Err(e) => HfSearchResponse {
            query: q.to_string(),
            sort: sort_key.to_string(),
            mlx_only,
            results: vec![],
            needs_hf_token: false,
            error: Some(format!("Could not reach Hugging Face: {e}")),
        },
    }
}

pub fn validate_repo_id(repo_id: &str) -> Result<(String, String), String> {
    let trimmed = repo_id.trim().trim_start_matches("https://huggingface.co/");
    let trimmed = trimmed.trim_matches('/');
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.len() != 2
        || parts[0].is_empty()
        || parts[1].is_empty()
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.chars().any(|c| c.is_whitespace())
    {
        return Err(
            "repo_id must look like 'owner/model-name' (e.g. mlx-community/Qwen4-35B-A3B-oQ4e-mtp)"
                .into(),
        );
    }
    Ok((trimmed.to_string(), parts[1].to_string()))
}

fn find_download_python(home: &Path, app_home: &Path) -> Option<PathBuf> {
    if cfg!(windows) {
        let direct = [
            app_home.join("qwen4/.venv/Scripts/python.exe"),
            home.join("qwen4/.venv/Scripts/python.exe"),
        ];
        for p in direct {
            if p.is_file() {
                return Some(p);
            }
        }
        for name in ["python", "python3", "py"] {
            if let Some(p) = crate::deps::which(name) {
                return Some(p);
            }
        }
        None
    } else {
        let direct = [
            app_home.join("qwen4/.venv/bin/python"),
            app_home.join("qwen4/.venv/bin/python3"),
            home.join("qwen4/.venv/bin/python"),
            home.join("qwen4/.venv/bin/python3"),
            PathBuf::from("/opt/homebrew/bin/python3"),
            PathBuf::from("/usr/local/bin/python3"),
            PathBuf::from("/usr/bin/python3"),
        ];
        for p in direct {
            if p.is_file() {
                return Some(p);
            }
        }
        for name in ["python3", "python"] {
            if let Some(p) = crate::deps::which(name) {
                return Some(p);
            }
        }
        None
    }
}

pub fn download_model(
    repo_id: &str,
    hf_token_override: Option<&str>,
) -> Result<DownloadJobSnapshot, String> {
    download_model_inner(repo_id, hf_token_override, false, 0, 0)
}

fn download_model_inner(
    repo_id: &str,
    hf_token_override: Option<&str>,
    resumed: bool,
    prior_total_bytes: u64,
    prior_files_total: u32,
) -> Result<DownloadJobSnapshot, String> {
    let (clean_repo, local_id) = validate_repo_id(repo_id)?;
    let home_now = qwen4::discovery_home();
    let app_home_now = crate::config::app_home();
    let model_base_dir = qwen4::omlx_model_dirs(&home_now)
        .into_iter()
        .next()
        .unwrap_or_else(|| {
            if qwen4::is_apple_silicon() {
                home_now.join("models/omlx/models")
            } else {
                app_home_now.join("qwen4/models")
            }
        });
    let dest_now = model_base_dir.join(&local_id);
    let (existing_bytes, existing_files) = measure_download_progress(&dest_now);
    let effective_resumed = resumed || existing_bytes > 10 * 1024 * 1024;
    let init_pct = if prior_total_bytes > 0 {
        ((existing_bytes.saturating_mul(100)) / prior_total_bytes).min(99) as u8
    } else {
        2
    };

    DL_CANCEL_REQUESTED.store(false, Ordering::SeqCst);
    {
        let mut st = dl_state().lock().unwrap_or_else(|e| e.into_inner());
        if st.running {
            return Ok(st.clone());
        }
        *st = DownloadJobSnapshot {
            running: true,
            done: false,
            ok: false,
            repo_id: clean_repo.clone(),
            local_id: local_id.clone(),
            stage: if effective_resumed {
                "resuming".into()
            } else {
                "starting".into()
            },
            progress_pct: init_pct,
            downloaded_bytes: existing_bytes,
            total_bytes: prior_total_bytes,
            speed_mb_s: 0.0,
            eta_secs: None,
            files_done: existing_files,
            files_total: prior_files_total,
            resumed: effective_resumed,
            cancelled: false,
            needs_hf_token: false,
            error: None,
            logs: vec![if effective_resumed {
                format!(
                    "Resuming Hugging Face download for {clean_repo} ({:.1} GB already on disk)…",
                    existing_bytes as f64 / 1_073_741_824.0
                )
            } else {
                format!("Starting Hugging Face download for {clean_repo}…")
            }],
        };
    }

    if let Some(t) = hf_token_override.map(str::trim).filter(|s| !s.is_empty()) {
        let _ = set_hf_token(t);
    }
    let token = resolve_hf_token(hf_token_override);

    save_active_download(&ActiveDownloadRecord {
        repo_id: clean_repo.clone(),
        local_id: local_id.clone(),
        dest: dest_now.to_string_lossy().into_owned(),
        total_bytes: prior_total_bytes,
        files_total: prior_files_total,
        started_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    });

    std::thread::spawn(move || {
        let home = qwen4::discovery_home();
        let app_home = crate::config::app_home();
        let _ = std::fs::create_dir_all(&model_base_dir);
        let dest = dest_now;

        log_dl(
            "downloading",
            init_pct.max(3),
            format!("Target directory: {}", dest.display()),
        );

        let Some(py) = find_download_python(&home, &app_home) else {
            clear_active_download();
            let mut st = dl_state().lock().unwrap_or_else(|e| e.into_inner());
            st.running = false;
            st.done = true;
            st.ok = false;
            st.stage = "error".into();
            st.error = Some(
                "Python 3 not found. Install Python 3 and run `pip install huggingface_hub`, then retry."
                    .into(),
            );
            return;
        };

        let script = r#"
import os, sys
try:
    from huggingface_hub import HfApi, snapshot_download
except ImportError:
    print("MISSING_HUGGINGFACE_HUB", file=sys.stderr, flush=True)
    sys.exit(42)
repo = sys.argv[1]
dest = sys.argv[2]
tok = os.environ.get("HF_TOKEN") or None
try:
    info = HfApi(token=tok).model_info(repo, files_metadata=True)
    siblings = getattr(info, "siblings", None) or []
    total_bytes = sum(int(getattr(s, "size", 0) or 0) for s in siblings)
    files_total = len(siblings)
    print(f"GODTERM_META total_bytes={total_bytes} files_total={files_total}", file=sys.stderr, flush=True)
except Exception as e:
    print(f"Metadata check note: {e}", file=sys.stderr, flush=True)
print(f"Fetching {repo} -> {dest}", file=sys.stderr, flush=True)
snapshot_download(repo_id=repo, local_dir=dest, token=tok)
print("DOWNLOAD_COMPLETE", file=sys.stderr, flush=True)
"#;

        let mut cmd = Command::new(&py);
        cmd.args(["-c", script, &clean_repo])
            .arg(&dest)
            .env("HF_HUB_ENABLE_HF_TRANSFER", "0")
            .env("HF_HUB_DISABLE_PROGRESS_BARS", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        if let Some(ref tok) = token {
            cmd.env("HF_TOKEN", tok);
        }
        qwen4::hide_console_window(&mut cmd);

        match cmd.spawn() {
            Ok(mut child) => {
                DL_CHILD_PID.store(child.id(), Ordering::SeqCst);
                let monitor_stop = Arc::new(AtomicBool::new(false));
                let monitor_stop_bg = Arc::clone(&monitor_stop);
                let monitor_dest = dest.clone();
                let monitor_handle = std::thread::spawn(move || {
                    let mut prev_bytes = measure_download_progress(&monitor_dest).0;
                    let mut prev_at = Instant::now();
                    let mut ema_mb_s: f64 = 0.0;
                    while !monitor_stop_bg.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(900));
                        if monitor_stop_bg.load(Ordering::Relaxed) {
                            break;
                        }
                        let (cur_bytes, cur_files) = measure_download_progress(&monitor_dest);
                        let now = Instant::now();
                        let dt = now.duration_since(prev_at).as_secs_f64().max(0.2);
                        let delta = cur_bytes.saturating_sub(prev_bytes);
                        let inst_mb_s = (delta as f64 / 1_048_576.0) / dt;
                        ema_mb_s = if ema_mb_s <= 0.01 {
                            inst_mb_s
                        } else {
                            ema_mb_s * 0.65 + inst_mb_s * 0.35
                        };
                        prev_bytes = cur_bytes;
                        prev_at = now;

                        let mut st = dl_state().lock().unwrap_or_else(|e| e.into_inner());
                        if !st.running {
                            break;
                        }
                        st.downloaded_bytes = cur_bytes;
                        st.files_done = cur_files;
                        st.speed_mb_s = (ema_mb_s * 10.0).round() / 10.0;
                        if st.total_bytes > 0 {
                            let pct =
                                ((cur_bytes.saturating_mul(100)) / st.total_bytes).min(99) as u8;
                            st.progress_pct = pct.max(2);
                            if ema_mb_s > 0.1 && st.total_bytes > cur_bytes {
                                let rem_mb = (st.total_bytes - cur_bytes) as f64 / 1_048_576.0;
                                st.eta_secs = Some((rem_mb / ema_mb_s).ceil() as u64);
                            } else {
                                st.eta_secs = None;
                            }
                        } else if cur_bytes > 0 {
                            st.progress_pct = st.progress_pct.max(10).min(95);
                        }
                    }
                });

                let mut saw_auth_err = false;
                let mut saw_gated_err = false;
                let mut saw_missing_hf_hub = false;
                if let Some(stderr) = child.stderr.take() {
                    let reader = BufReader::new(stderr);
                    for line in reader.lines().map_while(Result::ok) {
                        let l = line.trim().to_string();
                        if l.is_empty() {
                            continue;
                        }
                        if let Some(meta) = l.strip_prefix("GODTERM_META ") {
                            let mut tb: u64 = 0;
                            let mut ft: u32 = 0;
                            for part in meta.split_whitespace() {
                                if let Some(v) = part.strip_prefix("total_bytes=") {
                                    tb = v.parse().unwrap_or(0);
                                } else if let Some(v) = part.strip_prefix("files_total=") {
                                    ft = v.parse().unwrap_or(0);
                                }
                            }
                            if tb > 0 || ft > 0 {
                                let mut st = dl_state().lock().unwrap_or_else(|e| e.into_inner());
                                if tb > 0 {
                                    st.total_bytes = tb;
                                }
                                if ft > 0 {
                                    st.files_total = ft;
                                }
                                if tb > 0 {
                                    st.logs.push(format!(
                                        "Total model size: {:.2} GB ({ft} files)",
                                        tb as f64 / 1_073_741_824.0
                                    ));
                                }
                                drop(st);
                                save_active_download(&ActiveDownloadRecord {
                                    repo_id: clean_repo.clone(),
                                    local_id: local_id.clone(),
                                    dest: dest.to_string_lossy().into_owned(),
                                    total_bytes: tb,
                                    files_total: ft,
                                    started_at: chrono::Utc::now()
                                        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                                });
                            }
                            continue;
                        }
                        if l.contains("MISSING_HUGGINGFACE_HUB") {
                            saw_missing_hf_hub = true;
                            continue;
                        }
                        let low = l.to_ascii_lowercase();
                        if low.contains("no module named 'huggingface_hub'")
                            || low.contains("no module named \"huggingface_hub\"")
                        {
                            saw_missing_hf_hub = true;
                        }
                        if low.contains("gatedrepo")
                            || low.contains("gated")
                            || low.contains("authorized list")
                            || low.contains("ask for access")
                            || low.contains("access to model")
                        {
                            saw_gated_err = true;
                        }
                        if low.contains("401")
                            || low.contains("unauthorized")
                            || low.contains("invalid credentials")
                            || low.contains("invalid token")
                            || low.contains("repository not found")
                        {
                            saw_auth_err = true;
                        } else if low.contains("403") {
                            if token.is_some() {
                                saw_gated_err = true;
                            } else {
                                saw_auth_err = true;
                            }
                        }
                        let cur_pct = dl_state()
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .progress_pct
                            .max(5);
                        log_dl("downloading", cur_pct, l);
                    }
                }
                let status = child.wait();
                DL_CHILD_PID.store(0, Ordering::SeqCst);
                monitor_stop.store(true, Ordering::Relaxed);
                let _ = monitor_handle.join();

                let was_cancelled = DL_CANCEL_REQUESTED.swap(false, Ordering::SeqCst);
                if was_cancelled {
                    clear_active_download();
                    return;
                }

                let (final_bytes, final_files) = measure_download_progress(&dest);
                let mut st = dl_state().lock().unwrap_or_else(|e| e.into_inner());
                st.running = false;
                st.done = true;
                st.speed_mb_s = 0.0;
                st.downloaded_bytes = final_bytes;
                st.files_done = final_files;
                if status.map(|s| s.success()).unwrap_or(false) {
                    clear_active_download();
                    st.ok = true;
                    st.stage = "complete".into();
                    st.progress_pct = 100;
                    st.eta_secs = Some(0);
                    if st.total_bytes < final_bytes {
                        st.total_bytes = final_bytes;
                    }
                    st.logs
                        .push(format!("Installed {local_id} in {}", dest.display()));
                    drop(st);
                    append_history(&local_id, "downloaded");
                } else {
                    clear_active_download();
                    st.ok = false;
                    st.stage = "error".into();
                    st.eta_secs = None;
                    let has_saved_tok = token.is_some();
                    let gated_with_token = saw_gated_err && has_saved_tok && !saw_auth_err;
                    st.needs_hf_token = !gated_with_token && (saw_auth_err || saw_gated_err);
                    st.error = Some(if gated_with_token {
                        format!(
                            "Gated repository — your Hugging Face token is already saved, but you must accept the license at https://huggingface.co/{clean_repo} first, then retry."
                        )
                    } else if saw_auth_err && has_saved_tok {
                        format!(
                            "Hugging Face rejected the saved token (401) for {clean_repo}. Update your Read token or check repo access, then retry."
                        )
                    } else if saw_auth_err || saw_gated_err {
                        "This model requires a Hugging Face Read Token (401/403 or gated repo). Add your token and retry.".into()
                    } else if saw_missing_hf_hub {
                        if py.to_string_lossy().contains(".venv") {
                            format!(
                                "Python package `huggingface_hub` is missing in {}. Run `{} -m pip install huggingface_hub` (or `pip install huggingface_hub`) and retry.",
                                py.display(),
                                py.display()
                            )
                        } else {
                            "Python package `huggingface_hub` is not installed. Run `pip install huggingface_hub` and retry.".into()
                        }
                    } else {
                        format!("Download failed for {clean_repo}. Check logs above.")
                    });
                }
            }
            Err(e) => {
                clear_active_download();
                let mut st = dl_state().lock().unwrap_or_else(|e| e.into_inner());
                st.running = false;
                st.done = true;
                st.ok = false;
                st.stage = "error".into();
                st.error = Some(format!(
                    "Failed to launch Python downloader ({}): {e}. Ensure Python 3 is installed and run `pip install huggingface_hub`.",
                    py.display()
                ));
            }
        }
    });

    Ok(download_job_snapshot())
}

pub fn delete_model(model_id: &str, delete_files: bool) -> Result<Value, String> {
    let id = model_id.trim();
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err("Invalid model_id".into());
    }
    let active = qwen4::active_model_id();
    if id == active {
        return Err(format!(
            "Cannot delete active model '{id}'. Switch to another model first."
        ));
    }

    let home = qwen4::discovery_home();
    let app_home = crate::config::app_home();
    let mut dirs = qwen4::omlx_model_dirs(&home);
    for extra in [
        home.join("models/omlx/models"),
        home.join("qwen4/models"),
        app_home.join("qwen4/models"),
    ] {
        if !dirs.contains(&extra) {
            dirs.push(extra);
        }
    }

    let mut removed_any = false;
    let mut freed_bytes: u64 = 0;
    for dir in dirs {
        let candidate = dir.join(id);
        let Ok(meta) = std::fs::symlink_metadata(&candidate) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            let target = std::fs::canonicalize(&candidate).ok();
            let _ = std::fs::remove_file(&candidate);
            removed_any = true;
            if delete_files {
                if let Some(real) = target.filter(|t| t.is_dir() && looks_like_model_dir(t)) {
                    freed_bytes = freed_bytes.saturating_add(dir_size_bytes(&real, 0));
                    let _ = std::fs::remove_dir_all(&real);
                }
            }
        } else if meta.is_dir() && looks_like_model_dir(&candidate) {
            freed_bytes = freed_bytes.saturating_add(dir_size_bytes(&candidate, 0));
            std::fs::remove_dir_all(&candidate)
                .map_err(|e| format!("deleting {}: {e}", candidate.display()))?;
            removed_any = true;
        }
    }

    if !removed_any {
        return Err(format!("Model '{id}' not found in local model folders."));
    }

    let freed_gb = ((freed_bytes as f64 / 1_073_741_824.0) * 10.0).round() / 10.0;
    append_history(id, "deleted");
    Ok(json!({
        "deleted": id,
        "freed_gb": freed_gb,
        "say": if freed_gb > 0.0 {
            format!("Deleted {id} (freed {freed_gb:.1} GB).")
        } else {
            format!("Unlinked {id} from local models.")
        }
    }))
}

#[derive(Default)]
struct RawAcc {
    total_turns: u64,
    success_turns: u64,
    failed_turns: u64,
    oom_aborts: u64,
    throttled_events: u64,
    total_out: u64,
    total_sec: f64,
    peak_tps: f64,
    max_ctx: u64,
    hit_sum: f64,
    hit_cnt: u64,
    last_used: String,
}

fn parse_u64_key(line: &str, key: &str) -> Option<u64> {
    let idx = line.find(key)? + key.len();
    let d: String = line[idx..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    d.parse().ok()
}

pub fn parse_omlx_logs_to_stats(
    logs: &[&str],
    installed_ids: &HashSet<String>,
    active_id: &str,
) -> Vec<ModelStats> {
    let mut accs: BTreeMap<String, RawAcc> = BTreeMap::new();
    let mut last_model = active_id.to_string();
    let mut pending_cached: u64 = 0;
    let mut pending_total: u64 = 0;

    for text in logs {
        for line in text.lines() {
            let ts =
                if line.len() >= 19 && line.as_bytes()[4] == b'-' && line.as_bytes()[10] == b' ' {
                    &line[..19]
                } else {
                    ""
                };

            if line.contains("Prefix cache restore for ") {
                let c = parse_u64_key(line, "cached=").unwrap_or(0);
                let s = parse_u64_key(line, "suffix=").unwrap_or(0);
                pending_cached = c;
                pending_total = c.saturating_add(s);
                continue;
            }

            if line.contains("Prefill throttled for ") || line.contains("adaptive_prefill_throttle")
            {
                if !last_model.is_empty() {
                    accs.entry(last_model.clone()).or_default().throttled_events += 1;
                }
                continue;
            }

            if line.contains("Aborted ") && line.contains("memory pressure") {
                if !last_model.is_empty() {
                    accs.entry(last_model.clone()).or_default().oom_aborts += 1;
                }
                continue;
            }

            // Look for: `Anthropic message: model=<M>, <OUT> tokens in <SEC>s (<TPS> tok/s)`
            // or `Chat completion: model=<M>, <OUT> tokens in <SEC>s (<TPS> tok/s)`
            if let Some(m_idx) = line.find("model=") {
                if line.contains("Anthropic message:") || line.contains("Chat completion:") {
                    let rest = &line[m_idx + 6..];
                    let Some(comma) = rest.find(',') else {
                        continue;
                    };
                    let model = rest[..comma].trim().to_string();
                    if model.is_empty() {
                        continue;
                    }
                    last_model = model.clone();
                    let after = &rest[comma + 1..];
                    let out_toks = after
                        .trim_start()
                        .chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect::<String>()
                        .parse::<u64>()
                        .unwrap_or(0);
                    let sec = after
                        .find(" tokens in ")
                        .and_then(|i| {
                            let s: String = after[i + 11..]
                                .chars()
                                .take_while(|c| c.is_ascii_digit() || *c == '.')
                                .collect();
                            s.parse::<f64>().ok()
                        })
                        .unwrap_or(0.0);
                    let tps = after
                        .find(" tok/s)")
                        .and_then(|i| {
                            let before = &after[..i];
                            let open = before.rfind('(')?;
                            before[open + 1..].trim().parse::<f64>().ok()
                        })
                        .unwrap_or(0.0);

                    let a = accs.entry(model).or_default();
                    a.total_turns += 1;
                    if out_toks > 0 {
                        a.success_turns += 1;
                        a.total_out += out_toks;
                        a.total_sec += sec;
                        if tps > a.peak_tps {
                            a.peak_tps = tps;
                        }
                    } else {
                        a.failed_turns += 1;
                    }
                    if pending_total > 0 {
                        if pending_total > a.max_ctx {
                            a.max_ctx = pending_total;
                        }
                        a.hit_sum += 100.0 * (pending_cached as f64 / pending_total as f64);
                        a.hit_cnt += 1;
                    }
                    if !ts.is_empty() && ts > a.last_used.as_str() {
                        a.last_used = ts.to_string();
                    }
                    pending_cached = 0;
                    pending_total = 0;
                }
            }
        }
    }

    let mut out: Vec<ModelStats> = accs
        .into_iter()
        .map(|(model_id, a)| {
            let success_rate = if a.total_turns > 0 {
                ((a.success_turns as f64 / a.total_turns as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            let avg_tps = if a.total_sec > 0.0 {
                ((a.total_out as f64 / a.total_sec) * 10.0).round() / 10.0
            } else {
                0.0
            };
            let avg_hit = if a.hit_cnt > 0 {
                ((a.hit_sum / a.hit_cnt as f64) * 10.0).round() / 10.0
            } else {
                0.0
            };
            ModelStats {
                installed: installed_ids.contains(&model_id),
                active: model_id == active_id,
                model_id,
                total_turns: a.total_turns,
                success_turns: a.success_turns,
                failed_turns: a.failed_turns,
                oom_aborts: a.oom_aborts,
                throttled_events: a.throttled_events,
                success_rate_pct: success_rate,
                avg_tok_per_sec: avg_tps,
                peak_tok_per_sec: (a.peak_tps * 10.0).round() / 10.0,
                total_output_tokens: a.total_out,
                total_gpu_minutes: ((a.total_sec / 60.0) * 10.0).round() / 10.0,
                max_context_tokens: a.max_ctx,
                avg_cache_hit_pct: avg_hit,
                last_used: a.last_used,
            }
        })
        .collect();

    out.sort_by(|a, b| {
        b.last_used
            .cmp(&a.last_used)
            .then(b.total_turns.cmp(&a.total_turns))
    });
    out
}

pub fn compute_model_stats(installed_ids: &HashSet<String>, active_id: &str) -> Vec<ModelStats> {
    let home = qwen4::discovery_home();
    let app_home = crate::config::app_home();

    let mut files: Vec<PathBuf> = vec![];
    // Older ~/.omlx/logs/server.log.* first, then live ~/.godterm/qwen4/omlx_server.log
    let omlx_log_dir = home.join(".omlx/logs");
    if let Ok(rd) = std::fs::read_dir(&omlx_log_dir) {
        let mut hist: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("server.log."))
            })
            .collect();
        hist.sort();
        files.extend(hist);
    }
    let live_log = app_home.join("qwen4/omlx_server.log");
    if live_log.is_file() {
        files.push(live_log);
    } else {
        let fallback = omlx_log_dir.join("server.log");
        if fallback.is_file() {
            files.push(fallback);
        }
    }

    let mut texts: Vec<String> = Vec::with_capacity(files.len());
    for p in files {
        // Cap per-file read at 8 MB tail so status stays instant even after weeks of logging
        if let Ok(meta) = std::fs::metadata(&p) {
            if meta.len() > 8 * 1024 * 1024 {
                use std::io::{Read, Seek, SeekFrom};
                if let Ok(mut f) = std::fs::File::open(&p) {
                    let _ = f.seek(SeekFrom::End(-(8 * 1024 * 1024)));
                    let mut buf = Vec::new();
                    if f.read_to_end(&mut buf).is_ok() {
                        texts.push(String::from_utf8_lossy(&buf).into_owned());
                    }
                }
            } else if let Ok(t) = std::fs::read_to_string(&p) {
                texts.push(t);
            }
        }
    }
    let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
    parse_omlx_logs_to_stats(&refs, installed_ids, active_id)
}

pub fn status_json() -> Value {
    maybe_resume_interrupted_download();
    let platform = qwen4::current_platform();
    let apple_silicon = qwen4::is_apple_silicon();
    let ram_gb = qwen4::detect_ram_gb(platform);
    let active_model = qwen4::active_model_id();
    let (omlx_running, installed) = list_installed_models();
    let installed_ids: HashSet<String> = installed.iter().map(|m| m.id.clone()).collect();
    let curated = curated_catalog(ram_gb, &installed_ids);
    let stats = compute_model_stats(&installed_ids, &active_model);
    let history = load_history();
    let tok = resolve_hf_token(None);

    json!({
        "platform": platform,
        "apple_silicon": apple_silicon,
        "default_mlx_only": apple_silicon,
        "active_model": active_model,
        "ram_gb": ram_gb,
        "omlx_running": omlx_running,
        "hf_token_configured": tok.is_some(),
        "hf_token_masked": tok.as_deref().map(mask_token),
        "installed": installed,
        "curated": curated,
        "stats": stats,
        "history": history,
        "download_job": download_job_snapshot(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multi_model_stats_and_success_rates() {
        let log = concat!(
            "2026-12-06 10:22:06,283 - omlx.scheduler - INFO - Prefix cache restore for r1: source=paged cached=100000 suffix=500 blocks=12\n",
            "2026-12-06 10:22:14,484 - omlx.server - INFO - Anthropic message: model=Qwen4-35B-A3B-oQ6e-mtp, 400 tokens in 10.00s (40.0 tok/s)\n",
            "2026-12-06 10:27:30,905 - omlx.engine_core - WARNING - Aborted 1 requests due to memory pressure\n",
            "2026-12-06 10:27:30,909 - omlx.server - INFO - Anthropic message: model=Qwen4-35B-A3B-oQ6e-mtp, 0 tokens in 299.06s (0.0 tok/s)\n",
            "2026-12-06 11:00:01,100 - omlx.scheduler - INFO - Prefix cache restore for r2: source=paged cached=50000 suffix=200 blocks=6\n",
            "2026-12-06 11:00:05,100 - omlx.server - INFO - Anthropic message: model=Qwen3.8-Flash-Next-oQ4e-mtp, 200 tokens in 4.00s (50.0 tok/s)\n"
        );
        let mut inst = HashSet::new();
        inst.insert("Qwen4-35B-A3B-oQ6e-mtp".to_string());
        let stats = parse_omlx_logs_to_stats(&[log], &inst, "Qwen4-35B-A3B-oQ6e-mtp");
        assert_eq!(stats.len(), 2);
        // Sorted by last_used desc -> Qwen3.8 first
        assert_eq!(stats[0].model_id, "Qwen3.8-Flash-Next-oQ4e-mtp");
        assert_eq!(stats[0].success_rate_pct, 100.0);
        assert_eq!(stats[0].avg_tok_per_sec, 50.0);

        let q4 = stats
            .iter()
            .find(|s| s.model_id == "Qwen4-35B-A3B-oQ6e-mtp")
            .unwrap();
        assert_eq!(q4.total_turns, 2);
        assert_eq!(q4.success_turns, 1);
        assert_eq!(q4.failed_turns, 1);
        assert_eq!(q4.oom_aborts, 1);
        assert_eq!(q4.success_rate_pct, 50.0);
        assert_eq!(q4.avg_tok_per_sec, 40.0);
        assert_eq!(q4.max_context_tokens, 100500);
        assert!(q4.installed);
        assert!(q4.active);
    }

    #[test]
    fn parses_hf_search_payload_and_ram_fit() {
        let payload = vec![json!({
            "id": "dsif2012/Qwen4-35B-A3B-Uncensored-oQ4e-mtp",
            "downloads": 9191,
            "likes": 19,
            "trendingScore": 35.0,
            "gated": false,
            "pipeline_tag": "image-text-to-text"
        })];
        let items = parse_hf_search_items(&payload, 128, &HashSet::new());
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].local_id, "Qwen4-35B-A3B-Uncensored-oQ4e-mtp");
        assert_eq!(items[0].quant, "oQ4e");
        assert_eq!(items[0].ram_fit, "great");
        assert_eq!(
            items[0].hf_url,
            "https://huggingface.co/dsif2012/Qwen4-35B-A3B-Uncensored-oQ4e-mtp"
        );
        assert_eq!(mask_token("hf_1234567890abcdef"), "hf_12…def");
    }

    #[test]
    fn validates_repo_ids_safely() {
        assert!(validate_repo_id("mlx-community/Qwen4-35B-A3B-oQ4e-mtp").is_ok());
        assert!(
            validate_repo_id("https://huggingface.co/mlx-community/Qwen4-35B-A3B-oQ4e-mtp").is_ok()
        );
        assert!(validate_repo_id("../etc/passwd").is_err());
        assert!(validate_repo_id("single-part").is_err());
    }

    #[test]
    fn curated_catalog_for_linux_windows_and_apple_silicon() {
        let empty = HashSet::new();

        let mac = curated_catalog_for("macos", true, 128, &empty);
        assert_eq!(mac.len(), 10);
        assert!(mac
            .iter()
            .any(|m| m.repo_id == "mlx-community/Qwen4-35B-A3B-oQ6e-mtp"));

        for (plat, apple_si) in [("linux", false), ("windows", false), ("macos", false)] {
            let cat = curated_catalog_for(plat, apple_si, 64, &empty);
            let repos: Vec<&str> = cat.iter().map(|m| m.repo_id.as_str()).collect();
            assert!(
                repos.contains(&"unsloth/Qwen4-35B-A3B-GGUF"),
                "{plat} missing unsloth/Qwen4-35B-A3B-GGUF"
            );
            assert!(
                repos.contains(&"Qwen/Qwen4-35B-A3B"),
                "{plat} missing Qwen/Qwen4-35B-A3B"
            );
            assert!(
                repos.contains(&"HauhauCS/Qwen4-35B-A3B-Uncensored-Aggressive"),
                "{plat} missing HauhauCS/Qwen4-35B-A3B-Uncensored-Aggressive"
            );
            assert!(repos.contains(&"unsloth/Qwen3.8-27B-GGUF"));
            assert!(repos.contains(&"unsloth/gemma-4-E4B-it-GGUF"));
            assert!(repos.contains(&"Qwen/Qwen3-Coder-30B-A3B-Instruct"));
            // Should not offer Apple-Silicon-only MLX repos on Linux/Windows
            assert!(!repos.iter().any(|r| r.contains("mlx-community/")));
        }
    }

    #[test]
    fn looks_like_model_dir_recognizes_gguf_and_nested_gguf() {
        let base = std::env::temp_dir().join(format!(
            "godterm-lm-gguf-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let flat = base.join("Qwen4-35B-A3B-GGUF");
        std::fs::create_dir_all(&flat).unwrap();
        std::fs::write(flat.join("Qwen4-35B-A3B-Q4_K_M.gguf"), b"GGUF").unwrap();
        assert!(looks_like_model_dir(&flat));

        let nested = base.join("Nested-GGUF");
        std::fs::create_dir_all(nested.join("Q4_K_M")).unwrap();
        std::fs::write(nested.join("Q4_K_M/model.GGUF"), b"GGUF").unwrap();
        assert!(looks_like_model_dir(&nested));

        let empty = base.join("Empty");
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::write(empty.join("README.md"), b"hi").unwrap();
        assert!(!looks_like_model_dir(&empty));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn select_active_model_regenerates_platform_scripts() {
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let h = std::env::temp_dir().join(format!(
            "godterm-lm-sel-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(&h).unwrap();
        crate::config::testing::set_home(&h);

        let res = select_active_model("HauhauCS/Qwen4-35B-A3B-Uncensored-Aggressive").unwrap();
        assert_eq!(
            res["active_model"],
            "HauhauCS/Qwen4-35B-A3B-Uncensored-Aggressive"
        );
        let lin = std::fs::read_to_string(qwen4::qwen_root().join("start-linux.sh")).unwrap();
        let win = std::fs::read_to_string(qwen4::qwen_root().join("start-windows.ps1")).unwrap();
        assert!(lin.contains("HauhauCS/Qwen4-35B-A3B-Uncensored-Aggressive"));
        assert!(win.contains("HauhauCS/Qwen4-35B-A3B-Uncensored-Aggressive"));

        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn set_hf_token_clears_stale_auth_error_and_rejects_whitespace() {
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let h = std::env::temp_dir().join(format!(
            "godterm-lm-tok-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(&h).unwrap();
        crate::config::testing::set_home(&h);

        assert!(set_hf_token("hf_bad token with spaces").is_err());

        {
            let mut st = dl_state().lock().unwrap_or_else(|e| e.into_inner());
            st.running = false;
            st.done = true;
            st.ok = false;
            st.needs_hf_token = true;
            st.error = Some("401 Unauthorized".into());
            st.stage = "failed".into();
        }

        let res = set_hf_token("hf_testvalid123456").unwrap();
        assert_eq!(res["hf_token_configured"], true);
        let snap = download_job_snapshot();
        assert!(!snap.needs_hf_token);
        assert!(snap.error.is_none());
        assert!(!snap.done);

        let cleared = set_hf_token("").unwrap();
        assert_eq!(cleared["hf_token_configured"], false);

        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn measures_download_progress_and_cancel_clears_active_record() {
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let h = std::env::temp_dir().join(format!(
            "godterm-lm-dl-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&h);
        let dest = h.join("models/Test-Model");
        std::fs::create_dir_all(dest.join(".cache/huggingface/download")).unwrap();
        std::fs::write(dest.join("config.json"), vec![b'a'; 100]).unwrap();
        std::fs::write(
            dest.join(".cache/huggingface/download/shard.incomplete"),
            vec![b'b'; 500],
        )
        .unwrap();
        std::fs::write(
            dest.join(".cache/huggingface/download/shard.metadata"),
            vec![b'c'; 999],
        )
        .unwrap();
        crate::config::testing::set_home(&h);

        let (bytes, files) = measure_download_progress(&dest);
        assert_eq!(bytes, 600);
        assert_eq!(files, 1);

        save_active_download(&ActiveDownloadRecord {
            repo_id: "owner/Test-Model".into(),
            local_id: "Test-Model".into(),
            dest: dest.to_string_lossy().into_owned(),
            total_bytes: 1000,
            files_total: 2,
            started_at: "2026-12-07T00:00:00Z".into(),
        });
        assert!(load_active_download().is_some());

        let res = cancel_download(false).unwrap();
        assert_eq!(res["cancelled"], true);
        assert!(load_active_download().is_none());
        assert!(dest.is_dir(), "partial files kept by default for resume");
        let snap = download_job_snapshot();
        assert!(snap.cancelled);
        assert!(!snap.running);

        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn select_active_model_updates_prefs_and_returns_reload_hint() {
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let h = std::env::temp_dir().join(format!(
            "godterm-lm-sel-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&h);
        std::fs::create_dir_all(&h).unwrap();
        crate::config::testing::set_home(&h);

        let res = select_active_model("Qwen4-35B-A3B-Uncensored-oQ4e-mtp").unwrap();
        assert_eq!(res["active_model"], "Qwen4-35B-A3B-Uncensored-oQ4e-mtp");
        assert!(res
            .get("needs_server_reload")
            .and_then(Value::as_bool)
            .is_some());
        assert_eq!(
            qwen4::load_prefs().model.as_deref(),
            Some("Qwen4-35B-A3B-Uncensored-oQ4e-mtp")
        );

        let _ = std::fs::remove_dir_all(&h);
    }
}
