use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

pub const DEFAULT_HOST: &str = "127.0.0.1";
pub const DEFAULT_PORT: u16 = 8092;
pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:8092";
pub const DEFAULT_MODEL_ID: &str = "Qwen4-35B-A3B-oQ6e-mtp";
pub const DEFAULT_HF_REPO: &str = "mlx-community/Qwen4-35B-A3B-oQ6e-mtp";
pub const DEFAULT_LINUX_MODEL_ID: &str = "Qwen/Qwen4-35B-A3B";
pub const LOOP_ADAPTER_HF_REPO: &str = "sliderforthewin/Looped-Qwen4-35B-A3B";

fn default_loop_depth() -> u8 {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum QwenHarness {
    #[default]
    Claude,
    OpenCode,
    QwenCode,
}

impl QwenHarness {
    pub const ALL: &'static [QwenHarness] = &[
        QwenHarness::Claude,
        QwenHarness::OpenCode,
        QwenHarness::QwenCode,
    ];

    pub fn of(s: &str) -> QwenHarness {
        match s.trim().to_ascii_lowercase().as_str() {
            "opencode" | "open_code" | "open-code" => QwenHarness::OpenCode,
            "qwen_code" | "qwen-code" | "qwencode" | "qwen" | "qoder" => QwenHarness::QwenCode,
            _ => QwenHarness::Claude,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            QwenHarness::Claude => "claude",
            QwenHarness::OpenCode => "opencode",
            QwenHarness::QwenCode => "qwen_code",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            QwenHarness::Claude => "Claude Code",
            QwenHarness::OpenCode => "OpenCode",
            QwenHarness::QwenCode => "Qwen Code",
        }
    }

    pub fn pill(self) -> &'static str {
        match self {
            QwenHarness::Claude => "Claude",
            QwenHarness::OpenCode => "OpenCode",
            QwenHarness::QwenCode => "Qwen",
        }
    }

    pub fn account_name(self) -> &'static str {
        match self {
            QwenHarness::Claude => "qwen-local",
            QwenHarness::OpenCode => "qwen-opencode",
            QwenHarness::QwenCode => "qwen-code",
        }
    }

    pub fn account_label(self) -> &'static str {
        match self {
            QwenHarness::Claude => "Qwen4 Local",
            QwenHarness::OpenCode => "Qwen4 OpenCode",
            QwenHarness::QwenCode => "Qwen4 Qwen Code",
        }
    }

    pub fn install_cmd(self, platform: &str) -> &'static str {
        match (self, platform) {
            (QwenHarness::Claude, "windows") => "irm https://claude.ai/install.ps1 | iex",
            (QwenHarness::Claude, _) => "curl -fsSL https://claude.ai/install.sh | bash",
            (QwenHarness::OpenCode, "macos") => "brew install anomalyco/tap/opencode",
            (QwenHarness::OpenCode, _) => "npm install -g opencode-ai",
            (QwenHarness::QwenCode, _) => "npm install -g @qwen-code/qwen-code",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct QwenPrefs {
    pub harness: QwenHarness,
    pub model: Option<String>,
    pub base_url: Option<String>,
    #[serde(default = "default_loop_depth")]
    pub loop_depth: u8,
    #[serde(default)]
    pub loop_cd_omega: f32,
    #[serde(default)]
    pub pending_restart: bool,
    /// `None` = Auto (RAM-based recommendation), `Some(0)` = Off, `Some(10..=95)` = custom pct.
    #[serde(default)]
    pub auto_compact_pct: Option<u8>,
    /// Optional Hugging Face read token (`hf_...`) stored privately (0600) for gated downloads & higher API limits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hf_token: Option<String>,
}

impl Default for QwenPrefs {
    fn default() -> Self {
        QwenPrefs {
            harness: QwenHarness::Claude,
            model: None,
            base_url: None,
            loop_depth: 1,
            loop_cd_omega: 0.0,
            pending_restart: false,
            auto_compact_pct: None,
            hf_token: None,
        }
    }
}

pub fn qwen_root() -> PathBuf {
    crate::config::app_home().join("qwen4")
}

pub fn prefs_path() -> PathBuf {
    qwen_root().join("prefs.json")
}

pub fn load_prefs() -> QwenPrefs {
    std::fs::read_to_string(prefs_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_prefs(p: &QwenPrefs) -> anyhow::Result<()> {
    let dir = qwen_root();
    std::fs::create_dir_all(&dir)?;
    crate::config::write_private(&prefs_path(), serde_json::to_string_pretty(p)?)?;
    Ok(())
}

/// Resolve the user home directory for inspecting ~/.omlx and ~/qwen4.
/// In normal GodTerm runs this is `crate::config::home_dir()`.
/// When running inside a GodTerm account sandbox (`.../accounts/<slot>`),
/// falls back to the real user home ONLY for read-only discovery outside tests.
pub fn discovery_home() -> PathBuf {
    let h = crate::config::home_dir();
    #[cfg(all(not(test), target_os = "macos"))]
    {
        if h.to_string_lossy().contains("/.godterm/accounts/") {
            if let Some(real) = real_macos_home() {
                if !h.join(".omlx").exists() && real.join(".omlx").exists() {
                    return real;
                }
                if !h.join("qwen4").exists() && real.join("qwen4").exists() {
                    return real;
                }
            }
        }
    }
    h
}

#[cfg(all(not(test), target_os = "macos"))]
fn real_macos_home() -> Option<PathBuf> {
    let user = std::env::var("USER")
        .ok()
        .filter(|u| !u.is_empty())
        .or_else(|| {
            let out = Command::new("id").arg("-un").output().ok()?;
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            (!s.is_empty()).then_some(s)
        })?;
    let out = Command::new("dscl")
        .args([".", "-read", &format!("/Users/{user}"), "NFSHomeDirectory"])
        .output()
        .ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    let path = txt.split_whitespace().nth(1)?.trim();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

#[derive(Debug, Clone, Serialize)]
pub struct BinStatus {
    pub installed: bool,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HarnessStatus {
    pub id: String,
    pub name: String,
    pub pill: String,
    pub installed: bool,
    pub path: Option<String>,
    pub default: bool,
    pub install_cmd: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RuntimeStatus {
    pub name: String,
    pub installed: bool,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelStatus {
    pub id: String,
    pub installed: bool,
    pub path: Option<String>,
    pub size_gb: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerStatus {
    pub url: String,
    pub running: bool,
    pub models: Vec<String>,
    pub has_qwen4: bool,
    pub active_model: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetupStep {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SetupJobSnapshot {
    pub running: bool,
    pub done: bool,
    pub ok: bool,
    pub stage: String,
    pub progress_pct: u8,
    pub error: Option<String>,
    pub harness: String,
    pub logs: Vec<String>,
}

impl Default for SetupJobSnapshot {
    fn default() -> Self {
        SetupJobSnapshot {
            running: false,
            done: false,
            ok: false,
            stage: "idle".into(),
            progress_pct: 0,
            error: None,
            harness: QwenHarness::Claude.id().into(),
            logs: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QwenOptionsStatus {
    pub loop_depth: u8,
    pub active_loop_depth: u8,
    pub loop_cd_omega: f32,
    pub loop_adapter_installed: bool,
    pub loop_patch_installed: bool,
    pub loop_adapter_dir: String,
    pub mtp_enabled: bool,
    pub turboquant_kv_enabled: bool,
    pub ple_ssd_offload: bool,
    pub activation_fp16_enabled: bool,
    pub a8_prefill_enabled: bool,
    pub burst_decode_mode: String,
    pub memory_guard_tier: String,
    pub auto_compact_mode: String, // "auto" | "off" | "custom"
    pub auto_compact_pct: u8,
    pub recommended_auto_compact_pct: u8,
    pub recommended_auto_compact_reason: String,
    pub restart_needed: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Qwen4Status {
    pub platform: String,
    pub arch: String,
    pub apple_silicon: bool,
    pub ram_gb: u64,
    pub gpu: String,
    pub claude_cli: BinStatus,
    pub harnesses: BTreeMap<String, HarnessStatus>,
    pub selected_harness: String,
    pub runtime: RuntimeStatus,
    pub model: ModelStatus,
    pub server: ServerStatus,
    pub options: QwenOptionsStatus,
    pub ready: bool,
    pub ready_by_harness: BTreeMap<String, bool>,
    pub can_start: bool,
    pub server_can_start: bool,
    pub recommended_ple_offload: bool,
    pub install_supported: bool,
    pub setup_steps: Vec<SetupStep>,
    pub scripts: BTreeMap<String, String>,
    pub setup_job: SetupJobSnapshot,
}

fn setup_state() -> &'static Mutex<SetupJobSnapshot> {
    static STATE: OnceLock<Mutex<SetupJobSnapshot>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(SetupJobSnapshot::default()))
}

pub fn setup_job_snapshot() -> SetupJobSnapshot {
    setup_state()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn log_setup(stage: &str, pct: u8, line: impl Into<String>) {
    let line = line.into();
    crate::log::info(&format!("qwen4 setup [{stage}]: {line}"));
    let mut st = setup_state().lock().unwrap_or_else(|e| e.into_inner());
    st.stage = stage.to_string();
    st.progress_pct = pct;
    st.logs.push(line);
    if st.logs.len() > 200 {
        let drop_n = st.logs.len() - 200;
        st.logs.drain(..drop_n);
    }
}

pub fn current_platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(windows) {
        "windows"
    } else {
        "linux"
    }
}

pub fn is_apple_silicon() -> bool {
    current_platform() == "macos" && std::env::consts::ARCH == "aarch64"
}

pub(crate) fn hide_console_window(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn omlx_settings_path(home: &Path) -> PathBuf {
    home.join(".omlx").join("settings.json")
}

pub fn omlx_model_settings_path(home: &Path) -> PathBuf {
    home.join(".omlx").join("model_settings.json")
}

pub fn resolve_base_url_for(home: &Path) -> String {
    if let Ok(u) = std::env::var("GODTERM_QWEN_BASE_URL") {
        let u = u.trim().trim_end_matches('/');
        if !u.is_empty() {
            return u.to_string();
        }
    }
    if let Some(u) = load_prefs().base_url {
        let u = u.trim().trim_end_matches('/');
        if !u.is_empty() {
            return u.to_string();
        }
    }
    if let Ok(text) = std::fs::read_to_string(omlx_settings_path(home)) {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            let host = v
                .pointer("/server/host")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(DEFAULT_HOST);
            let port = v
                .pointer("/server/port")
                .and_then(Value::as_u64)
                .filter(|&p| p > 0 && p <= 65535)
                .unwrap_or(DEFAULT_PORT as u64);
            let host = if host == "0.0.0.0" {
                DEFAULT_HOST
            } else {
                host
            };
            return format!("http://{host}:{port}");
        }
    }
    DEFAULT_BASE_URL.to_string()
}

pub fn base_url() -> String {
    resolve_base_url_for(&discovery_home())
}

pub fn omlx_model_dirs(home: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![];
    if let Ok(text) = std::fs::read_to_string(omlx_settings_path(home)) {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            if let Some(arr) = v.pointer("/model/model_dirs").and_then(Value::as_array) {
                for item in arr {
                    if let Some(s) = item.as_str().filter(|s| !s.trim().is_empty()) {
                        let p = PathBuf::from(s);
                        if !dirs.contains(&p) {
                            dirs.push(p);
                        }
                    }
                }
            }
            if let Some(s) = v
                .pointer("/model/model_dir")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
            {
                let p = PathBuf::from(s);
                if !dirs.contains(&p) {
                    dirs.push(p);
                }
            }
        }
    }
    dirs
}

fn find_bin(candidates: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    for c in candidates {
        if c.is_file() {
            return Some(c.clone());
        }
    }
    for n in names {
        if let Some(p) = crate::deps::which(n) {
            return Some(p);
        }
        if cfg!(windows) {
            if let Some(p) = crate::deps::which(&format!("{n}.cmd")) {
                return Some(p);
            }
        }
    }
    None
}

pub fn find_cli_bin(h: QwenHarness, cfg: &crate::config::Config, home: &Path) -> Option<PathBuf> {
    let mut cands = vec![];
    match h {
        QwenHarness::Claude => {
            let configured = cfg.claude_bin();
            if let Some(p) = crate::deps::which(&configured) {
                return Some(p);
            }
            cands.push(home.join(".local/bin/claude"));
            if cfg!(windows) {
                cands.push(home.join(".local/bin/claude.exe"));
                cands.push(home.join("AppData/Roaming/npm/claude.cmd"));
            }
            cands.push(PathBuf::from("/opt/homebrew/bin/claude"));
            cands.push(PathBuf::from("/usr/local/bin/claude"));
            cands.push(home.join(".npm-global/bin/claude"));
            find_bin(&cands, &["claude"])
        }
        QwenHarness::OpenCode => {
            let configured = cfg.harness_bin(crate::harness::Harness::OpenCode);
            if let Some(p) = crate::deps::which(&configured) {
                return Some(p);
            }
            cands.push(home.join(".local/bin/opencode"));
            if cfg!(windows) {
                cands.push(home.join(".local/bin/opencode.exe"));
                cands.push(home.join("AppData/Roaming/npm/opencode.cmd"));
            }
            cands.push(PathBuf::from("/opt/homebrew/bin/opencode"));
            cands.push(PathBuf::from("/usr/local/bin/opencode"));
            cands.push(home.join(".opencode/bin/opencode"));
            cands.push(home.join(".npm-global/bin/opencode"));
            find_bin(&cands, &["opencode"])
        }
        QwenHarness::QwenCode => {
            if let Some(ref custom) = cfg.qwen_bin {
                let expanded = crate::config::expand_tilde(custom);
                if let Some(p) = crate::deps::which(&expanded.to_string_lossy()) {
                    return Some(p);
                }
            }
            cands.push(home.join(".local/bin/qwen"));
            if cfg!(windows) {
                cands.push(home.join(".local/bin/qwen.exe"));
                cands.push(home.join("AppData/Roaming/npm/qwen.cmd"));
            }
            cands.push(PathBuf::from("/opt/homebrew/bin/qwen"));
            cands.push(PathBuf::from("/usr/local/bin/qwen"));
            cands.push(home.join(".npm-global/bin/qwen"));
            find_bin(&cands, &["qwen"])
        }
    }
}

pub fn detect_runtime(
    platform: &str,
    apple_silicon: bool,
    home: &Path,
    app_home: &Path,
) -> RuntimeStatus {
    if platform == "macos" && apple_silicon {
        let cands = [
            home.join("qwen4/.venv/bin/omlx"),
            app_home.join("qwen4/.venv/bin/omlx"),
            PathBuf::from("/opt/homebrew/bin/omlx"),
            PathBuf::from("/usr/local/bin/omlx"),
        ];
        let found = find_bin(&cands, &["omlx"]);
        return RuntimeStatus {
            name: "omlx".into(),
            installed: found.is_some(),
            path: found.map(|p| p.to_string_lossy().into_owned()),
        };
    }

    let venv_bin = if platform == "windows" {
        app_home.join("qwen4/.venv/Scripts")
    } else {
        app_home.join("qwen4/.venv/bin")
    };
    for name in ["vllm", "llama-server", "sglang", "ollama"] {
        let exe = if platform == "windows" {
            format!("{name}.exe")
        } else {
            name.to_string()
        };
        let cands = [venv_bin.join(&exe), home.join(".local/bin").join(&exe)];
        if let Some(p) = find_bin(&cands, &[name]) {
            return RuntimeStatus {
                name: name.into(),
                installed: true,
                path: Some(p.to_string_lossy().into_owned()),
            };
        }
    }
    RuntimeStatus {
        name: if platform == "macos" && apple_silicon {
            "omlx".into()
        } else {
            "vllm / llama-server / ollama".into()
        },
        installed: false,
        path: None,
    }
}

fn dir_has_weights(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let has_cfg = dir.join("config.json").is_file();
    let mut has_shards = false;
    let mut has_gguf = false;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            if n.ends_with(".gguf") {
                has_gguf = true;
                break;
            }
            if n.ends_with(".safetensors") || n.ends_with(".bin") {
                has_shards = true;
            }
            if e.path().is_dir() {
                if let Ok(sub) = std::fs::read_dir(e.path()) {
                    if sub.flatten().any(|se| {
                        se.file_name()
                            .to_string_lossy()
                            .to_ascii_lowercase()
                            .ends_with(".gguf")
                    }) {
                        has_gguf = true;
                        break;
                    }
                }
            }
        }
    }
    has_gguf || (has_cfg && has_shards)
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    for e in rd.flatten() {
        if let Ok(md) = std::fs::metadata(e.path()) {
            if md.is_file() {
                total = total.saturating_add(md.len());
            }
        }
    }
    total
}

pub fn detect_model(home: &Path, app_home: &Path) -> ModelStatus {
    let mut base_dirs: Vec<PathBuf> = omlx_model_dirs(home);
    for extra in [
        home.join("models/omlx/models"),
        home.join("qwen4/models"),
        app_home.join("qwen4/models"),
    ] {
        if !base_dirs.contains(&extra) {
            base_dirs.push(extra);
        }
    }

    for d in &base_dirs {
        let c = d.join(DEFAULT_MODEL_ID);
        if dir_has_weights(&c) {
            let resolved = std::fs::canonicalize(&c).unwrap_or_else(|_| c.clone());
            let bytes = dir_size_bytes(&resolved);
            let gb = ((bytes as f64 / 1_000_000_000.0) * 10.0).round() / 10.0;
            return ModelStatus {
                id: DEFAULT_MODEL_ID.into(),
                installed: true,
                path: Some(c.to_string_lossy().into_owned()),
                size_gb: (gb > 0.0).then_some(gb),
            };
        }
    }

    // Fallback for cross-OS GGUF / vLLM / custom models installed in standard local folders.
    let mut fallback: Option<(String, PathBuf)> = None;
    for d in &base_dirs {
        let Ok(rd) = std::fs::read_dir(d) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if name.starts_with('.') || !dir_has_weights(&p) {
                continue;
            }
            if name.to_ascii_lowercase().contains("qwen4") {
                fallback = Some((name, p));
                break;
            }
            if fallback.is_none() {
                fallback = Some((name, p));
            }
        }
        if fallback
            .as_ref()
            .is_some_and(|(n, _)| n.to_ascii_lowercase().contains("qwen4"))
        {
            break;
        }
    }
    if let Some((id, p)) = fallback {
        let resolved = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        let bytes = dir_size_bytes(&resolved);
        let gb = ((bytes as f64 / 1_000_000_000.0) * 10.0).round() / 10.0;
        return ModelStatus {
            id,
            installed: true,
            path: Some(p.to_string_lossy().into_owned()),
            size_gb: (gb > 0.0).then_some(gb),
        };
    }

    ModelStatus {
        id: if is_apple_silicon() {
            DEFAULT_MODEL_ID.into()
        } else {
            DEFAULT_LINUX_MODEL_ID.into()
        },
        installed: false,
        path: None,
        size_gb: None,
    }
}

pub fn probe_server(url: &str) -> ServerStatus {
    let base = url.trim_end_matches('/');
    let endpoint = format!("{base}/v1/models");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_millis(1500)))
        .timeout_connect(Some(Duration::from_millis(900)))
        .http_status_as_error(false)
        .build()
        .into();

    let mut models = vec![];
    let mut running = false;
    if let Ok(mut resp) = agent.get(&endpoint).call() {
        if resp.status().as_u16() == 200 {
            running = true;
            if let Ok(v) = resp.body_mut().read_json::<Value>() {
                if let Some(arr) = v.get("data").and_then(Value::as_array) {
                    for item in arr {
                        if let Some(id) = item.get("id").and_then(Value::as_str) {
                            if !id.is_empty() {
                                models.push(id.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    let has_qwen4 = models
        .iter()
        .any(|m| m.to_ascii_lowercase().contains("qwen4"));
    let pref_model = load_prefs().model.filter(|s| !s.trim().is_empty());
    let active_model = pref_model
        .as_ref()
        .and_then(|pm| models.iter().find(|m| *m == pm).cloned())
        .or_else(|| models.iter().find(|m| *m == DEFAULT_MODEL_ID).cloned())
        .or_else(|| {
            models
                .iter()
                .find(|m| m.to_ascii_lowercase().contains("qwen4"))
                .cloned()
        })
        .or(pref_model)
        .unwrap_or_else(|| DEFAULT_MODEL_ID.to_string());

    ServerStatus {
        url: base.to_string(),
        running,
        models,
        has_qwen4,
        active_model,
    }
}

pub fn active_model_id() -> String {
    if let Some(m) = load_prefs().model.filter(|s| !s.trim().is_empty()) {
        return m;
    }
    let st = probe_server(&base_url());
    st.active_model
}

pub fn detect_ram_gb(platform: &str) -> u64 {
    match platform {
        "macos" => Command::new("sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            .ok()
            .and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .trim()
                    .parse::<u64>()
                    .ok()
            })
            .map(|b| b / (1024 * 1024 * 1024))
            .unwrap_or(0),
        "linux" => std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|s| {
                s.lines().find_map(|l| {
                    let rest = l.strip_prefix("MemTotal:")?;
                    let kb: u64 = rest.split_whitespace().next()?.parse().ok()?;
                    Some(kb / (1024 * 1024))
                })
            })
            .unwrap_or(0),
        "windows" => {
            let mut cmd = Command::new("powershell");
            cmd.args([
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory",
            ]);
            hide_console_window(&mut cmd);
            cmd.output()
                .ok()
                .and_then(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .trim()
                        .parse::<u64>()
                        .ok()
                })
                .map(|b| b / (1024 * 1024 * 1024))
                .unwrap_or(0)
        }
        _ => 0,
    }
}

fn detect_gpu(platform: &str, apple_silicon: bool) -> String {
    if platform == "macos" && apple_silicon {
        if let Ok(out) = Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
        {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return s;
            }
        }
        return "Apple Silicon GPU".into();
    }
    if let Ok(out) = Command::new("nvidia-smi")
        .args(["--query-gpu=name,memory.total", "--format=csv,noheader"])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }
    if platform == "linux" {
        if let Ok(out) = Command::new("rocm-smi").arg("--showproductname").output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return "AMD ROCm GPU".into();
                }
            }
        }
    }
    "CPU / Unknown GPU".into()
}

pub fn build_setup_steps(
    platform: &str,
    apple_silicon: bool,
    ram_gb: u64,
    harness: QwenHarness,
    harness_ok: bool,
    runtime: &RuntimeStatus,
    model: &ModelStatus,
    server: &ServerStatus,
) -> Vec<SetupStep> {
    let cli_step = SetupStep {
        id: "cli".into(),
        title: format!("Install {} CLI", harness.label()),
        detail: if harness_ok {
            format!("{} is installed", harness.label())
        } else {
            harness.install_cmd(platform).into()
        },
        done: harness_ok,
    };

    if platform == "macos" && apple_silicon {
        let ple_note = if ram_gb > 0 && ram_gb < 64 {
            " (with SSD PLE offload enabled for <64 GB RAM)"
        } else {
            " (MTP speculative decoding enabled)"
        };
        vec![
            cli_step,
            SetupStep {
                id: "runtime".into(),
                title: "Install oMLX 0.8.5+ (arm64 Metal runtime)".into(),
                detail: if runtime.installed {
                    runtime
                        .path
                        .clone()
                        .unwrap_or_else(|| "omlx installed".into())
                } else {
                    "Create ~/.godterm/qwen4/.venv (arm64 Python 3.12) & install omlx, mlx>=0.32, xgrammar".into()
                },
                done: runtime.installed,
            },
            SetupStep {
                id: "model".into(),
                title: format!("Download {DEFAULT_MODEL_ID}"),
                detail: if model.installed {
                    format!(
                        "{} ({:.1} GB)",
                        model.path.as_deref().unwrap_or(DEFAULT_MODEL_ID),
                        model.size_gb.unwrap_or(48.7)
                    )
                } else {
                    format!("Download {DEFAULT_HF_REPO} (~48.7 GB) & configure ~/.omlx/model_settings.json{ple_note}")
                },
                done: model.installed,
            },
            SetupStep {
                id: "server".into(),
                title: format!("Start local server ({})", server.url),
                detail: if server.running && server.has_qwen4 {
                    format!("Running · {} loaded", server.active_model)
                } else if server.running {
                    "Server running, waiting for Qwen4 model".into()
                } else {
                    "Run detached `omlx serve` exposing Anthropic /v1/messages & OpenAI /v1/chat/completions".into()
                },
                done: server.running && server.has_qwen4,
            },
        ]
    } else if platform == "linux" {
        vec![
            cli_step,
            SetupStep {
                id: "runtime".into(),
                title: "Install local server (vLLM or llama-server)".into(),
                detail: if runtime.installed {
                    format!("{} ({})", runtime.name, runtime.path.as_deref().unwrap_or(""))
                } else {
                    "Install vLLM (`pip install vllm`) for CUDA/ROCm or `llama-server` (llama.cpp) for CPU/hybrid".into()
                },
                done: runtime.installed,
            },
            SetupStep {
                id: "script".into(),
                title: "Generate ~/.godterm/qwen4/start-linux.sh".into(),
                detail: format!("Serves {DEFAULT_LINUX_MODEL_ID} on 127.0.0.1:{DEFAULT_PORT} with Anthropic + OpenAI endpoints"),
                done: qwen_root().join("start-linux.sh").is_file(),
            },
            SetupStep {
                id: "server".into(),
                title: format!("Start local Qwen4 server ({})", server.url),
                detail: if server.running && server.has_qwen4 {
                    format!("Running · {}", server.active_model)
                } else {
                    "Run ~/.godterm/qwen4/start-linux.sh".into()
                },
                done: server.running && server.has_qwen4,
            },
        ]
    } else {
        vec![
            cli_step,
            SetupStep {
                id: "runtime".into(),
                title: "Install llama-server or WSL2 + vLLM (CUDA)".into(),
                detail: if runtime.installed {
                    format!(
                        "{} ({})",
                        runtime.name,
                        runtime.path.as_deref().unwrap_or("")
                    )
                } else {
                    "Install `llama-server` (winget/llama.cpp CUDA) or vLLM inside WSL2".into()
                },
                done: runtime.installed,
            },
            SetupStep {
                id: "script".into(),
                title: "Generate ~/.godterm/qwen4/start-windows.ps1".into(),
                detail: format!("Starts local Qwen4 server on 127.0.0.1:{DEFAULT_PORT}"),
                done: qwen_root().join("start-windows.ps1").is_file(),
            },
            SetupStep {
                id: "server".into(),
                title: format!("Start local Qwen4 server ({})", server.url),
                detail: if server.running && server.has_qwen4 {
                    format!("Running · {}", server.active_model)
                } else {
                    "Run ~/.godterm/qwen4/start-windows.ps1".into()
                },
                done: server.running && server.has_qwen4,
            },
        ]
    }
}

pub fn status(cfg: &crate::config::Config) -> Qwen4Status {
    let platform = current_platform();
    let arch = std::env::consts::ARCH;
    let apple_silicon = platform == "macos" && arch == "aarch64";
    let ram_gb = detect_ram_gb(platform);
    let gpu = detect_gpu(platform, apple_silicon);
    let home = discovery_home();
    let app_home = crate::config::app_home();
    let url = resolve_base_url_for(&home);
    let prefs = load_prefs();

    let mut harnesses = BTreeMap::new();
    for &h in QwenHarness::ALL {
        let p = find_cli_bin(h, cfg, &home);
        harnesses.insert(
            h.id().to_string(),
            HarnessStatus {
                id: h.id().into(),
                name: h.label().into(),
                pill: h.pill().into(),
                installed: p.is_some(),
                path: p.map(|x| x.to_string_lossy().into_owned()),
                default: h == QwenHarness::Claude,
                install_cmd: h.install_cmd(platform).into(),
            },
        );
    }

    let claude_h = harnesses.get("claude").cloned().unwrap();
    let claude_cli = BinStatus {
        installed: claude_h.installed,
        path: claude_h.path.clone(),
    };
    let runtime = detect_runtime(platform, apple_silicon, &home, &app_home);
    let model = detect_model(&home, &app_home);
    let server = probe_server(&url);

    let mut ready_by_harness = BTreeMap::new();
    for (k, hs) in &harnesses {
        ready_by_harness.insert(
            k.clone(),
            hs.installed && server.running && server.has_qwen4,
        );
    }
    let ready = claude_cli.installed && server.running && server.has_qwen4;
    let server_can_start = runtime.installed && model.installed && !server.running;
    let can_start = claude_cli.installed && server_can_start;
    let recommended_ple_offload = ram_gb > 0 && ram_gb < 64;
    let install_supported = apple_silicon || platform == "linux" || platform == "windows";

    let sel_ok = harnesses
        .get(prefs.harness.id())
        .is_some_and(|h| h.installed);
    let setup_steps = build_setup_steps(
        platform,
        apple_silicon,
        ram_gb,
        prefs.harness,
        sel_ok,
        &runtime,
        &model,
        &server,
    );

    let mut scripts = BTreeMap::new();
    scripts.insert(
        "linux".into(),
        app_home
            .join("qwen4/start-linux.sh")
            .to_string_lossy()
            .into_owned(),
    );
    scripts.insert(
        "windows".into(),
        app_home
            .join("qwen4/start-windows.ps1")
            .to_string_lossy()
            .into_owned(),
    );

    let options = read_options(&home, &app_home, ram_gb, &runtime, &server, &prefs);

    Qwen4Status {
        platform: platform.into(),
        arch: arch.into(),
        apple_silicon,
        ram_gb,
        gpu,
        claude_cli,
        harnesses,
        selected_harness: prefs.harness.id().into(),
        runtime,
        model,
        server,
        options,
        ready,
        ready_by_harness,
        can_start,
        server_can_start,
        recommended_ple_offload,
        install_supported,
        setup_steps,
        scripts,
        setup_job: setup_job_snapshot(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct OmlxLiveActivity {
    pub phase: String, // "prefilling" | "generating" | "idle"
    pub total_tokens: u64,
    pub cached_tokens: u64,
    pub suffix_tokens: u64,
    pub prefill_done: u64,
    pub prefill_target: u64,
    pub throttled: bool,
    pub throttle_chunk: Option<u64>,
    pub memory_pressure: String, // "ok" | "soft" | "hard" | "aborted"
    pub memory_gb: Option<f64>,
    pub last_tok_per_sec: Option<f64>,
    pub last_output_tokens: Option<u64>,
    pub summary: String,
}

fn parse_u64_after(line: &str, key: &str) -> Option<u64> {
    let idx = line.find(key)? + key.len();
    let digits: String = line[idx..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn parse_f64_after(line: &str, key: &str) -> Option<f64> {
    let idx = line.find(key)? + key.len();
    let num: String = line[idx..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    num.parse().ok()
}

fn fmt_k_tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{}k", (n + 500) / 1_000)
    } else {
        n.to_string()
    }
}

pub fn parse_omlx_log_activity(tail: &str) -> Option<OmlxLiveActivity> {
    if tail.trim().is_empty() {
        return None;
    }
    let mut act = OmlxLiveActivity {
        phase: "idle".to_string(),
        memory_pressure: "ok".to_string(),
        ..Default::default()
    };
    let mut saw_any = false;

    for line in tail.lines() {
        if let Some(gb) = parse_f64_after(line, "current=").filter(|_| line.contains("GB")) {
            act.memory_gb = Some((gb * 10.0).round() / 10.0);
        }
        if let Some(idx) = line.find("Memory pressure level:") {
            let tail_p = &line[idx..];
            if tail_p.contains("-> hard") {
                act.memory_pressure = "hard".to_string();
            } else if tail_p.contains("-> soft") {
                act.memory_pressure = "soft".to_string();
            } else if tail_p.contains("-> ok") {
                act.memory_pressure = "ok".to_string();
            }
        }
        if line.contains("Aborted ") && line.contains("due to memory pressure") {
            saw_any = true;
            act.memory_pressure = "aborted".to_string();
            act.throttled = true;
        }
        if line.contains("Prefix cache restore for ") {
            saw_any = true;
            let cached = parse_u64_after(line, "cached=").unwrap_or(0);
            let suffix = parse_u64_after(line, "suffix=").unwrap_or(0);
            act.cached_tokens = cached;
            act.suffix_tokens = suffix;
            act.total_tokens = cached.saturating_add(suffix);
            act.prefill_done = cached;
            act.prefill_target = act.total_tokens;
            act.throttled = false;
            act.throttle_chunk = None;
            act.phase = if suffix > 2048 {
                "prefilling".to_string()
            } else {
                "generating".to_string()
            };
        } else if line.contains("Reserved prefill capacity for ") {
            saw_any = true;
            if let Some(total) = parse_u64_after(line, "Reserved prefill capacity for ") {
                act.total_tokens = total;
                if act.prefill_target < total {
                    act.prefill_target = total;
                }
                if act.phase == "idle" {
                    act.phase = "prefilling".to_string();
                }
            }
        } else if line.contains("Prefill above max_bytes at ") {
            saw_any = true;
            act.throttled = true;
            if let Some(done_suffix) = parse_u64_after(line, "Prefill above max_bytes at ") {
                let progressed = act.cached_tokens.saturating_add(done_suffix);
                if progressed > act.prefill_done {
                    act.prefill_done = progressed.min(act.prefill_target.max(progressed));
                }
            }
            if act.phase == "idle" {
                act.phase = "prefilling".to_string();
            }
        } else if line.contains("Prefill interrupted at ") {
            saw_any = true;
            if let Some(idx) = line.find("Prefill interrupted at ") {
                let rest = &line[idx + "Prefill interrupted at ".len()..];
                let mut parts = rest.split('/');
                if let (Some(a), Some(b)) = (parts.next(), parts.next()) {
                    let done: u64 = a
                        .chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect::<String>()
                        .parse()
                        .unwrap_or(0);
                    let target: u64 = b
                        .chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect::<String>()
                        .parse()
                        .unwrap_or(0);
                    if target > 0 {
                        act.prefill_done = done.max(act.cached_tokens);
                        act.prefill_target = target.max(act.total_tokens);
                    }
                }
            }
            if line.contains("aborted") {
                act.phase = "idle".to_string();
                act.memory_pressure = "aborted".to_string();
            } else {
                act.phase = "prefilling".to_string();
            }
        } else if line.contains("adaptive_prefill_throttle")
            || line.contains("Prefill throttled for ")
            || line.contains("Prefill runs slower until usage drops")
        {
            saw_any = true;
            act.throttled = true;
            if let Some(ch) = parse_u64_after(line, " -> ") {
                if ch > 0 {
                    act.throttle_chunk = Some(ch);
                }
            }
            if act.phase == "idle" && act.total_tokens > 0 {
                act.phase = "prefilling".to_string();
            }
        } else if line.contains("Anthropic message:") || line.contains("Chat completion:") {
            saw_any = true;
            act.phase = "idle".to_string();
            act.throttled = false;
            act.throttle_chunk = None;
            if let Some(idx) = line.find(" tokens in ") {
                let before = &line[..idx];
                if let Some(tok_str) = before.rsplit([',', ' ']).find(|s| !s.is_empty()) {
                    if let Ok(toks) = tok_str.parse::<u64>() {
                        act.last_output_tokens = Some(toks);
                    }
                }
            }
            if let Some(idx) = line.find(" tok/s)") {
                let before = &line[..idx];
                if let Some(open) = before.rfind('(') {
                    if let Ok(tps) = before[open + 1..].trim().parse::<f64>() {
                        act.last_tok_per_sec = Some((tps * 10.0).round() / 10.0);
                    }
                }
            }
        }
    }

    if !saw_any {
        return None;
    }

    act.summary = match act.phase.as_str() {
        "prefilling" => {
            let total = act.prefill_target.max(act.total_tokens);
            let done = act.prefill_done.min(total);
            let throttle_tag = if act.throttled {
                if let Some(ch) = act.throttle_chunk {
                    format!(" · RAM throttled ({ch} tok/chunk)")
                } else {
                    " · RAM throttled".to_string()
                }
            } else {
                String::new()
            };
            if total > 0 && done > 0 && done < total {
                format!(
                    "Prefilling {} / {} tokens ({} left){}",
                    fmt_k_tokens(done),
                    fmt_k_tokens(total),
                    fmt_k_tokens(total.saturating_sub(done)),
                    throttle_tag
                )
            } else if total > 0 {
                format!("Prefilling {} tokens{}", fmt_k_tokens(total), throttle_tag)
            } else {
                format!("Prefilling prompt…{}", throttle_tag)
            }
        }
        "generating" => {
            let ctx = if act.total_tokens > 0 {
                format!(" · {} ctx", fmt_k_tokens(act.total_tokens))
            } else {
                String::new()
            };
            format!("Generating on local MLX{ctx}")
        }
        _ => {
            let mut parts: Vec<String> = vec![];
            if let Some(tps) = act.last_tok_per_sec {
                parts.push(format!("{tps:.1} tok/s"));
            }
            if act.total_tokens > 0 {
                parts.push(format!("{} ctx", fmt_k_tokens(act.total_tokens)));
            }
            parts.join(" · ")
        }
    };

    Some(act)
}

pub fn live_activity() -> Option<OmlxLiveActivity> {
    use std::io::{Read, Seek, SeekFrom};
    let app_home = crate::config::app_home();
    let log_path = app_home.join("qwen4/omlx_server.log");
    let mut f = std::fs::File::open(&log_path).ok()?;
    let len = f.metadata().ok()?.len();
    const WINDOW: u64 = 24 * 1024;
    if len > WINDOW {
        let _ = f.seek(SeekFrom::Start(len - WINDOW));
    }
    let mut buf = Vec::with_capacity(len.min(WINDOW) as usize);
    f.read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    parse_omlx_log_activity(&text)
}

pub fn status_json(cfg: &crate::config::Config) -> Value {
    let mut v = serde_json::to_value(status(cfg)).unwrap_or_else(|_| json!({}));
    if let Some(act) = live_activity() {
        v["live_activity"] = serde_json::to_value(act).unwrap_or(Value::Null);
    }
    let (_, installed) = crate::local_models::list_installed_models();
    let chat_models: Vec<Value> = installed
        .into_iter()
        .filter(|m| m.is_chat_capable)
        .map(|m| {
            json!({
                "id": m.id,
                "size_gb": m.size_gb,
                "quant": m.quant,
                "active": m.active,
                "max_model_len": m.max_model_len,
            })
        })
        .collect();
    v["active_model"] = json!(active_model_id());
    v["installed_models"] = Value::Array(chat_models);
    let bench = load_benchmark_history(1);
    if let Some(last) = bench["runs"].as_array().and_then(|a| a.first()) {
        v["last_benchmark"] = last.clone();
    }
    if !bench["best"].is_null() {
        v["best_benchmark"] = bench["best"].clone();
    }
    v
}

/// Merge `~/.omlx/settings.json` without losing existing fields.
pub fn write_omlx_settings(path: &Path, model_dir: &Path, port: u16) -> anyhow::Result<()> {
    let mut doc: Value = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({"version": "1.0"}));

    if !doc.is_object() {
        doc = json!({"version": "1.0"});
    }
    if doc.get("server").and_then(Value::as_object).is_none() {
        doc["server"] = json!({});
    }
    doc["server"]["host"] = json!(DEFAULT_HOST);
    doc["server"]["port"] = json!(port);

    if doc.get("model").and_then(Value::as_object).is_none() {
        doc["model"] = json!({});
    }
    let mdir_str = model_dir.to_string_lossy().into_owned();
    if doc["model"]
        .get("model_dir")
        .and_then(Value::as_str)
        .is_none()
    {
        doc["model"]["model_dir"] = json!(mdir_str);
    }
    let dirs = doc["model"]
        .get("model_dirs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !dirs.iter().any(|d| d.as_str() == Some(mdir_str.as_str())) {
        let mut next = dirs;
        next.push(json!(mdir_str));
        doc["model"]["model_dirs"] = Value::Array(next);
    }

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(&doc)?)?;
    Ok(())
}

/// Merge `~/.omlx/model_settings.json` for `Qwen4-35B-A3B-oQ6e-mtp` without overwriting other models.
pub fn write_omlx_model_settings(path: &Path, ple_ssd_offload: bool) -> anyhow::Result<()> {
    let mut doc: Value = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({"version": 3, "models": {}}));

    if !doc.is_object() {
        doc = json!({"version": 3, "models": {}});
    }
    if doc.get("models").and_then(Value::as_object).is_none() {
        doc["models"] = json!({});
    }
    let entry = doc["models"]
        .get(DEFAULT_MODEL_ID)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut entry_val = Value::Object(entry);
    entry_val["trust_remote_code"] = json!(true);
    entry_val["mtp_enabled"] = json!(true);
    entry_val["qwen4_ple_ssd_offload"] = json!(ple_ssd_offload);
    doc["models"][DEFAULT_MODEL_ID] = entry_val;

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(&doc)?)?;
    Ok(())
}

/// Generate Linux startup script (`~/.godterm/qwen4/start-linux.sh`).
pub fn render_linux_script(port: u16, model_id: &str) -> String {
    format!(
        r#"#!/usr/bin/env bash
set -euo pipefail

HOST="${{QWEN4_HOST:-127.0.0.1}}"
PORT="${{QWEN4_PORT:-{port}}}"
MODEL="${{QWEN4_MODEL:-{model_id}}}"
LOG_DIR="${{HOME}}/.godterm/qwen4"
mkdir -p "$LOG_DIR"

find_local_gguf() {{
  local base="$1"
  local base_lc
  base_lc="$(printf '%s' "$base" | tr '[:upper:]' '[:lower:]')"
  if [ -f "$base" ] && [[ "$base_lc" == *.gguf ]]; then
    printf '%s\n' "$base"
    return 0
  fi
  if [ -d "$base" ]; then
    local found
    found="$(find "$base" -maxdepth 2 -type f -iname '*.gguf' ! -iname '*mmproj*' 2>/dev/null | sort | head -n 1 || true)"
    if [ -n "$found" ]; then
      printf '%s\n' "$found"
      return 0
    fi
  fi
  return 1
}}

MODEL_LC="$(printf '%s' "$MODEL" | tr '[:upper:]' '[:lower:]')"

LOCAL_GGUF=""
for cand in \
  "$MODEL" \
  "${{HOME}}/.godterm/qwen4/models/${{MODEL}}" \
  "${{HOME}}/models/omlx/models/${{MODEL}}" \
  "${{HOME}}/qwen4/models/${{MODEL}}"; do
  if LOCAL_GGUF="$(find_local_gguf "$cand")"; then
    break
  fi
done

if [ -n "$LOCAL_GGUF" ] && command -v llama-server >/dev/null 2>&1; then
  echo "[qwen4] Starting llama-server with local GGUF $LOCAL_GGUF on http://$HOST:$PORT"
  exec llama-server \
    -m "$LOCAL_GGUF" \
    --alias "$MODEL" \
    --host "$HOST" \
    --port "$PORT" \
    --ctx-size 65536 \
    --jinja \
    -ngl 99
fi

VLLM_TARGET="$MODEL"
for cand in \
  "${{HOME}}/.godterm/qwen4/models/${{MODEL}}" \
  "${{HOME}}/models/omlx/models/${{MODEL}}" \
  "${{HOME}}/qwen4/models/${{MODEL}}"; do
  if [ -f "${{cand}}/config.json" ]; then
    VLLM_TARGET="$cand"
    break
  fi
done

if command -v nvidia-smi >/dev/null 2>&1 || command -v rocm-smi >/dev/null 2>&1; then
  if command -v nvidia-smi >/dev/null 2>&1; then
    echo "[qwen4] Detected NVIDIA GPU: $(nvidia-smi --query-gpu=name,memory.total --format=csv,noheader | head -n1)"
  fi
  if command -v vllm >/dev/null 2>&1 && [[ "$MODEL_LC" != *gguf* ]]; then
    echo "[qwen4] Starting vLLM serving $VLLM_TARGET on http://$HOST:$PORT (OpenAI + Anthropic Messages API)"
    exec vllm serve "$VLLM_TARGET" \
      --served-model-name "$MODEL" \
      --host "$HOST" \
      --port "$PORT" \
      --trust-remote-code \
      --enable-auto-tool-choice \
      --tool-call-parser qwen3_coder \
      --reasoning-parser qwen3
  fi
fi

if command -v llama-server >/dev/null 2>&1; then
  GGUF_REPO="${{QWEN4_GGUF_REPO:-}}"
  if [ -z "$GGUF_REPO" ]; then
    case "$MODEL_LC" in
      */*gguf*) GGUF_REPO="$MODEL" ;;
      *) GGUF_REPO="unsloth/Qwen4-35B-A3B-GGUF" ;;
    esac
  fi
  echo "[qwen4] Starting llama-server (--hf-repo $GGUF_REPO) on http://$HOST:$PORT"
  exec llama-server \
    --hf-repo "$GGUF_REPO" \
    --host "$HOST" \
    --port "$PORT" \
    --ctx-size 65536 \
    --jinja \
    -ngl 99
fi

if command -v ollama >/dev/null 2>&1; then
  echo "[qwen4] Starting ollama serve on http://$HOST:$PORT (OpenAI-compatible /v1)"
  OLLAMA_HOST="${{HOST}}:${{PORT}}" exec ollama serve
fi

echo "[qwen4] Neither vllm, llama-server, nor ollama found on PATH." >&2
echo "[qwen4] Install vLLM: pip install vllm  (CUDA/ROCm)" >&2
echo "[qwen4] Or llama.cpp: https://github.com/ggml-org/llama.cpp" >&2
echo "[qwen4] Or Ollama: https://ollama.com" >&2
exit 1
"#
    )
}

/// Generate Windows startup script (`~/.godterm/qwen4/start-windows.ps1`).
pub fn render_windows_script(port: u16, model_id: &str) -> String {
    format!(
        r#"# GodTerm Qwen4 Local Server Launcher (Windows)
$ErrorActionPreference = "Stop"
$HostAddr = if ($env:QWEN4_HOST) {{ $env:QWEN4_HOST }} else {{ "127.0.0.1" }}
$Port = if ($env:QWEN4_PORT) {{ $env:QWEN4_PORT }} else {{ "{port}" }}
$Model = if ($env:QWEN4_MODEL) {{ $env:QWEN4_MODEL }} else {{ "{model_id}" }}
$HomeDir = if ($env:USERPROFILE) {{ $env:USERPROFILE }} else {{ $HOME }}

function Find-LocalGguf([string]$BasePath) {{
    if ([string]::IsNullOrWhiteSpace($BasePath)) {{ return $null }}
    if ((Test-Path -LiteralPath $BasePath -PathType Leaf) -and $BasePath.ToLowerInvariant().EndsWith(".gguf")) {{
        return $BasePath
    }}
    if (Test-Path -LiteralPath $BasePath -PathType Container) {{
        $hit = Get-ChildItem -LiteralPath $BasePath -Filter "*.gguf" -File -Recurse -Depth 2 -ErrorAction SilentlyContinue |
            Where-Object {{ $_.Name.ToLowerInvariant() -notlike "*mmproj*" }} |
            Sort-Object FullName |
            Select-Object -First 1
        if ($hit) {{ return $hit.FullName }}
    }}
    return $null
}}

$LocalGguf = $null
foreach ($cand in @(
    $Model,
    (Join-Path $HomeDir ".godterm\qwen4\models\$Model"),
    (Join-Path $HomeDir "models\omlx\models\$Model"),
    (Join-Path $HomeDir "qwen4\models\$Model")
)) {{
    $LocalGguf = Find-LocalGguf $cand
    if ($LocalGguf) {{ break }}
}}

if (Get-Command nvidia-smi -ErrorAction SilentlyContinue) {{
    Write-Host "[qwen4] Detected NVIDIA GPU: $(nvidia-smi --query-gpu=name,memory.total --format=csv,noheader | Select-Object -First 1)"
}}

if (Get-Command llama-server -ErrorAction SilentlyContinue) {{
    if ($LocalGguf) {{
        Write-Host "[qwen4] Starting llama-server with local GGUF $LocalGguf on http://${{HostAddr}}:${{Port}}"
        & llama-server -m $LocalGguf --alias $Model --host $HostAddr --port $Port --ctx-size 65536 --jinja -ngl 99
        exit $LASTEXITCODE
    }}
    $GgufRepo = if ($env:QWEN4_GGUF_REPO) {{
        $env:QWEN4_GGUF_REPO
    }} elseif ($Model -match "/" -and $Model.ToLowerInvariant().Contains("gguf")) {{
        $Model
    }} else {{
        "unsloth/Qwen4-35B-A3B-GGUF"
    }}
    Write-Host "[qwen4] Starting llama-server (--hf-repo $GgufRepo) on http://${{HostAddr}}:${{Port}}"
    & llama-server --hf-repo $GgufRepo --host $HostAddr --port $Port --ctx-size 65536 --jinja -ngl 99
    exit $LASTEXITCODE
}}

if (Get-Command ollama -ErrorAction SilentlyContinue) {{
    Write-Host "[qwen4] Starting ollama serve on http://${{HostAddr}}:${{Port}}"
    $env:OLLAMA_HOST = "${{HostAddr}}:${{Port}}"
    & ollama serve
    exit $LASTEXITCODE
}}

if (Get-Command wsl -ErrorAction SilentlyContinue) {{
    Write-Host "[qwen4] Checking WSL2 for vLLM..."
    wsl bash -lc "command -v vllm >/dev/null 2>&1 && vllm serve '$Model' --host '$HostAddr' --port '$Port' --trust-remote-code --enable-auto-tool-choice --tool-call-parser qwen3_coder"
    exit $LASTEXITCODE
}}

Write-Error "Neither llama-server, ollama, nor WSL2+vLLM found. Install llama.cpp (winget install ggml.llamacpp), Ollama, or vLLM in WSL2."
exit 1
"#
    )
}

pub fn write_platform_scripts_for(
    root: &Path,
    port: u16,
    model_id: &str,
) -> anyhow::Result<(PathBuf, PathBuf)> {
    std::fs::create_dir_all(root)?;
    let linux = root.join("start-linux.sh");
    let windows = root.join("start-windows.ps1");
    let effective = if model_id.trim().is_empty() {
        DEFAULT_LINUX_MODEL_ID
    } else {
        model_id.trim()
    };
    std::fs::write(&linux, render_linux_script(port, effective))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&linux, std::fs::Permissions::from_mode(0o755));
    }
    std::fs::write(&windows, render_windows_script(port, effective))?;
    Ok((linux, windows))
}

pub fn write_platform_scripts(root: &Path, port: u16) -> anyhow::Result<(PathBuf, PathBuf)> {
    let prefs = load_prefs();
    let model = prefs
        .model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_LINUX_MODEL_ID);
    write_platform_scripts_for(root, port, model)
}

/// Start detached local Qwen4 server and wait briefly for `/v1/models` health.
pub fn start_server(cfg: &crate::config::Config) -> Result<Qwen4Status, String> {
    let st = status(cfg);
    if st.server.running && st.server.has_qwen4 {
        return Ok(st);
    }
    let platform = current_platform();
    let root = qwen_root();
    let _ = std::fs::create_dir_all(&root);
    let log_path = root.join("omlx_server.log");
    let pid_path = root.join("omlx_server.pid");
    let prefs = load_prefs();
    let selected_model = prefs
        .model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_LINUX_MODEL_ID);
    let hf_token = crate::local_models::resolve_hf_token(None);

    if platform == "macos" && st.apple_silicon {
        let Some(omlx) = st.runtime.path.clone() else {
            return Err("oMLX is not installed yet. Run 1-click Install & Configure first.".into());
        };
        let log_file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|e| format!("opening {}: {e}", log_path.display()))?;
        let log_err = log_file
            .try_clone()
            .map_err(|e| format!("cloning log handle: {e}"))?;

        let mut cmd = Command::new(&omlx);
        cmd.arg("serve")
            .stdin(Stdio::null())
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_err));
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let child = cmd
            .spawn()
            .map_err(|e| format!("failed to spawn {omlx} serve: {e}"))?;
        let _ = std::fs::write(&pid_path, format!("{}\n", child.id()));
    } else if platform == "linux" || (platform == "macos" && !st.apple_silicon) {
        let (script, _) =
            write_platform_scripts(&root, DEFAULT_PORT).map_err(|e| format!("{e:#}"))?;
        let log_file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|e| format!("opening {}: {e}", log_path.display()))?;
        let log_err = log_file
            .try_clone()
            .map_err(|e| format!("cloning log handle: {e}"))?;
        let mut cmd = Command::new("bash");
        cmd.arg(&script)
            .env("QWEN4_MODEL", selected_model)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_err));
        if let Some(ref tok) = hf_token {
            cmd.env("HF_TOKEN", tok);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let child = cmd
            .spawn()
            .map_err(|e| format!("failed to spawn {}: {e}", script.display()))?;
        let _ = std::fs::write(&pid_path, format!("{}\n", child.id()));
    } else if platform == "windows" {
        let (_, script) =
            write_platform_scripts(&root, DEFAULT_PORT).map_err(|e| format!("{e:#}"))?;
        let log_file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|e| format!("opening {}: {e}", log_path.display()))?;
        let log_err = log_file
            .try_clone()
            .map_err(|e| format!("cloning log handle: {e}"))?;
        let mut cmd = Command::new("powershell");
        cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&script)
            .env("QWEN4_MODEL", selected_model)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_err));
        if let Some(ref tok) = hf_token {
            cmd.env("HF_TOKEN", tok);
        }
        hide_console_window(&mut cmd);
        let child = cmd
            .spawn()
            .map_err(|e| format!("failed to spawn {}: {e}", script.display()))?;
        let _ = std::fs::write(&pid_path, format!("{}\n", child.id()));
    } else {
        return Err("Unsupported platform for local Qwen4 server".into());
    }

    let url = base_url();
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(500));
        let probe = probe_server(&url);
        if probe.running {
            return Ok(status(cfg));
        }
    }
    Ok(status(cfg))
}

fn run_logged(stage: &str, pct: u8, mut cmd: Command, desc: &str) -> Result<(), String> {
    log_setup(stage, pct, format!("$ {desc}"));
    let out = cmd
        .output()
        .map_err(|e| format!("{desc}: failed to start: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    for line in stdout
        .lines()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        let l = line.trim();
        if !l.is_empty() {
            log_setup(stage, pct, l);
        }
    }
    if !out.status.success() {
        let tail = stderr
            .lines()
            .chain(stdout.lines())
            .filter(|l| !l.trim().is_empty())
            .last()
            .unwrap_or("non-zero exit");
        return Err(format!("{desc} failed: {tail}"));
    }
    Ok(())
}

fn install_harness_cli(
    h: QwenHarness,
    cfg: &crate::config::Config,
    home: &Path,
    platform: &str,
) -> Result<(), String> {
    if let Some(p) = find_cli_bin(h, cfg, home) {
        log_setup(
            "cli",
            15,
            format!("{} already installed at {}", h.label(), p.display()),
        );
        return Ok(());
    }
    match (h, platform) {
        (QwenHarness::Claude, "windows") => {
            let mut c = Command::new("powershell");
            c.args([
                "-NoProfile",
                "-Command",
                "irm https://claude.ai/install.ps1 | iex",
            ]);
            run_logged("cli", 15, c, "install Claude Code CLI")
        }
        (QwenHarness::Claude, _) => {
            let mut c = Command::new("bash");
            c.args(["-lc", "curl -fsSL https://claude.ai/install.sh | bash"]);
            if run_logged("cli", 15, c, "curl https://claude.ai/install.sh | bash").is_ok() {
                return Ok(());
            }
            let mut npm = Command::new("npm");
            npm.args(["install", "-g", "@anthropic-ai/claude-code"]);
            run_logged("cli", 18, npm, "npm install -g @anthropic-ai/claude-code")
        }
        (QwenHarness::OpenCode, "macos") => {
            if crate::deps::which("brew").is_some() {
                let mut b = Command::new("brew");
                b.args(["install", "anomalyco/tap/opencode"]);
                if run_logged("cli", 15, b, "brew install anomalyco/tap/opencode").is_ok() {
                    return Ok(());
                }
            }
            let mut npm = Command::new("npm");
            npm.args(["install", "-g", "opencode-ai"]);
            run_logged("cli", 18, npm, "npm install -g opencode-ai")
        }
        (QwenHarness::OpenCode, _) => {
            let mut npm = Command::new("npm");
            npm.args(["install", "-g", "opencode-ai"]);
            run_logged("cli", 15, npm, "npm install -g opencode-ai")
        }
        (QwenHarness::QwenCode, _) => {
            let mut npm = Command::new("npm");
            npm.args(["install", "-g", "@qwen-code/qwen-code"]);
            run_logged("cli", 15, npm, "npm install -g @qwen-code/qwen-code")
        }
    }
}

fn find_arm64_python312() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("/opt/homebrew/bin/python3.12"),
        PathBuf::from("/opt/homebrew/opt/python@3.12/bin/python3.12"),
        PathBuf::from("/usr/local/bin/python3.12"),
    ];
    for c in candidates {
        if c.is_file() {
            if let Ok(out) = Command::new(&c)
                .args(["-c", "import platform; print(platform.machine())"])
                .output()
            {
                if String::from_utf8_lossy(&out.stdout).trim() == "arm64" {
                    return Some(c);
                }
            }
        }
    }
    if let Some(p) = crate::deps::which("python3.12") {
        if let Ok(out) = Command::new(&p)
            .args(["-c", "import platform; print(platform.machine())"])
            .output()
        {
            if String::from_utf8_lossy(&out.stdout).trim() == "arm64" {
                return Some(p);
            }
        }
    }
    None
}

/// Launch tracked background installation & configuration of Qwen4 + chosen harness.
pub fn install_and_configure(
    cfg: &crate::config::Config,
    harness: QwenHarness,
    only_cli: bool,
) -> SetupJobSnapshot {
    {
        let mut st = setup_state().lock().unwrap_or_else(|e| e.into_inner());
        if st.running {
            return st.clone();
        }
        *st = SetupJobSnapshot {
            running: true,
            done: false,
            ok: false,
            stage: "starting".into(),
            progress_pct: 5,
            error: None,
            harness: harness.id().into(),
            logs: vec![format!(
                "Starting Qwen4 {} ({})",
                if only_cli {
                    "CLI install"
                } else {
                    "install & configuration"
                },
                harness.label()
            )],
        };
    }

    let cfg = cfg.clone();
    std::thread::Builder::new()
        .name("qwen4-install".into())
        .spawn(move || {
            let res = run_install_pipeline(&cfg, harness, only_cli);
            let mut st = setup_state().lock().unwrap_or_else(|e| e.into_inner());
            st.running = false;
            st.done = true;
            match res {
                Ok(()) => {
                    st.ok = true;
                    st.stage = "ready".into();
                    st.progress_pct = 100;
                    st.error = None;
                    st.logs.push("Qwen4 is ready!".into());
                }
                Err(e) => {
                    st.ok = false;
                    st.stage = "failed".into();
                    st.error = Some(e.clone());
                    st.logs.push(format!("Error: {e}"));
                }
            }
        })
        .ok();

    setup_job_snapshot()
}

fn run_install_pipeline(
    cfg: &crate::config::Config,
    harness: QwenHarness,
    only_cli: bool,
) -> Result<(), String> {
    let platform = current_platform();
    let arch = std::env::consts::ARCH;
    let apple_silicon = platform == "macos" && arch == "aarch64";
    let home = discovery_home();
    let app_home = crate::config::app_home();
    let root = app_home.join("qwen4");
    std::fs::create_dir_all(&root).map_err(|e| format!("creating {}: {e}", root.display()))?;

    // Save preferred harness
    let mut prefs = load_prefs();
    prefs.harness = harness;
    let _ = save_prefs(&prefs);

    // Step 1: Ensure requested CLI harness is installed
    install_harness_cli(harness, cfg, &home, platform)?;
    if only_cli {
        return Ok(());
    }

    if platform == "macos" && apple_silicon {
        // Step 2: Ensure oMLX arm64 runtime
        let runtime = detect_runtime(platform, apple_silicon, &home, &app_home);
        let venv = root.join(".venv");
        if !runtime.installed {
            let py = find_arm64_python312().or_else(|| {
                if crate::deps::which("brew").is_some() {
                    let mut b = Command::new("brew");
                    b.args(["install", "python@3.12"]);
                    let _ = run_logged("runtime", 25, b, "brew install python@3.12");
                    find_arm64_python312()
                } else {
                    None
                }
            });
            let py = py.ok_or(
                "arm64 Python 3.12 not found. Install it with `brew install python@3.12` and retry.",
            )?;
            if !venv.join("bin/python").is_file() {
                let mut v = Command::new(&py);
                v.args(["-m", "venv"]).arg(&venv);
                run_logged("runtime", 30, v, "create arm64 Python 3.12 venv")?;
            }
            let pip = venv.join("bin/pip");
            // Prefer cached local wheel if present
            let local_whl = std::fs::read_dir(home.join("qwen4")).ok().and_then(|rd| {
                rd.flatten().map(|e| e.path()).find(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("omlx-") && n.ends_with(".whl"))
                })
            });
            let mut inst = Command::new(&pip);
            inst.args(["install", "--upgrade"]);
            if let Some(whl) = &local_whl {
                inst.arg(whl);
            } else {
                inst.arg("omlx>=0.8.5");
            }
            inst.args(["mlx>=0.32", "xgrammar", "huggingface_hub"]);
            run_logged(
                "runtime",
                45,
                inst,
                "install omlx, mlx>=0.32, xgrammar, huggingface_hub",
            )?;
        } else {
            log_setup(
                "runtime",
                45,
                format!(
                    "oMLX already installed at {}",
                    runtime.path.as_deref().unwrap_or("omlx")
                ),
            );
        }

        // Step 3: Ensure Qwen4-35B-A3B-oQ6e-mtp model weights
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut model = detect_model(&home, &app_home);
        let target_model_dir = root.join("models").join(DEFAULT_MODEL_ID);
        let omlx_dir = omlx_model_dirs(&home)
            .into_iter()
            .next()
            .unwrap_or_else(|| home.join("models/omlx/models"));
        if !model.installed {
            std::fs::create_dir_all(&target_model_dir)
                .map_err(|e| format!("creating model dir: {e}"))?;
            let py = [
                venv.join("bin/python"),
                home.join("qwen4/.venv/bin/python"),
                PathBuf::from("/opt/homebrew/bin/python3.12"),
            ]
            .into_iter()
            .find(|p| p.is_file())
            .unwrap_or_else(|| PathBuf::from("python3"));
            let mut dl = Command::new(&py);
            dl.args([
                "-c",
                "from huggingface_hub import snapshot_download; import sys; snapshot_download(sys.argv[1], local_dir=sys.argv[2])",
                DEFAULT_HF_REPO,
            ])
            .arg(&target_model_dir);
            run_logged(
                "model",
                65,
                dl,
                &format!("download {DEFAULT_HF_REPO} (~48.7 GB)"),
            )?;
            #[cfg(unix)]
            {
                model = detect_model(&home, &app_home);
            }
        } else {
            log_setup(
                "model",
                70,
                format!(
                    "Model weights found at {}",
                    model.path.as_deref().unwrap_or(DEFAULT_MODEL_ID)
                ),
            );
        }

        // Symlink model into omlx_dir if not already there
        let _ = std::fs::create_dir_all(&omlx_dir);
        #[cfg(unix)]
        {
            let link_dest = omlx_dir.join(DEFAULT_MODEL_ID);
            if !link_dest.exists() {
                if let Some(src) = model.path.as_deref().map(PathBuf::from) {
                    let _ = std::os::unix::fs::symlink(&src, &link_dest);
                }
            }
        }

        // Step 4: Merge ~/.omlx/settings.json & model_settings.json
        let ram_gb = detect_ram_gb(platform);
        let ple_offload = ram_gb > 0 && ram_gb < 64;
        write_omlx_settings(&omlx_settings_path(&home), &omlx_dir, DEFAULT_PORT)
            .map_err(|e| format!("writing ~/.omlx/settings.json: {e}"))?;
        write_omlx_model_settings(&omlx_model_settings_path(&home), ple_offload)
            .map_err(|e| format!("writing ~/.omlx/model_settings.json: {e}"))?;
        log_setup(
            "config",
            82,
            format!(
                "Configured ~/.omlx (127.0.0.1:{DEFAULT_PORT}, mtp_enabled=true, ple_ssd_offload={ple_offload})"
            ),
        );

        // Step 5: Start detached omlx serve & verify
        log_setup("server", 90, "Starting detached oMLX server...");
        let st = start_server(cfg)?;
        if st.server.running && st.server.has_qwen4 {
            log_setup(
                "server",
                98,
                format!(
                    "Verified {} responding with {}",
                    st.server.url, st.server.active_model
                ),
            );
            return Ok(());
        }
        return Err(format!(
            "oMLX started, but {} did not report {DEFAULT_MODEL_ID} yet. Check ~/.godterm/qwen4/omlx_server.log",
            st.server.url
        ));
    }

    // Linux & Windows flow: write platform launcher scripts and attempt server startup
    let (linux_script, win_script) =
        write_platform_scripts(&root, DEFAULT_PORT).map_err(|e| format!("{e:#}"))?;
    log_setup(
        "scripts",
        60,
        format!(
            "Generated platform launch scripts: {} and {}",
            linux_script.display(),
            win_script.display()
        ),
    );
    let runtime = detect_runtime(platform, false, &home, &app_home);
    if runtime.installed {
        log_setup(
            "server",
            85,
            format!(
                "Starting local {} server on 127.0.0.1:{DEFAULT_PORT}...",
                runtime.name
            ),
        );
        let _ = start_server(cfg)?;
        Ok(())
    } else {
        Err(format!(
            "CLI installed and launcher script created at {}. Install vLLM (`pip install vllm`) or `llama-server` to start local Qwen4 inference.",
            if platform == "windows" {
                win_script.display()
            } else {
                linux_script.display()
            }
        ))
    }
}

/// Build the per-tab OpenCode configuration JSON that connects OpenCode to local oMLX Qwen4
/// while preserving GodTerm MCP tools and optional plan mode.
pub fn build_opencode_qwen_config(
    base_url: &str,
    model_id: &str,
    plan: bool,
    mcp_server_json: Option<Value>,
) -> Value {
    let api_base = format!("{}/v1", base_url.trim_end_matches('/'));
    let mut cfg = json!({
        "$schema": "https://opencode.ai/config.json",
        "provider": {
            "omlx": {
                "npm": "@ai-sdk/openai-compatible",
                "name": "oMLX Local (Qwen4)",
                "options": {
                    "baseURL": api_base,
                    "apiKey": "EMPTY"
                },
                "models": {
                    model_id: {
                        "name": format!("Qwen4 ({model_id})"),
                        "tools": true,
                        "reasoning": true,
                        "options": {
                            "temperature": 1.0,
                            "top_p": 0.95,
                            "top_k": 20,
                            "max_tokens": 32768
                        }
                    }
                }
            }
        },
        "model": format!("omlx/{model_id}")
    });
    if plan {
        cfg["default_agent"] = json!("plan");
    }
    if let Some(s) = mcp_server_json {
        cfg["mcp"] = json!({
            "servers": {
                "godterm": {
                    "type": "local",
                    "command": [s["command"].clone(), "mcp"],
                    "environment": s["env"].clone(),
                }
            }
        });
    }
    cfg
}

pub fn write_opencode_qwen_config(
    uid: u64,
    base_url: &str,
    model_id: &str,
    plan: bool,
    mcp_server_json: Option<Value>,
) -> anyhow::Result<PathBuf> {
    let d = crate::config::app_home().join("tab-mcp");
    std::fs::create_dir_all(&d)?;
    let p = d.join(format!("opencode-qwen-t{uid}.json"));
    let cfg = build_opencode_qwen_config(base_url, model_id, plan, mcp_server_json);
    crate::config::write_private(&p, serde_json::to_string_pretty(&cfg)?)?;
    Ok(p)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QwenLaunchPlan {
    pub harness: QwenHarness,
    pub program: String,
    pub home_env: &'static str,
    pub args: Vec<String>,
    pub extra_env: Vec<(String, String)>,
}

/// Build the exact process launch configuration for a Qwen4 tab under any of the 3 harnesses:
/// - `QwenHarness::Claude` (default): `claude --model <model>` with `ANTHROPIC_BASE_URL` + `ANTHROPIC_API_KEY=EMPTY`
/// - `QwenHarness::OpenCode`: `opencode --standalone` with `OPENCODE_CONFIG` + `OPENAI_API_KEY=EMPTY`
/// - `QwenHarness::QwenCode`: `qwen --model <model>` with `OPENAI_BASE_URL`, `OPENAI_API_KEY=EMPTY`, `OPENAI_MODEL`
pub fn build_launch_plan(
    qh: QwenHarness,
    cfg: &crate::config::Config,
    base_url: &str,
    model_id: &str,
    permission_mode: &str,
    account_args: &[String],
    resume_id: Option<&str>,
    uid: u64,
    mcp_server_json: Option<Value>,
) -> QwenLaunchPlan {
    let base = base_url.trim_end_matches('/');
    let mut args = vec![];
    let mut extra_env = vec![];

    match qh {
        QwenHarness::Claude => {
            let program = cfg.claude_bin();
            args.extend(crate::config::permission_args(permission_mode));
            if !account_args
                .iter()
                .any(|a| a == "--model" || a.starts_with("--model="))
            {
                args.push("--model".into());
                args.push(model_id.to_string());
            }
            args.extend(account_args.iter().cloned());
            if let Some(id) = resume_id {
                args.extend(crate::harness::Harness::Claude.resume_args(id));
            }
            extra_env.push(("ANTHROPIC_BASE_URL".into(), base.to_string()));
            extra_env.push(("ANTHROPIC_API_KEY".into(), "EMPTY".into()));
            extra_env.push(("ANTHROPIC_MODEL".into(), model_id.to_string()));
            let compact_pct = effective_auto_compact_pct_current();
            if compact_pct > 0 {
                extra_env.push((
                    "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE".into(),
                    compact_pct.to_string(),
                ));
            }
            extra_env.extend(crate::providers::claude::no_reporting_env(
                crate::harness::Harness::Claude,
            ));
            QwenLaunchPlan {
                harness: qh,
                program,
                home_env: "CLAUDE_CONFIG_DIR",
                args,
                extra_env,
            }
        }
        QwenHarness::OpenCode => {
            let program = cfg.harness_bin(crate::harness::Harness::OpenCode);
            args.push("--standalone".into());
            args.extend(crate::harness::Harness::OpenCode.permission_args(permission_mode));
            args.extend(account_args.iter().cloned());
            if let Some(id) = resume_id {
                args.extend(crate::harness::Harness::OpenCode.resume_args(id));
            }
            let plan = permission_mode == "plan";
            if let Ok(cfg_path) =
                write_opencode_qwen_config(uid, base, model_id, plan, mcp_server_json)
            {
                extra_env.push((
                    "OPENCODE_CONFIG".into(),
                    cfg_path.to_string_lossy().into_owned(),
                ));
            }
            extra_env.push(("OPENAI_BASE_URL".into(), format!("{base}/v1")));
            extra_env.push(("OPENAI_API_KEY".into(), "EMPTY".into()));
            QwenLaunchPlan {
                harness: qh,
                program,
                home_env: "",
                args,
                extra_env,
            }
        }
        QwenHarness::QwenCode => {
            let program = cfg.harness_bin(crate::harness::Harness::Qwen);
            if permission_mode == "bypass" {
                args.push("-y".into());
            }
            if !account_args
                .iter()
                .any(|a| a == "--model" || a.starts_with("--model="))
            {
                args.push("--model".into());
                args.push(model_id.to_string());
            }
            args.extend(account_args.iter().cloned());
            if let Some(id) = resume_id {
                if crate::harness::Harness::safe_session_id(id) {
                    args.push("--resume".into());
                    args.push(id.to_string());
                }
            }
            extra_env.push(("OPENAI_BASE_URL".into(), format!("{base}/v1")));
            extra_env.push(("OPENAI_API_KEY".into(), "EMPTY".into()));
            extra_env.push(("OPENAI_MODEL".into(), model_id.to_string()));
            QwenLaunchPlan {
                harness: qh,
                program,
                home_env: "",
                args,
                extra_env,
            }
        }
    }
}

pub fn loop_adapter_dir_for(app_home: &Path) -> PathBuf {
    app_home.join("qwen4").join("loop-adapter")
}

pub fn loop_runtime_path_for(app_home: &Path) -> PathBuf {
    app_home.join("qwen4").join("loop_runtime.json")
}

pub fn loop_active_path_for(app_home: &Path) -> PathBuf {
    app_home.join("qwen4").join("loop_active.json")
}

fn has_loop_sidecars(dir: &Path) -> bool {
    ["default_t2", "default_t3"].iter().all(|v| {
        let sub = dir.join("mlx").join(v);
        sub.join("loop_adapter_mlx.safetensors").is_file()
            && sub.join("loop_adapter_mlx.json").is_file()
    })
}

fn detect_omlx_loop_patch(runtime: &RuntimeStatus, home: &Path, app_home: &Path) -> bool {
    let mut roots: Vec<PathBuf> = vec![];
    if let Some(ref p) = runtime.path {
        if let Some(venv) = Path::new(p).parent().and_then(Path::parent) {
            roots.push(venv.to_path_buf());
        }
    }
    roots.push(home.join("qwen4/.venv"));
    roots.push(app_home.join("qwen4/.venv"));
    for root in roots {
        let lib = root.join("lib");
        let Ok(rd) = std::fs::read_dir(&lib) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e
                .path()
                .join("site-packages/omlx/patches/mlx_vlm_qwen4_exp_compat/vendor/mlx_vlm/models/qwen4_exp/loop_adapter.py");
            if p.is_file() {
                return true;
            }
        }
    }
    false
}

pub fn write_loop_runtime(
    app_home: &Path,
    loop_depth: u8,
    loop_cd_omega: f32,
) -> anyhow::Result<()> {
    let dir = app_home.join("qwen4");
    std::fs::create_dir_all(&dir)?;
    let adapter_dir = loop_adapter_dir_for(app_home);
    let payload = json!({
        "loop_depth": loop_depth.clamp(1, 3),
        "loop_cd_omega": loop_cd_omega,
        "adapter_dir": adapter_dir.to_string_lossy(),
    });
    crate::config::write_private(
        &loop_runtime_path_for(app_home),
        serde_json::to_string_pretty(&payload)?,
    )?;
    Ok(())
}

/// Recommend `CLAUDE_AUTOCOMPACT_PCT_OVERRIDE` based on unified RAM, active loop depth,
/// 4-bit TurboQuant KV cache, and PLE SSD offload so local oMLX sessions compact *before*
/// hitting prefix-cache thrashing or hard memory aborts.
pub fn recommended_auto_compact(
    ram_gb: u64,
    loop_depth: u8,
    turboquant_kv_enabled: bool,
    ple_ssd_offload: bool,
) -> (u8, String) {
    let base: i32 = match ram_gb {
        0 => 35,
        1..=48 => 15,
        49..=72 => 25,
        73..=112 => 35,
        113..=160 => 40,
        _ => 55,
    };
    let loop_adj: i32 = match loop_depth {
        0 | 1 => 0,
        2 => -10,
        _ => -15,
    };
    let kv_adj: i32 = if turboquant_kv_enabled { 0 } else { -10 };
    let ple_adj: i32 = if ple_ssd_offload { 5 } else { 0 };
    let pct = (base + loop_adj + kv_adj + ple_adj).clamp(15, 75) as u8;

    let ram_lbl = if ram_gb > 0 {
        format!("{ram_gb} GB RAM")
    } else {
        "Local RAM".to_string()
    };
    let depth_lbl = if loop_depth > 1 {
        format!("T={loop_depth}")
    } else {
        "T=1".to_string()
    };
    let kv_lbl = if turboquant_kv_enabled {
        "4-bit KV"
    } else {
        "FP16 KV"
    };
    let reason = format!(
        "{ram_lbl} · {depth_lbl} + {kv_lbl} → {pct}% suggested (compacts before OOM/throttle)"
    );
    (pct, reason)
}

pub fn effective_auto_compact_pct_current() -> u8 {
    let home = discovery_home();
    let app_home = crate::config::app_home();
    let prefs = load_prefs();
    if let Some(p) = prefs.auto_compact_pct {
        return if p == 0 { 0 } else { p.clamp(10, 95) };
    }
    let ram_gb = detect_ram_gb(current_platform());
    let mut loop_depth = prefs.loop_depth.clamp(1, 3);
    if let Ok(txt) = std::fs::read_to_string(loop_runtime_path_for(&app_home)) {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            if let Some(d) = v["loop_depth"].as_u64() {
                loop_depth = (d as u8).clamp(1, 3);
            }
        }
    }
    let mut turboquant_kv_enabled = false;
    let mut ple_ssd_offload = false;
    if let Ok(txt) = std::fs::read_to_string(omlx_model_settings_path(&home)) {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            let m = &v["models"][DEFAULT_MODEL_ID];
            turboquant_kv_enabled = m["turboquant_kv_enabled"].as_bool().unwrap_or(false);
            ple_ssd_offload = m["qwen4_ple_ssd_offload"].as_bool().unwrap_or(false);
        }
    }
    recommended_auto_compact(ram_gb, loop_depth, turboquant_kv_enabled, ple_ssd_offload).0
}

pub fn read_options(
    home: &Path,
    app_home: &Path,
    ram_gb: u64,
    runtime: &RuntimeStatus,
    server: &ServerStatus,
    prefs: &QwenPrefs,
) -> QwenOptionsStatus {
    let adapter_dir = loop_adapter_dir_for(app_home);
    let loop_adapter_installed = has_loop_sidecars(&adapter_dir);
    let loop_patch_installed = detect_omlx_loop_patch(runtime, home, app_home);

    let mut loop_depth = prefs.loop_depth.clamp(1, 3);
    let mut loop_cd_omega = prefs.loop_cd_omega;
    if let Ok(txt) = std::fs::read_to_string(loop_runtime_path_for(app_home)) {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            if let Some(d) = v["loop_depth"].as_u64() {
                loop_depth = (d as u8).clamp(1, 3);
            }
            if let Some(o) = v["loop_cd_omega"].as_f64() {
                loop_cd_omega = o as f32;
            }
        }
    }

    let mut active_loop_depth = if prefs.pending_restart {
        1u8
    } else {
        loop_depth
    };
    if server.running {
        if let Ok(txt) = std::fs::read_to_string(loop_active_path_for(app_home)) {
            if let Ok(v) = serde_json::from_str::<Value>(&txt) {
                if let Some(d) = v["loop_depth"].as_u64() {
                    active_loop_depth = (d as u8).clamp(1, 3);
                }
            }
        }
    } else {
        active_loop_depth = 1;
    }

    let mut mtp_enabled = true;
    let mut turboquant_kv_enabled = false;
    let mut ple_ssd_offload = false;
    let mut activation_fp16_enabled = false;
    let mut a8_prefill_enabled = false;
    let target_model = prefs
        .model
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(DEFAULT_MODEL_ID);
    if let Ok(txt) = std::fs::read_to_string(omlx_model_settings_path(home)) {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            let m = &v["models"][target_model];
            if let Some(b) = m["mtp_enabled"].as_bool() {
                mtp_enabled = b;
            }
            if let Some(b) = m["turboquant_kv_enabled"].as_bool() {
                turboquant_kv_enabled = b;
            }
            if let Some(b) = m["qwen4_ple_ssd_offload"].as_bool() {
                ple_ssd_offload = b;
            }
            if let Some(b) = m["activation_fp16_enabled"].as_bool() {
                activation_fp16_enabled = b;
            }
            if let Some(b) = m["a8_prefill_enabled"].as_bool() {
                a8_prefill_enabled = b;
            }
        }
    }

    let mut memory_guard_tier = "balanced".to_string();
    let mut burst_decode_mode = "balanced".to_string();
    if let Ok(txt) = std::fs::read_to_string(omlx_settings_path(home)) {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            if let Some(t) = v["memory"]["memory_guard_tier"].as_str() {
                let low = t.trim().to_ascii_lowercase();
                if matches!(low.as_str(), "safe" | "balanced" | "aggressive") {
                    memory_guard_tier = low;
                }
            }
            if let Some(b) = v["server"]["burst_decode_mode"].as_str() {
                let low = b.trim().to_ascii_lowercase();
                if matches!(low.as_str(), "off" | "light" | "balanced" | "aggressive") {
                    burst_decode_mode = low;
                }
            }
        }
    }

    let restart_needed =
        server.running && (loop_depth != active_loop_depth || prefs.pending_restart);
    let (recommended_auto_compact_pct, recommended_auto_compact_reason) =
        recommended_auto_compact(ram_gb, loop_depth, turboquant_kv_enabled, ple_ssd_offload);
    let (auto_compact_mode, auto_compact_pct) = match prefs.auto_compact_pct {
        None => ("auto".to_string(), recommended_auto_compact_pct),
        Some(0) => ("off".to_string(), 0),
        Some(p) => ("custom".to_string(), p.clamp(10, 95)),
    };

    QwenOptionsStatus {
        loop_depth,
        active_loop_depth,
        loop_cd_omega,
        loop_adapter_installed,
        loop_patch_installed,
        loop_adapter_dir: adapter_dir.to_string_lossy().into_owned(),
        mtp_enabled,
        turboquant_kv_enabled,
        ple_ssd_offload,
        activation_fp16_enabled,
        a8_prefill_enabled,
        burst_decode_mode,
        memory_guard_tier,
        auto_compact_mode,
        auto_compact_pct,
        recommended_auto_compact_pct,
        recommended_auto_compact_reason,
        restart_needed,
    }
}

pub fn download_loop_adapter(dest: &Path) -> Result<(), String> {
    let base = format!("https://huggingface.co/{LOOP_ADAPTER_HF_REPO}/resolve/main");
    for variant in ["default_t2", "default_t3"] {
        let dir = dest.join("mlx").join(variant);
        std::fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
        for fname in ["loop_adapter_mlx.json", "loop_adapter_mlx.safetensors"] {
            let target = dir.join(fname);
            if target.is_file()
                && std::fs::metadata(&target)
                    .map(|m| m.len() > 100)
                    .unwrap_or(false)
            {
                continue;
            }
            let tmp = dir.join(format!("{fname}.tmp"));
            let url = format!("{base}/mlx/{variant}/{fname}");
            let out = Command::new("curl")
                .args(["-fL", "--retry", "3", "-sS", "-o"])
                .arg(&tmp)
                .arg(&url)
                .output()
                .map_err(|e| format!("curl failed for {url}: {e}"))?;
            if !out.status.success() {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!(
                    "download failed for {variant}/{fname}: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            std::fs::rename(&tmp, &target)
                .map_err(|e| format!("renaming {}: {e}", target.display()))?;
        }
    }
    Ok(())
}

#[cfg_attr(not(unix), allow(dead_code))]
fn port_from_url(url: &str) -> u16 {
    let trimmed = url
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://");
    let host_port = trimmed.split('/').next().unwrap_or("");
    host_port
        .rsplit_once(':')
        .and_then(|(_, p)| p.parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT)
}

fn read_omlx_api_key(home: &Path) -> Option<String> {
    let spath = omlx_settings_path(home);
    let txt = std::fs::read_to_string(spath).ok()?;
    let doc: Value = serde_json::from_str(&txt).ok()?;
    doc.pointer("/auth/api_key")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

/// Try oMLX's fast in-process `/admin/api/reload` endpoint so newly downloaded models
/// are registered without killing the server process. Returns true only if the server
/// accepted the reload and (when `expected_model` is non-empty) now advertises it.
fn try_omlx_admin_reload(home: &Path, expected_model: &str) -> bool {
    let base = resolve_base_url_for(home);
    let url = format!("{}/admin/api/reload", base.trim_end_matches('/'));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .timeout_connect(Some(Duration::from_secs(2)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut req = agent.post(&url);
    if let Some(key) = read_omlx_api_key(home) {
        req = req.header("Authorization", &format!("Bearer {key}"));
    }
    let ok = match req.send_empty() {
        Ok(resp) => resp.status().is_success(),
        Err(_) => false,
    };
    if !ok {
        return false;
    }
    if expected_model.trim().is_empty() {
        return true;
    }
    let probe = probe_server(&base);
    probe.running && probe.models.iter().any(|m| m == expected_model)
}

/// Reload the running local inference server so newly downloaded models and updated
/// per-model settings take effect. Tries oMLX's live `/admin/api/reload` first, then
/// falls back to a clean stop + start.
pub fn reload_models_or_restart(
    cfg: &crate::config::Config,
    expected_model: &str,
) -> Result<Qwen4Status, String> {
    let home = discovery_home();
    if !cfg!(test) && try_omlx_admin_reload(&home, expected_model) {
        return Ok(status(cfg));
    }
    set_options(cfg, &json!({"restart_server": true}))
}

fn stop_local_omlx_server(home: &Path, app_home: &Path) {
    let _ = std::fs::remove_file(loop_active_path_for(app_home));
    let mut pids: Vec<u32> = vec![];
    for p in [
        app_home.join("qwen4/omlx_server.pid"),
        home.join("qwen4/omlx_server.pid"),
    ] {
        if let Ok(txt) = std::fs::read_to_string(&p) {
            if let Ok(pid) = txt.trim().parse::<u32>() {
                if pid > 1 && !pids.contains(&pid) {
                    pids.push(pid);
                }
            }
        }
    }
    let base = resolve_base_url_for(home);
    #[cfg(unix)]
    {
        let port = port_from_url(&base);
        let tcp_arg = format!("-tiTCP:{port}");
        if let Ok(out) = Command::new("lsof")
            .args([tcp_arg.as_str(), "-sTCP:LISTEN"])
            .output()
        {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                if let Ok(pid) = line.trim().parse::<u32>() {
                    if pid > 1 && !pids.contains(&pid) {
                        pids.push(pid);
                    }
                }
            }
        }
        for pid in &pids {
            let _ = Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status();
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            if !probe_server(&base).running {
                return;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        // Fallback SIGKILL if the process did not release the port after SIGTERM.
        if probe_server(&base).running {
            for pid in &pids {
                let _ = Command::new("kill")
                    .args(["-KILL", &pid.to_string()])
                    .status();
            }
            let kill_deadline = std::time::Instant::now() + Duration::from_secs(2);
            while std::time::Instant::now() < kill_deadline {
                if !probe_server(&base).running {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
    #[cfg(windows)]
    {
        for pid in &pids {
            let mut cmd = Command::new("taskkill");
            cmd.args(["/F", "/T", "/PID", &pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            hide_console_window(&mut cmd);
            let _ = cmd.status();
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(6);
        while std::time::Instant::now() < deadline {
            if !probe_server(&base).running {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    #[cfg(not(any(unix, windows)))]
    let _ = (&home, &pids, &base);
}

pub fn set_options(cfg: &crate::config::Config, args: &Value) -> Result<Qwen4Status, String> {
    let home = discovery_home();
    let app_home = crate::config::app_home();
    let mut prefs = load_prefs();
    let mut needs_reload = false;
    let ram_gb = detect_ram_gb(current_platform());

    // Expand high-level speed_preset if provided (explicit individual fields override preset).
    let mut merged = args.as_object().cloned().unwrap_or_default();
    if let Some(preset) = args["speed_preset"].as_str() {
        let low = preset.trim().to_ascii_lowercase();
        let ple_default = ram_gb > 0 && ram_gb < 64;
        let defaults: Vec<(&str, Value)> = match low.as_str() {
            "max_speed" | "fast" | "speed" => vec![
                ("loop_depth", json!(1)),
                ("loop_cd_omega", json!(0.0)),
                ("mtp_enabled", json!(true)),
                ("ple_ssd_offload", json!(ple_default)),
                ("turboquant_kv_enabled", json!(false)),
                ("burst_decode_mode", json!("aggressive")),
                ("memory_guard_tier", json!("aggressive")),
            ],
            "balanced" => vec![
                ("loop_depth", json!(1)),
                ("loop_cd_omega", json!(0.0)),
                ("mtp_enabled", json!(true)),
                ("ple_ssd_offload", json!(ple_default)),
                ("turboquant_kv_enabled", json!(false)),
                ("burst_decode_mode", json!("balanced")),
            ],
            "max_reasoning" | "reasoning" | "quality" => vec![
                ("loop_depth", json!(2)),
                ("loop_cd_omega", json!(0.15)),
                ("mtp_enabled", json!(true)),
                ("ple_ssd_offload", json!(ple_default)),
                ("burst_decode_mode", json!("aggressive")),
            ],
            "long_context" | "context" => vec![
                ("loop_depth", json!(1)),
                ("loop_cd_omega", json!(0.0)),
                ("mtp_enabled", json!(true)),
                ("turboquant_kv_enabled", json!(true)),
                ("ple_ssd_offload", json!(ple_default)),
                ("burst_decode_mode", json!("aggressive")),
            ],
            _ => vec![],
        };
        for (k, v) in defaults {
            merged.entry(k.to_string()).or_insert(v);
        }
    }
    let args = Value::Object(merged);

    let want_install_loop = args["install_loop"].as_bool() == Some(true);
    let mut new_depth = prefs.loop_depth.clamp(1, 3);
    if let Some(d) = args["loop_depth"].as_u64() {
        let clamped = (d as u8).clamp(1, 3);
        if clamped != new_depth {
            new_depth = clamped;
            needs_reload = true;
        }
    }
    let mut new_omega = prefs.loop_cd_omega;
    if let Some(o) = args["loop_cd_omega"].as_f64() {
        new_omega = (o as f32).clamp(0.0, 0.5);
    }

    let adapter_dir = loop_adapter_dir_for(&app_home);
    if want_install_loop || (new_depth > 1 && !has_loop_sidecars(&adapter_dir)) {
        download_loop_adapter(&adapter_dir)?;
    }

    prefs.loop_depth = new_depth;
    prefs.loop_cd_omega = new_omega;
    write_loop_runtime(&app_home, new_depth, new_omega).map_err(|e| format!("{e:#}"))?;

    // Update ~/.omlx/model_settings.json for per-model toggles if provided.
    let m_mtp = args["mtp_enabled"].as_bool();
    let m_tq = args["turboquant_kv_enabled"].as_bool();
    let m_ple = args["ple_ssd_offload"].as_bool();
    let m_fp16 = args["activation_fp16_enabled"].as_bool();
    let m_a8 = args["a8_prefill_enabled"].as_bool();
    if m_mtp.is_some() || m_tq.is_some() || m_ple.is_some() || m_fp16.is_some() || m_a8.is_some() {
        let mpath = omlx_model_settings_path(&home);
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
        let target_model = prefs
            .model
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_MODEL_ID.to_string());
        let mut entry = doc["models"]
            .get(&target_model)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        entry.insert("trust_remote_code".into(), json!(true));
        if let Some(b) = m_mtp {
            entry.insert("mtp_enabled".into(), json!(b));
        }
        if let Some(b) = m_tq {
            entry.insert("turboquant_kv_enabled".into(), json!(b));
        }
        if let Some(b) = m_ple {
            entry.insert("qwen4_ple_ssd_offload".into(), json!(b));
        }
        if let Some(b) = m_fp16 {
            entry.insert("activation_fp16_enabled".into(), json!(b));
        }
        if let Some(b) = m_a8 {
            entry.insert("a8_prefill_enabled".into(), json!(b));
        }
        doc["models"][&target_model] = Value::Object(entry);
        if let Some(parent) = mpath.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(
            &mpath,
            serde_json::to_string_pretty(&doc).map_err(|e| format!("{e}"))?,
        )
        .map_err(|e| format!("writing {}: {e}", mpath.display()))?;
        needs_reload = true;
    }

    // Update ~/.omlx/settings.json memory_guard_tier / burst_decode_mode if provided.
    let new_tier = args["memory_guard_tier"]
        .as_str()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| matches!(s.as_str(), "safe" | "balanced" | "aggressive"));
    let new_burst = args["burst_decode_mode"]
        .as_str()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| matches!(s.as_str(), "off" | "light" | "balanced" | "aggressive"));
    if new_tier.is_some() || new_burst.is_some() {
        let spath = omlx_settings_path(&home);
        let mut doc: Value = std::fs::read_to_string(&spath)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| json!({"version": "1.0"}));
        if !doc.is_object() {
            doc = json!({"version": "1.0"});
        }
        if let Some(low) = new_tier {
            if doc.get("memory").and_then(Value::as_object).is_none() {
                doc["memory"] = json!({});
            }
            doc["memory"]["memory_guard_tier"] = json!(low);
        }
        if let Some(low) = new_burst {
            if doc.get("server").and_then(Value::as_object).is_none() {
                doc["server"] = json!({});
            }
            doc["server"]["burst_decode_mode"] = json!(low);
        }
        if let Some(parent) = spath.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(
            &spath,
            serde_json::to_string_pretty(&doc).map_err(|e| format!("{e}"))?,
        )
        .map_err(|e| format!("writing {}: {e}", spath.display()))?;
        needs_reload = true;
    }

    if let Some(ac) = args.get("auto_compact_pct") {
        if let Some(s) = ac.as_str() {
            match s.trim().to_ascii_lowercase().as_str() {
                "auto" | "recommended" => prefs.auto_compact_pct = None,
                "off" | "0" => prefs.auto_compact_pct = Some(0),
                other => {
                    if let Ok(n) = other.trim_end_matches('%').parse::<u8>() {
                        prefs.auto_compact_pct = Some(if n == 0 { 0 } else { n.clamp(10, 95) });
                    }
                }
            }
        } else if let Some(n) = ac.as_u64() {
            prefs.auto_compact_pct = Some(if n == 0 { 0 } else { (n as u8).clamp(10, 95) });
        } else if ac.is_null() {
            prefs.auto_compact_pct = None;
        }
    }

    let restart_now = args["restart_server"].as_bool() == Some(true);
    if restart_now {
        prefs.pending_restart = false;
        save_prefs(&prefs).map_err(|e| format!("{e:#}"))?;
        stop_local_omlx_server(&home, &app_home);
        return start_server(cfg);
    }

    if needs_reload {
        prefs.pending_restart = true;
    }
    save_prefs(&prefs).map_err(|e| format!("{e:#}"))?;
    Ok(status(cfg))
}

pub const DEFAULT_BENCHMARK_PROMPT: &str = "Write a clean, self-contained JavaScript function `buildStarfield(count)` that generates deterministic 3D star coordinates and RGB color buffers for Three.js `BufferGeometry`, plus a brief 3-bullet explanation of why `Float32Array` avoids GC pauses.";

pub fn benchmarks_path() -> PathBuf {
    qwen_root().join("benchmarks.jsonl")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BenchmarkRunMetrics {
    pub run: usize,
    pub ttft_ms: f64,
    pub total_ms: f64,
    pub decode_ms: f64,
    pub prompt_tokens: u64,
    pub output_tokens: u64,
    pub prefill_tok_s: Option<f64>,
    pub decode_tok_s: f64,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BenchmarkRecord {
    pub timestamp: u64,
    pub label: String,
    pub model: String,
    pub prompt_chars: usize,
    pub max_tokens: u32,
    pub runs: Vec<BenchmarkRunMetrics>,
    pub avg_ttft_ms: f64,
    pub avg_decode_tok_s: f64,
    pub peak_decode_tok_s: f64,
    pub avg_prefill_tok_s: Option<f64>,
    pub avg_output_tokens: f64,
    pub memory_gb: Option<f64>,
    pub settings: Value,
    pub sample_preview: String,
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub fn append_benchmark_record(rec: &BenchmarkRecord) -> anyhow::Result<()> {
    let p = benchmarks_path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&p)?;
    writeln!(f, "{}", serde_json::to_string(rec)?)?;
    Ok(())
}

pub fn load_benchmark_history(limit: usize) -> Value {
    let p = benchmarks_path();
    let txt = std::fs::read_to_string(&p).unwrap_or_default();
    let mut all: Vec<BenchmarkRecord> = txt
        .lines()
        .filter_map(|l| serde_json::from_str::<BenchmarkRecord>(l.trim()).ok())
        .collect();
    let count = all.len();
    let best = all
        .iter()
        .max_by(|a, b| {
            a.avg_decode_tok_s
                .partial_cmp(&b.avg_decode_tok_s)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .cloned();
    all.reverse();
    let capped = limit.clamp(1, 50);
    let recent: Vec<BenchmarkRecord> = all.into_iter().take(capped).collect();
    json!({
        "count": count,
        "runs": recent,
        "best": best,
    })
}

/// Stream a live benchmark against the local OpenAI-compatible inference server (oMLX/vLLM/llama-server),
/// accurately measuring TTFT, prefill tok/s, decode tok/s, and logging the full settings snapshot to
/// `~/.godterm/qwen4/benchmarks.jsonl`.
pub fn run_benchmark(cfg: &crate::config::Config, args: &Value) -> Result<Value, String> {
    use std::io::{BufRead, BufReader};
    use std::time::{Instant, SystemTime, UNIX_EPOCH};

    let home = discovery_home();
    let base = resolve_base_url_for(&home);
    let st = status(cfg);
    if !st.server.running {
        return Err(format!(
            "Local model server at {base} is not running. Start it first with qwen4_start or local_model_lab configure."
        ));
    }

    let model = args
        .get("model_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(active_model_id);
    let prompt = args
        .get("prompt")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_BENCHMARK_PROMPT);
    let max_tokens = args
        .get("max_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(256)
        .clamp(16, 2048) as u32;
    let num_runs = args
        .get("runs")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .clamp(1, 5) as usize;
    let temperature = args
        .get("temperature")
        .and_then(Value::as_f64)
        .unwrap_or(0.2)
        .clamp(0.0, 2.0);
    let label = args
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| {
            format!(
                "T={} mtp={} ple={} tq={} fp16={} burst={}",
                st.options.active_loop_depth,
                if st.options.mtp_enabled { "on" } else { "off" },
                if st.options.ple_ssd_offload {
                    "on"
                } else {
                    "off"
                },
                if st.options.turboquant_kv_enabled {
                    "on"
                } else {
                    "off"
                },
                if st.options.activation_fp16_enabled {
                    "on"
                } else {
                    "off"
                },
                st.options.burst_decode_mode
            )
        });

    let endpoint = format!("{}/v1/chat/completions", base.trim_end_matches('/'));
    let api_key = read_omlx_api_key(&home).unwrap_or_else(|| "EMPTY".to_string());
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(180)))
        .timeout_connect(Some(Duration::from_secs(5)))
        .http_status_as_error(false)
        .build()
        .into();

    let mut runs_out: Vec<BenchmarkRunMetrics> = Vec::with_capacity(num_runs);
    let mut sample_preview = String::new();

    for r in 0..num_runs {
        let body = json!({
            "model": model,
            "messages": [{"role": "user", "content": prompt}],
            "max_tokens": max_tokens,
            "temperature": temperature,
            "stream": true,
            "stream_options": {"include_usage": true},
        });
        let started = Instant::now();
        let resp = agent
            .post(&endpoint)
            .header("Authorization", &format!("Bearer {api_key}"))
            .header("Content-Type", "application/json")
            .send_json(&body)
            .map_err(|e| format!("benchmark request failed on run {}: {e}", r + 1))?;
        let code = resp.status().as_u16();
        if code != 200 {
            let err_txt = resp.into_body().read_to_string().unwrap_or_default();
            return Err(format!(
                "benchmark HTTP {code} from {endpoint}: {}",
                err_txt.chars().take(280).collect::<String>()
            ));
        }

        let mut reader = BufReader::new(resp.into_body().into_reader());
        let mut line = String::new();
        let mut first_tok_at: Option<Instant> = None;
        let mut chunk_tokens: u64 = 0;
        let mut prompt_tokens: u64 = 0;
        let mut completion_tokens: u64 = 0;
        let mut finish_reason: Option<String> = None;
        let mut collected = String::new();

        loop {
            line.clear();
            let n = reader
                .read_line(&mut line)
                .map_err(|e| format!("reading benchmark stream: {e}"))?;
            if n == 0 {
                break;
            }
            let trimmed = line.trim();
            let Some(data) = trimmed.strip_prefix("data:") else {
                continue;
            };
            let data = data.trim();
            if data == "[DONE]" {
                break;
            }
            let Ok(v) = serde_json::from_str::<Value>(data) else {
                continue;
            };
            if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
                if let Some(pt) = u.get("prompt_tokens").and_then(Value::as_u64) {
                    prompt_tokens = pt;
                }
                if let Some(ct) = u.get("completion_tokens").and_then(Value::as_u64) {
                    completion_tokens = ct;
                }
            }
            if let Some(ch) = v
                .get("choices")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
            {
                if let Some(fr) = ch.get("finish_reason").and_then(Value::as_str) {
                    if !fr.is_empty() {
                        finish_reason = Some(fr.to_string());
                    }
                }
                if let Some(delta) = ch.get("delta") {
                    let c = delta.get("content").and_then(Value::as_str).unwrap_or("");
                    let rc = delta
                        .get("reasoning_content")
                        .or_else(|| delta.get("reasoning"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !c.is_empty() || !rc.is_empty() {
                        if first_tok_at.is_none() {
                            first_tok_at = Some(Instant::now());
                        }
                        chunk_tokens = chunk_tokens.saturating_add(1);
                        if collected.len() < 220 && !c.is_empty() {
                            collected.push_str(c);
                        }
                    }
                }
            }
        }

        let finished = Instant::now();
        let total_ms = finished.duration_since(started).as_secs_f64() * 1000.0;
        let ttft_ms = first_tok_at
            .map(|t| t.duration_since(started).as_secs_f64() * 1000.0)
            .unwrap_or(total_ms);
        let decode_ms = (total_ms - ttft_ms).max(1.0);
        let output_tokens = if completion_tokens > 0 {
            completion_tokens
        } else {
            chunk_tokens
        };
        let decode_tok_s = if output_tokens > 1 {
            (output_tokens - 1) as f64 / (decode_ms / 1000.0)
        } else {
            output_tokens as f64 / (total_ms.max(1.0) / 1000.0)
        };
        let prefill_tok_s = if prompt_tokens > 0 && ttft_ms > 1.0 {
            Some(round1(prompt_tokens as f64 / (ttft_ms / 1000.0)))
        } else {
            None
        };
        if r == 0 {
            sample_preview = collected
                .chars()
                .take(180)
                .collect::<String>()
                .trim()
                .to_string();
        }
        runs_out.push(BenchmarkRunMetrics {
            run: r + 1,
            ttft_ms: round1(ttft_ms),
            total_ms: round1(total_ms),
            decode_ms: round1(decode_ms),
            prompt_tokens,
            output_tokens,
            prefill_tok_s,
            decode_tok_s: round1(decode_tok_s),
            finish_reason,
        });
    }

    let n_f = runs_out.len().max(1) as f64;
    let avg_ttft_ms = round1(runs_out.iter().map(|x| x.ttft_ms).sum::<f64>() / n_f);
    let avg_decode_tok_s = round1(runs_out.iter().map(|x| x.decode_tok_s).sum::<f64>() / n_f);
    let peak_decode_tok_s = round1(
        runs_out
            .iter()
            .map(|x| x.decode_tok_s)
            .fold(0.0f64, f64::max),
    );
    let prefill_vals: Vec<f64> = runs_out.iter().filter_map(|x| x.prefill_tok_s).collect();
    let avg_prefill_tok_s = (!prefill_vals.is_empty())
        .then(|| round1(prefill_vals.iter().sum::<f64>() / prefill_vals.len() as f64));
    let avg_output_tokens =
        round1(runs_out.iter().map(|x| x.output_tokens as f64).sum::<f64>() / n_f);
    let memory_gb = live_activity().and_then(|a| a.memory_gb);

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let settings_snap = json!({
        "ram_gb": st.ram_gb,
        "gpu": st.gpu,
        "loop_depth": st.options.loop_depth,
        "active_loop_depth": st.options.active_loop_depth,
        "loop_cd_omega": st.options.loop_cd_omega,
        "mtp_enabled": st.options.mtp_enabled,
        "ple_ssd_offload": st.options.ple_ssd_offload,
        "turboquant_kv_enabled": st.options.turboquant_kv_enabled,
        "activation_fp16_enabled": st.options.activation_fp16_enabled,
        "a8_prefill_enabled": st.options.a8_prefill_enabled,
        "burst_decode_mode": st.options.burst_decode_mode,
        "memory_guard_tier": st.options.memory_guard_tier,
    });

    let record = BenchmarkRecord {
        timestamp: ts,
        label,
        model: model.clone(),
        prompt_chars: prompt.len(),
        max_tokens,
        runs: runs_out,
        avg_ttft_ms,
        avg_decode_tok_s,
        peak_decode_tok_s,
        avg_prefill_tok_s,
        avg_output_tokens,
        memory_gb,
        settings: settings_snap,
        sample_preview,
    };
    let _ = append_benchmark_record(&record);
    let hist = load_benchmark_history(10);
    let say = format!(
        "Benchmarked {model}: {avg_decode_tok_s:.1} tok/s decode (TTFT {avg_ttft_ms:.0} ms, {avg_output_tokens:.0} tok)"
    );
    Ok(json!({
        "record": record,
        "history_count": hist["count"],
        "best": hist["best"],
        "say": say,
    }))
}

/// Free local web search backed by oMLX's `/v1/web/search` endpoint (DuckDuckGo `ddgs`, zero API key).
pub fn local_web_search(query: &str, max_results: usize) -> Result<Value, String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("query is required".into());
    }
    let home = discovery_home();
    let base = resolve_base_url_for(&home);
    let endpoint = format!("{}/v1/web/search", base.trim_end_matches('/'));
    let api_key = read_omlx_api_key(&home).unwrap_or_else(|| "EMPTY".to_string());
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .timeout_connect(Some(Duration::from_secs(4)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut resp = agent
        .post(&endpoint)
        .header("Authorization", &format!("Bearer {api_key}"))
        .header("Content-Type", "application/json")
        .send_json(&json!({
            "query": q,
            "max_results": max_results.clamp(1, 20),
        }))
        .map_err(|e| format!("local web search failed ({endpoint}): {e}"))?;
    let code = resp.status().as_u16();
    if code != 200 {
        let body = resp.body_mut().read_to_string().unwrap_or_default();
        return Err(format!(
            "local web search HTTP {code}: {}",
            body.chars().take(240).collect::<String>()
        ));
    }
    resp.body_mut()
        .read_json::<Value>()
        .map_err(|e| format!("invalid JSON from local web search: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "godterm-qwen4-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn qwen_harness_parsing_and_metadata() {
        assert_eq!(QwenHarness::of("claude"), QwenHarness::Claude);
        assert_eq!(QwenHarness::of(""), QwenHarness::Claude);
        assert_eq!(QwenHarness::of("opencode"), QwenHarness::OpenCode);
        assert_eq!(QwenHarness::of("qwen_code"), QwenHarness::QwenCode);
        assert_eq!(QwenHarness::of("qwen-code"), QwenHarness::QwenCode);
        assert_eq!(QwenHarness::of("qwen"), QwenHarness::QwenCode);

        assert_eq!(QwenHarness::Claude.pill(), "Claude");
        assert_eq!(QwenHarness::OpenCode.pill(), "OpenCode");
        assert_eq!(QwenHarness::QwenCode.pill(), "Qwen");
        assert_eq!(QwenHarness::Claude.account_name(), "qwen-local");
        assert_eq!(QwenHarness::OpenCode.account_name(), "qwen-opencode");
        assert_eq!(QwenHarness::QwenCode.account_name(), "qwen-code");
    }

    #[test]
    fn launch_plan_claude_harness() {
        let cfg = crate::config::Config::default();
        let plan = build_launch_plan(
            QwenHarness::Claude,
            &cfg,
            "http://127.0.0.1:8092",
            DEFAULT_MODEL_ID,
            "bypass",
            &[],
            Some("sess-123"),
            42,
            None,
        );
        assert_eq!(plan.harness, QwenHarness::Claude);
        assert_eq!(plan.home_env, "CLAUDE_CONFIG_DIR");
        assert!(plan.args.contains(&"--dangerously-skip-permissions".into()));
        assert!(plan.args.contains(&"--model".into()));
        assert!(plan.args.contains(&DEFAULT_MODEL_ID.to_string()));
        assert!(plan.args.contains(&"--resume".into()));
        assert!(plan.args.contains(&"sess-123".into()));
        assert!(plan
            .extra_env
            .contains(&("ANTHROPIC_BASE_URL".into(), "http://127.0.0.1:8092".into())));
        assert!(plan
            .extra_env
            .contains(&("ANTHROPIC_API_KEY".into(), "EMPTY".into())));
        assert!(plan
            .extra_env
            .contains(&("ANTHROPIC_MODEL".into(), DEFAULT_MODEL_ID.into())));
    }

    #[test]
    fn launch_plan_opencode_harness() {
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let h = tmp("oc");
        crate::config::testing::set_home(&h);
        let cfg = crate::config::Config::default();
        let plan = build_launch_plan(
            QwenHarness::OpenCode,
            &cfg,
            "http://127.0.0.1:8092",
            DEFAULT_MODEL_ID,
            "bypass",
            &[],
            Some("ses_abc"),
            77,
            Some(json!({"command": "/usr/local/bin/godterm", "env": {"GODTERM_TAB": "77"}})),
        );
        assert_eq!(plan.harness, QwenHarness::OpenCode);
        assert_eq!(plan.home_env, "");
        assert_eq!(plan.args[0], "--standalone");
        assert!(plan.args.contains(&"--auto".into()));
        assert!(plan.args.contains(&"--session".into()));
        assert!(plan.args.contains(&"ses_abc".into()));
        let cfg_env = plan
            .extra_env
            .iter()
            .find(|(k, _)| k == "OPENCODE_CONFIG")
            .map(|(_, v)| v.clone())
            .expect("OPENCODE_CONFIG must be set");
        let parsed: Value =
            serde_json::from_str(&std::fs::read_to_string(&cfg_env).unwrap()).unwrap();
        assert_eq!(
            parsed["provider"]["omlx"]["options"]["baseURL"],
            "http://127.0.0.1:8092/v1"
        );
        assert_eq!(parsed["model"], format!("omlx/{DEFAULT_MODEL_ID}"));
        assert_eq!(parsed["mcp"]["servers"]["godterm"]["type"], "local");
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn launch_plan_qwen_code_harness() {
        let cfg = crate::config::Config::default();
        let plan = build_launch_plan(
            QwenHarness::QwenCode,
            &cfg,
            "http://127.0.0.1:8092",
            DEFAULT_MODEL_ID,
            "bypass",
            &[],
            None,
            99,
            None,
        );
        assert_eq!(plan.harness, QwenHarness::QwenCode);
        assert_eq!(plan.home_env, "");
        assert!(plan.args.contains(&"-y".into()));
        assert!(plan.args.contains(&"--model".into()));
        assert!(plan.args.contains(&DEFAULT_MODEL_ID.to_string()));
        assert!(plan
            .extra_env
            .contains(&("OPENAI_BASE_URL".into(), "http://127.0.0.1:8092/v1".into())));
        assert!(plan
            .extra_env
            .contains(&("OPENAI_API_KEY".into(), "EMPTY".into())));
        assert!(plan
            .extra_env
            .contains(&("OPENAI_MODEL".into(), DEFAULT_MODEL_ID.into())));
    }

    #[test]
    fn omlx_settings_and_model_settings_merge_safely() {
        let d = tmp("omlx");
        let s_path = d.join(".omlx/settings.json");
        let m_path = d.join(".omlx/model_settings.json");
        std::fs::create_dir_all(d.join(".omlx")).unwrap();
        std::fs::write(
            &s_path,
            r#"{"version":"1.0","server":{"host":"127.0.0.1","port":8092,"custom":true},"auth":{"api_key":null}}"#,
        )
        .unwrap();
        std::fs::write(
            &m_path,
            r#"{"version":3,"models":{"OtherModel":{"mtp_enabled":false}}}"#,
        )
        .unwrap();

        write_omlx_settings(&s_path, &d.join("models"), 8092).unwrap();
        write_omlx_model_settings(&m_path, true).unwrap();

        let s: Value = serde_json::from_str(&std::fs::read_to_string(&s_path).unwrap()).unwrap();
        assert_eq!(s["server"]["custom"], true);
        assert_eq!(s["server"]["port"], 8092);
        assert_eq!(resolve_base_url_for(&d), "http://127.0.0.1:8092");

        let m: Value = serde_json::from_str(&std::fs::read_to_string(&m_path).unwrap()).unwrap();
        assert_eq!(m["models"]["OtherModel"]["mtp_enabled"], false);
        assert_eq!(m["models"][DEFAULT_MODEL_ID]["trust_remote_code"], true);
        assert_eq!(m["models"][DEFAULT_MODEL_ID]["mtp_enabled"], true);
        assert_eq!(m["models"][DEFAULT_MODEL_ID]["qwen4_ple_ssd_offload"], true);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn linux_and_windows_scripts_generate_cleanly() {
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let d = tmp("scripts");
        crate::config::testing::set_home(&d);
        let (lin, win) = write_platform_scripts(&d, 8092).unwrap();
        let lin_txt = std::fs::read_to_string(&lin).unwrap();
        let win_txt = std::fs::read_to_string(&win).unwrap();
        assert!(lin_txt.contains("vllm serve"));
        assert!(lin_txt.contains("llama-server"));
        assert!(lin_txt.contains("8092"));
        assert!(lin_txt.contains(DEFAULT_LINUX_MODEL_ID));
        assert!(win_txt.contains("llama-server"));
        assert!(win_txt.contains("wsl"));
        assert!(win_txt.contains("8092"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn detects_model_weights_in_candidate_dir() {
        let d = tmp("model");
        let mdir = d.join("qwen4/models").join(DEFAULT_MODEL_ID);
        std::fs::create_dir_all(&mdir).unwrap();
        std::fs::write(mdir.join("config.json"), "{}").unwrap();
        std::fs::write(mdir.join("model-00001.safetensors"), vec![0u8; 4096]).unwrap();

        let st = detect_model(&d, &d.join("app"));
        assert!(st.installed);
        assert_eq!(st.id, DEFAULT_MODEL_ID);
        assert!(st.path.unwrap().contains(DEFAULT_MODEL_ID));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn harness_qwen_enum_and_ensure_account_do_not_affect_claude() {
        use crate::harness::Harness;
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let h = tmp("acct");
        crate::config::testing::set_home(&h);

        assert_eq!(Harness::of("qwen"), Harness::Qwen);
        assert_eq!(Harness::of("qwen4"), Harness::Qwen);
        assert_eq!(Harness::Qwen.name(), "qwen");
        assert_eq!(Harness::Qwen.short_label(), "Qwen4");
        assert_eq!(Harness::Qwen.label(), "Qwen4");
        assert_eq!(Harness::Qwen.home_env(), "CLAUDE_CONFIG_DIR");
        assert_eq!(
            Harness::Qwen.permission_args("bypass"),
            vec!["--dangerously-skip-permissions"]
        );
        assert_eq!(
            Harness::Qwen.resume_args("abc123"),
            vec!["--resume", "abc123"]
        );

        let cfg = crate::config::Config::default();
        let claude_before = cfg.accounts.len();
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut app = crate::app::App::new(cfg, tx);

        // Provision Claude-harness Qwen4 account
        let (i1, a1) = app.ensure_qwen4_account(QwenHarness::Claude).unwrap();
        assert_eq!(a1.name, "qwen-local");
        assert_eq!(a1.harness(), Harness::Qwen);
        assert_eq!(a1.qwen_harness(), QwenHarness::Claude);
        assert!(app.accounts[i1].login.can_start());

        // Calling again is idempotent
        let (i1_again, _) = app.ensure_qwen4_account(QwenHarness::Claude).unwrap();
        assert_eq!(i1, i1_again);

        // Provision OpenCode & Qwen Code accounts cleanly alongside
        let (i2, a2) = app.ensure_qwen4_account(QwenHarness::OpenCode).unwrap();
        assert_eq!(a2.name, "qwen-opencode");
        assert_eq!(a2.qwen_harness(), QwenHarness::OpenCode);
        assert!(app.accounts[i2].login.can_start());

        let (i3, a3) = app.ensure_qwen4_account(QwenHarness::QwenCode).unwrap();
        assert_eq!(a3.name, "qwen-code");
        assert_eq!(a3.qwen_harness(), QwenHarness::QwenCode);
        assert!(app.accounts[i3].login.can_start());

        // Existing Claude accounts are completely intact
        assert_eq!(app.cfg.accounts.len(), claude_before + 3);
        for i in 0..claude_before {
            assert_eq!(app.cfg.accounts[i].harness(), Harness::Claude);
            assert!(app.cfg.accounts[i].qwen_harness.is_none());
        }

        // Control endpoint qwen4_ensure_account & qwen4_status work end-to-end
        let r = app.control_call("qwen4_ensure_account", &json!({"harness": "claude"}));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["result"]["name"], "qwen-local");
        assert_eq!(r["result"]["qwen_harness"], "claude");

        let st = app.control_call("qwen4_status", &json!({}));
        assert_eq!(st["ok"], true, "{st}");
        assert!(st["result"]["harnesses"]["claude"].is_object());
        assert!(st["result"]["harnesses"]["opencode"].is_object());
        assert!(st["result"]["harnesses"]["qwen_code"].is_object());
        assert_eq!(st["result"]["options"]["loop_depth"], 1);

        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn qwen4_options_roundtrip_and_loop_runtime() {
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let h = tmp("opts-roundtrip");
        crate::config::testing::set_home(&h);
        let app_home = crate::config::app_home();

        // Create fake sidecars so set_options doesn't hit network
        let adir = loop_adapter_dir_for(&app_home);
        for v in ["default_t2", "default_t3"] {
            let sub = adir.join("mlx").join(v);
            std::fs::create_dir_all(&sub).unwrap();
            std::fs::write(sub.join("loop_adapter_mlx.json"), r#"{"num_passes":3}"#).unwrap();
            std::fs::write(sub.join("loop_adapter_mlx.safetensors"), b"dummy-weights").unwrap();
        }

        let cfg = crate::config::Config::default();
        let updated = set_options(
            &cfg,
            &json!({
                "loop_depth": 3,
                "loop_cd_omega": 0.15,
                "mtp_enabled": false,
                "turboquant_kv_enabled": true,
                "ple_ssd_offload": true,
                "memory_guard_tier": "aggressive",
            }),
        )
        .unwrap();
        assert_eq!(updated.options.loop_depth, 3);
        assert!((updated.options.loop_cd_omega - 0.15).abs() < 1e-5);
        assert!(updated.options.loop_adapter_installed);
        assert!(!updated.options.mtp_enabled);
        assert!(updated.options.turboquant_kv_enabled);
        assert!(updated.options.ple_ssd_offload);
        assert_eq!(updated.options.memory_guard_tier, "aggressive");

        let rt_json: Value = serde_json::from_str(
            &std::fs::read_to_string(loop_runtime_path_for(&app_home)).unwrap(),
        )
        .unwrap();
        assert_eq!(rt_json["loop_depth"], 3);
        assert!((rt_json["loop_cd_omega"].as_f64().unwrap() - 0.15).abs() < 1e-5);

        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    #[ignore]
    fn live_macos_omlx_status_verification() {
        let real_home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let app_tmp = tmp("live-check");
        let cfg = crate::config::Config::default();
        let url = resolve_base_url_for(&real_home);
        let rt = detect_runtime("macos", true, &real_home, &app_tmp);
        let mdl = detect_model(&real_home, &app_tmp);
        let srv = probe_server(&url);
        let claude = find_cli_bin(QwenHarness::Claude, &cfg, &real_home);
        let opencode = find_cli_bin(QwenHarness::OpenCode, &cfg, &real_home);
        let qwen_code = find_cli_bin(QwenHarness::QwenCode, &cfg, &real_home);
        let ready = claude.is_some() && srv.running && srv.has_qwen4;
        println!(
            "LIVE_MACOS_QWEN4_STATUS: ready={ready} url={url} runtime={rt:?} model={mdl:?} server={srv:?} claude={claude:?} opencode={opencode:?} qwen_code={qwen_code:?}"
        );
        assert!(claude.is_some(), "claude CLI must be installed");
        assert!(opencode.is_some(), "opencode CLI must be installed");
        assert!(rt.installed, "omlx runtime must be installed");
        assert!(mdl.installed, "Qwen4 model weights must be installed");
        assert!(srv.running, "oMLX server must be running at {url}");
        assert!(srv.has_qwen4, "oMLX server must report Qwen4 model");
        assert!(ready, "Qwen4 status must report ready == true");
        let _ = std::fs::remove_dir_all(&app_tmp);
    }

    #[test]
    fn parses_omlx_prefill_and_decode_live_activity() {
        let prefill_log = concat!(
            "2026-12-06 04:13:37,157 - omlx.scheduler - INFO - Prefix cache restore for req1: source=paged cached=425984 suffix=76355 blocks=52\n",
            "2026-12-06 04:13:37,576 - omlx.scheduler - INFO - Reserved prefill capacity for 502339 tokens across 14 caches (+2.62GB)\n",
            "2026-12-06 04:14:01,100 - omlx.scheduler - INFO - Request req1 needs prefill headroom before throttling (reason=adaptive_prefill_throttle, current=88.4GB, predicted=20.0GB, target=94.0GB)\n"
        );
        let a = parse_omlx_log_activity(prefill_log).expect("activity");
        assert_eq!(a.phase, "prefilling");
        assert_eq!(a.cached_tokens, 425984);
        assert_eq!(a.suffix_tokens, 76355);
        assert_eq!(a.total_tokens, 502339);
        assert!(a.throttled);
        assert_eq!(a.memory_gb, Some(88.4));
        assert!(a.summary.contains("426k / 502k"));
        assert!(a.summary.contains("RAM throttled"));

        let done_log = concat!(
            "2026-12-06 05:57:02,688 - omlx.scheduler - INFO - Prefix cache restore for req2: source=paged cached=524288 suffix=852 blocks=64\n",
            "2026-12-06 05:57:43,466 - omlx.server - INFO - Anthropic message: model=Qwen4-35B-A3B-oQ6e-mtp, 1432 tokens in 46.93s (30.5 tok/s)\n"
        );
        let b = parse_omlx_log_activity(done_log).expect("done activity");
        assert_eq!(b.phase, "idle");
        assert!(!b.throttled);
        assert_eq!(b.last_output_tokens, Some(1432));
        assert_eq!(b.last_tok_per_sec, Some(30.5));
        assert!(b.summary.contains("30.5 tok/s"));

        // Throttled chunk size + incremental max_bytes progress + hard memory pressure
        let throttled_log = concat!(
            "2026-12-06 11:06:28,962 - omlx.scheduler - INFO - Prefix cache restore for req3: source=paged cached=65536 suffix=649876 blocks=8\n",
            "2026-12-06 11:11:40,815 - omlx.scheduler - INFO - Prefill throttled for req3: chunk 8192 -> 192 (usage 91.28GB vs sizing target 95.03GB)\n",
            "2026-12-06 11:13:03,832 - omlx.scheduler - WARNING - Prefill above max_bytes at 32768 tokens: 94.0GB > 92.6GB (ceiling: 97.5GB)\n",
            "2026-12-06 11:13:14,528 - omlx.process_memory_enforcer - INFO - Memory pressure level: soft -> hard (current=96.5GB, soft=93.4GB, hard=96.4GB, ceiling=98.4GB)\n"
        );
        let c = parse_omlx_log_activity(throttled_log).expect("throttled activity");
        assert_eq!(c.phase, "prefilling");
        assert!(c.throttled);
        assert_eq!(c.throttle_chunk, Some(192));
        assert_eq!(c.prefill_done, 65536 + 32768);
        assert_eq!(c.memory_pressure, "hard");
        assert_eq!(c.memory_gb, Some(96.5));
        assert!(c.summary.contains("192 tok/chunk"));
    }

    #[test]
    fn recommends_auto_compact_based_on_ram_and_options() {
        // 128 GB + Loop T=2 + TurboQuant + PLE => 35%
        let (p128_t2, reason) = recommended_auto_compact(128, 2, true, true);
        assert_eq!(p128_t2, 35);
        assert!(reason.contains("128 GB RAM"));
        assert!(reason.contains("T=2"));
        assert!(reason.contains("35%"));

        // 64 GB + Loop T=2 + TurboQuant + PLE => 20%
        assert_eq!(recommended_auto_compact(64, 2, true, true).0, 20);
        // 192 GB + Loop T=1 + TurboQuant + PLE => 60%
        assert_eq!(recommended_auto_compact(192, 1, true, true).0, 60);
        // FP16 KV (TurboQuant off) tightens recommendation by 10%
        assert_eq!(recommended_auto_compact(128, 2, false, true).0, 25);
        // Loop T=3 tightens further
        assert_eq!(recommended_auto_compact(128, 3, true, true).0, 30);
    }

    #[test]
    fn render_scripts_support_custom_model_local_gguf_and_ollama() {
        let custom = "HauhauCS/Qwen4-35B-A3B-Uncensored-Aggressive";
        let lin = render_linux_script(8095, custom);
        assert!(lin.contains(custom));
        assert!(lin.contains("8095"));
        assert!(lin.contains("find_local_gguf"));
        assert!(lin.contains(".godterm/qwen4/models"));
        assert!(lin.contains("models/omlx/models"));
        assert!(lin.contains("llama-server"));
        assert!(lin.contains("-m \"$LOCAL_GGUF\""));
        assert!(lin.contains("--hf-repo \"$GGUF_REPO\""));
        assert!(lin.contains("unsloth/Qwen4-35B-A3B-GGUF"));
        assert!(lin.contains("ollama serve"));
        assert!(lin.contains("vllm serve"));

        let win = render_windows_script(8095, custom);
        assert!(win.contains(custom));
        assert!(win.contains("8095"));
        assert!(win.contains("Find-LocalGguf"));
        assert!(win.contains(r#".godterm\qwen4\models\$Model"#));
        assert!(win.contains(r#"models\omlx\models\$Model"#));
        assert!(win.contains("llama-server -m $LocalGguf"));
        assert!(win.contains("unsloth/Qwen4-35B-A3B-GGUF"));
        assert!(win.contains("ollama serve"));
        assert!(win.contains("wsl bash"));

        // Verify write_platform_scripts_for persists the custom model into both files
        let d = tmp("custom-scripts");
        let (lin_p, win_p) = write_platform_scripts_for(&d, 8092, custom).unwrap();
        assert!(std::fs::read_to_string(&lin_p).unwrap().contains(custom));
        assert!(std::fs::read_to_string(&win_p).unwrap().contains(custom));
        #[cfg(unix)]
        {
            let chk = Command::new("bash").arg("-n").arg(&lin_p).status().unwrap();
            assert!(chk.success(), "generated start-linux.sh must pass bash -n");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn detects_gguf_model_dir_without_config_json() {
        let d = tmp("gguf-detect");
        let app_home = d.join("app");
        let mdir = app_home.join("qwen4/models/Qwen4-35B-A3B-GGUF");
        std::fs::create_dir_all(&mdir).unwrap();
        std::fs::write(mdir.join("Qwen4-35B-A3B-Q4_K_M.gguf"), vec![0u8; 4096]).unwrap();

        let st = detect_model(&d, &app_home);
        assert!(st.installed);
        assert_eq!(st.id, "Qwen4-35B-A3B-GGUF");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn parses_port_from_local_server_url() {
        assert_eq!(port_from_url("http://127.0.0.1:8092"), 8092);
        assert_eq!(port_from_url("http://localhost:9001/v1"), 9001);
        assert_eq!(port_from_url("https://127.0.0.1/v1"), DEFAULT_PORT);
        assert_eq!(port_from_url(""), DEFAULT_PORT);
    }

    #[test]
    fn speed_presets_and_advanced_tuning_roundtrip() {
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let h = tmp("speed-presets");
        crate::config::testing::set_home(&h);
        let app_home = crate::config::app_home();
        let adir = loop_adapter_dir_for(&app_home);
        for v in ["default_t2", "default_t3"] {
            let sub = adir.join("mlx").join(v);
            std::fs::create_dir_all(&sub).unwrap();
            std::fs::write(sub.join("loop_adapter_mlx.json"), r#"{"num_passes":2}"#).unwrap();
            std::fs::write(sub.join("loop_adapter_mlx.safetensors"), b"dummy").unwrap();
        }

        let cfg = crate::config::Config::default();
        let fast = set_options(
            &cfg,
            &json!({
                "speed_preset": "max_speed",
                "activation_fp16_enabled": true,
                "a8_prefill_enabled": true,
            }),
        )
        .unwrap();
        assert_eq!(fast.options.loop_depth, 1);
        assert!(fast.options.mtp_enabled);
        assert!(!fast.options.turboquant_kv_enabled);
        assert!(fast.options.activation_fp16_enabled);
        assert!(fast.options.a8_prefill_enabled);
        assert_eq!(fast.options.burst_decode_mode, "aggressive");
        assert_eq!(fast.options.memory_guard_tier, "aggressive");

        let reasoning = set_options(&cfg, &json!({"speed_preset": "max_reasoning"})).unwrap();
        assert_eq!(reasoning.options.loop_depth, 2);
        assert!((reasoning.options.loop_cd_omega - 0.15).abs() < 1e-5);
        assert!(reasoning.options.mtp_enabled);
        assert_eq!(reasoning.options.burst_decode_mode, "aggressive");

        let long_ctx = set_options(&cfg, &json!({"speed_preset": "long_context"})).unwrap();
        assert_eq!(long_ctx.options.loop_depth, 1);
        assert!(long_ctx.options.turboquant_kv_enabled);
        assert_eq!(long_ctx.options.burst_decode_mode, "aggressive");

        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn benchmark_history_persists_and_ranks_best_run() {
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let h = tmp("bench-history");
        crate::config::testing::set_home(&h);

        let rec1 = BenchmarkRecord {
            timestamp: 1000,
            label: "baseline".into(),
            model: DEFAULT_MODEL_ID.into(),
            prompt_chars: 120,
            max_tokens: 256,
            runs: vec![BenchmarkRunMetrics {
                run: 1,
                ttft_ms: 420.0,
                total_ms: 4800.0,
                decode_ms: 4380.0,
                prompt_tokens: 48,
                output_tokens: 256,
                prefill_tok_s: Some(114.3),
                decode_tok_s: 58.2,
                finish_reason: Some("length".into()),
            }],
            avg_ttft_ms: 420.0,
            avg_decode_tok_s: 58.2,
            peak_decode_tok_s: 58.2,
            avg_prefill_tok_s: Some(114.3),
            avg_output_tokens: 256.0,
            memory_gb: Some(52.4),
            settings: json!({"mtp_enabled": false}),
            sample_preview: "function buildStarfield".into(),
        };
        let mut rec2 = rec1.clone();
        rec2.timestamp = 2000;
        rec2.label = "max_speed".into();
        rec2.avg_decode_tok_s = 112.4;
        rec2.peak_decode_tok_s = 112.4;
        rec2.settings = json!({"mtp_enabled": true});

        append_benchmark_record(&rec1).unwrap();
        append_benchmark_record(&rec2).unwrap();

        let hist = load_benchmark_history(10);
        assert_eq!(hist["count"], 2);
        assert_eq!(hist["runs"][0]["label"], "max_speed");
        assert_eq!(hist["runs"][1]["label"], "baseline");
        assert_eq!(hist["best"]["label"], "max_speed");
        assert_eq!(hist["best"]["avg_decode_tok_s"], 112.4);

        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn local_model_lab_status_configure_and_open_test_tab() {
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let h = tmp("model-lab-ctrl");
        crate::config::testing::set_home(&h);

        let cfg = crate::config::Config::default();
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut app = crate::app::App::new(cfg, tx);

        // Status action returns qwen4 + local_models + benchmarks
        let st = app.control_call("local_model_lab", &json!({"action": "status"}));
        assert_eq!(st["ok"], true, "{st}");
        assert!(st["result"]["qwen4"]["options"].is_object());
        assert!(st["result"]["benchmarks"]["runs"].is_array());

        // Configure applies speed_preset cleanly
        let conf = app.control_call(
            "local_model_lab",
            &json!({
                "action": "configure",
                "speed_preset": "max_speed",
                "activation_fp16_enabled": true,
            }),
        );
        assert_eq!(conf["ok"], true, "{conf}");
        assert_eq!(conf["result"]["status"]["options"]["loop_depth"], 1);
        assert_eq!(conf["result"]["status"]["options"]["mtp_enabled"], true);
        assert_eq!(
            conf["result"]["status"]["options"]["activation_fp16_enabled"],
            true
        );
        assert_eq!(
            conf["result"]["status"]["options"]["burst_decode_mode"],
            "aggressive"
        );

        // open_test_tab opens a brand-new visible Qwen tab
        let lab_dir = h.join("lab-sandbox");
        let opened = app.control_call(
            "local_model_lab",
            &json!({
                "action": "open_test_tab",
                "name": "Qwen Bench",
                "folder": lab_dir.to_string_lossy(),
                "harness": "claude",
            }),
        );
        assert_eq!(opened["ok"], true, "{opened}");
        assert_eq!(opened["result"]["name"], "Qwen Bench");
        assert!(opened["result"]["tab"].as_str().unwrap().starts_with('t'));
        assert!(lab_dir.is_dir());

        // Verify local_model_lab is exposed to tab agents in TAB_TOOLS
        assert!(crate::tab_jobs::TAB_TOOLS.contains(&"local_model_lab"));
        assert!(!crate::tab_jobs::tab_description("local_model_lab").is_empty());

        let _ = std::fs::remove_dir_all(&h);
    }
}
