use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader, Cursor};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::harness::Harness;

pub const MAX_IMAGE_BYTES: u64 = 25 * 1024 * 1024;
const MAX_REGISTERED_FILES: usize = 2048;
const MAX_THUMB_CACHE_BYTES: usize = 32 * 1024 * 1024;
const PREVIEW_MIN_DIM: u32 = 64;
const PREVIEW_MAX_DIM: u32 = 2400;
const PREVIEW_DEFAULT_QUALITY: u8 = 82;
const PREVIEW_MIN_QUALITY: u8 = 40;
const PREVIEW_MAX_QUALITY: u8 = 95;
const SMALL_PASSTHROUGH_BYTES: usize = 32 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PreviewSpec {
    pub max_dim: u32,
    pub quality: u8,
}

impl PreviewSpec {
    pub fn from_query(w: Option<&str>, q: Option<&str>) -> Option<Self> {
        let raw_w = w?.trim().parse::<u32>().ok()?;
        if raw_w == 0 {
            return None;
        }
        let max_dim = raw_w.clamp(PREVIEW_MIN_DIM, PREVIEW_MAX_DIM);
        let quality = q
            .and_then(|s| s.trim().parse::<u8>().ok())
            .unwrap_or(PREVIEW_DEFAULT_QUALITY)
            .clamp(PREVIEW_MIN_QUALITY, PREVIEW_MAX_QUALITY);
        Some(Self { max_dim, quality })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ThumbCacheKey {
    path: PathBuf,
    mtime_ns: u128,
    size: u64,
    max_dim: u32,
    quality: u8,
}

#[derive(Default)]
struct ThumbCache {
    map: HashMap<ThumbCacheKey, (&'static str, Vec<u8>)>,
    order: VecDeque<ThumbCacheKey>,
    total_bytes: usize,
}

impl ThumbCache {
    fn get(&mut self, key: &ThumbCacheKey) -> Option<(&'static str, Vec<u8>)> {
        self.map.get(key).cloned()
    }

    fn insert(&mut self, key: ThumbCacheKey, mime: &'static str, bytes: Vec<u8>) {
        if bytes.len() > MAX_THUMB_CACHE_BYTES / 2 {
            return;
        }
        if let Some((_, old)) = self.map.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(old.len());
            self.order.retain(|k| k != &key);
        }
        while self.total_bytes + bytes.len() > MAX_THUMB_CACHE_BYTES {
            let Some(evict) = self.order.pop_front() else {
                break;
            };
            if let Some((_, removed)) = self.map.remove(&evict) {
                self.total_bytes = self.total_bytes.saturating_sub(removed.len());
            }
        }
        self.total_bytes += bytes.len();
        self.order.push_back(key.clone());
        self.map.insert(key, (mime, bytes));
    }
}

fn thumb_cache() -> &'static Mutex<ThumbCache> {
    static CACHE: OnceLock<Mutex<ThumbCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(ThumbCache::default()))
}

const EXTRACT_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"];
const SERVE_EXTS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageSender {
    User,
    Agent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatImage {
    pub path: String,
    pub url: String,
    pub filename: String,
    pub sender: ImageSender,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabImagesResult {
    pub tab: String,
    pub total: usize,
    pub user_count: usize,
    pub agent_count: usize,
    pub images: Vec<ChatImage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServeError {
    NotFound,
    Forbidden(String),
}

#[derive(Default)]
struct Registry {
    tab_roots: Vec<PathBuf>,
    transcript_files: Vec<PathBuf>,
    transcript_set: HashSet<PathBuf>,
}

fn registry() -> &'static RwLock<Registry> {
    static REG: OnceLock<RwLock<Registry>> = OnceLock::new();
    REG.get_or_init(|| RwLock::new(Registry::default()))
}

pub fn mime_for_ext(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "bmp" => Some("image/bmp"),
        _ => None,
    }
}

pub fn mime_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?;
    mime_for_ext(ext)
}

fn has_extract_ext(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    EXTRACT_EXTS
        .iter()
        .any(|ext| lower.ends_with(&format!(".{ext}")))
}

fn has_serve_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SERVE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn percent_encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    for &b in s.as_bytes() {
        let keep = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if keep {
            out.push(b as char);
        } else {
            out.push('%');
            const HEX: &[u8; 16] = b"0123456789ABCDEF";
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

pub fn image_url(path: &str) -> String {
    format!("/api/chat-image?path={}", percent_encode_query(path))
}

fn trim_trailing_punct(s: &str) -> &str {
    s.trim_end_matches(|c: char| {
        matches!(
            c,
            '.' | ',' | ')' | ']' | '}' | ';' | ':' | '!' | '?' | '"' | '\'' | '`' | '>'
        )
    })
}

fn normalize_file_uri(raw: &str) -> Option<String> {
    let rest = raw
        .strip_prefix("file://localhost/")
        .map(|r| format!("/{r}"))
        .or_else(|| raw.strip_prefix("file://").map(str::to_string))?;
    let decoded = percent_decode(&rest);
    // Convert file:///C:/Users/... to C:/Users/...
    let bytes = decoded.as_bytes();
    if bytes.len() >= 4
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
        && (bytes[3] == b'/' || bytes[3] == b'\\')
    {
        Some(decoded[1..].to_string())
    } else {
        Some(decoded)
    }
}

fn normalize_candidate(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let low = s.to_ascii_lowercase();
    if low.starts_with("http://")
        || low.starts_with("https://")
        || low.starts_with("data:")
        || low.starts_with("mailto:")
        || low.starts_with("ftp://")
        || s.starts_with("//")
    {
        return None;
    }
    let cleaned = if low.starts_with("file://") {
        let trimmed = trim_trailing_punct(s);
        normalize_file_uri(trimmed)?
    } else {
        let stripped = s
            .trim_start_matches(['<', '"', '\'', '`'])
            .trim_end_matches(['>', '"', '\'', '`']);
        trim_trailing_punct(stripped).to_string()
    };
    let unescaped = if cleaned.contains("\\ ") {
        cleaned.replace("\\ ", " ")
    } else {
        cleaned
    };
    if unescaped.is_empty() || unescaped.contains('\0') {
        return None;
    }
    let is_posix = unescaped.starts_with('/') && !unescaped.starts_with("//");
    let ub = unescaped.as_bytes();
    let is_win = ub.len() >= 4
        && ub[0].is_ascii_alphabetic()
        && ub[1] == b':'
        && (ub[2] == b'\\' || ub[2] == b'/');
    if !is_posix && !is_win {
        return None;
    }
    if !has_extract_ext(&unescaped) {
        return None;
    }
    Some(unescaped)
}

fn push_unique(out: &mut Vec<String>, seen: &mut HashSet<String>, cand: &str) {
    if let Some(norm) = normalize_candidate(cand) {
        if seen.insert(norm.clone()) {
            out.push(norm);
        }
    }
}

fn is_win_drive_at(bytes: &[u8], i: usize) -> bool {
    i + 2 < bytes.len()
        && bytes[i].is_ascii_alphabetic()
        && bytes[i + 1] == b':'
        && (bytes[i + 2] == b'\\' || bytes[i + 2] == b'/')
}

fn valid_boundary_before(bytes: &[u8], i: usize) -> bool {
    if i == 0 {
        return true;
    }
    let prev = bytes[i - 1];
    matches!(
        prev,
        b' ' | b'\t'
            | b'\n'
            | b'\r'
            | b'('
            | b'['
            | b'{'
            | b'<'
            | b'"'
            | b'\''
            | b'`'
            | b'='
            | b':'
            | b','
            | b';'
    )
}

fn line_has_any_extract_ext(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 4 {
        return false;
    }
    for (i, &c) in b.iter().enumerate() {
        if c != b'.' {
            continue;
        }
        let rest = &b[i + 1..];
        for ext in EXTRACT_EXTS {
            let eb = ext.as_bytes();
            if rest.len() >= eb.len() && rest[..eb.len()].eq_ignore_ascii_case(eb) {
                return true;
            }
        }
    }
    false
}

/// Extract unique local image file paths mentioned in chat/transcript text.
///
/// Handles:
/// - Markdown images `![alt](/path/to/img.png)` and `![alt](file:///path/to/img.png)`
/// - Markdown links `[label](/path/to/img.png)`
/// - `file:///...` URIs
/// - Quoted paths containing spaces (`"/path/with space.png"`, `'/path.jpg'`, `` `/path.png` ``)
/// - Bare absolute POSIX paths (`/.../foo.png`, including `\ ` escaped spaces)
/// - Windows paths (`C:\...\foo.png` and `C:/...\foo.png`)
/// - Skips `http://`, `https://`, `data:`, and non-image extensions.
pub fn extract_image_paths(text: &str) -> Vec<String> {
    if text.is_empty() || !line_has_any_extract_ext(text) {
        return vec![];
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut i = 0;

    while i < n {
        // 1. Skip remote URLs completely so their path segments are never matched as POSIX paths.
        if bytes[i..].starts_with(b"http://")
            || bytes[i..].starts_with(b"https://")
            || bytes[i..].starts_with(b"HTTP://")
            || bytes[i..].starts_with(b"HTTPS://")
        {
            while i < n
                && !matches!(
                    bytes[i],
                    b' ' | b'\t' | b'\n' | b'\r' | b')' | b']' | b'>' | b'"' | b'\'' | b'`'
                )
            {
                i += 1;
            }
            continue;
        }

        // 2. Markdown image or link: ![alt](target) or [label](target)
        if bytes[i] == b'[' || (bytes[i] == b'!' && i + 1 < n && bytes[i + 1] == b'[') {
            let bracket_start = if bytes[i] == b'!' { i + 1 } else { i };
            if let Some(rel_close) = text[bracket_start + 1..].find(']') {
                let close = bracket_start + 1 + rel_close;
                if close + 1 < n && bytes[close + 1] == b'(' {
                    let target_start = close + 2;
                    if let Some(rel_end) = text[target_start..].find(')') {
                        let target_end = target_start + rel_end;
                        let raw_target = text[target_start..target_end].trim();
                        if !raw_target.contains('\n') {
                            let target = if let Some(inner) = raw_target.strip_prefix('<') {
                                inner.split('>').next().unwrap_or(raw_target)
                            } else if let Some((path_part, _title)) = raw_target.split_once(" \"") {
                                path_part.trim()
                            } else if let Some((path_part, _title)) = raw_target.split_once(" '") {
                                path_part.trim()
                            } else {
                                raw_target
                            };
                            if normalize_candidate(target).is_some() {
                                push_unique(&mut out, &mut seen, target);
                                i = target_end + 1;
                                continue;
                            }
                        }
                    }
                }
            }
        }

        // 3. file:// URI
        if i + 7 < n && bytes[i..i + 7].eq_ignore_ascii_case(b"file://") {
            let start = i;
            i += 7;
            while i < n
                && !matches!(
                    bytes[i],
                    b' ' | b'\t' | b'\n' | b'\r' | b')' | b']' | b'>' | b'"' | b'\'' | b'`'
                )
            {
                i += 1;
            }
            push_unique(&mut out, &mut seen, &text[start..i]);
            continue;
        }

        // 4. Quoted path (allows spaces inside quotes/backticks)
        if matches!(bytes[i], b'"' | b'\'' | b'`') {
            let q = bytes[i];
            let inner_start = i + 1;
            if inner_start < n
                && (bytes[inner_start] == b'/' || is_win_drive_at(bytes, inner_start))
            {
                if let Some(rel_end) = text[inner_start..].find(q as char) {
                    let inner_end = inner_start + rel_end;
                    let candidate = &text[inner_start..inner_end];
                    if !candidate.contains('\n') && normalize_candidate(candidate).is_some() {
                        push_unique(&mut out, &mut seen, candidate);
                        i = inner_end + 1;
                        continue;
                    }
                }
            }
        }

        // 5. Bare absolute POSIX path (/.../img.ext)
        if bytes[i] == b'/' && valid_boundary_before(bytes, i) {
            if i + 1 < n && bytes[i + 1] == b'/' {
                // Skip protocol-relative URLs like //cdn.example.com/a.png
                while i < n && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                continue;
            }
            let start = i;
            i += 1;
            while i < n {
                if bytes[i] == b'\\' && i + 1 < n && bytes[i + 1] == b' ' {
                    // Backslash-escaped space on macOS/POSIX
                    i += 2;
                    continue;
                }
                if matches!(
                    bytes[i],
                    b' ' | b'\t' | b'\n' | b'\r' | b'"' | b'\'' | b'`' | b'<' | b'>' | b'|'
                ) {
                    break;
                }
                i += 1;
            }
            push_unique(&mut out, &mut seen, &text[start..i]);
            continue;
        }

        // 6. Bare Windows path (C:\...\img.ext or C:/...\img.ext)
        if is_win_drive_at(bytes, i) && valid_boundary_before(bytes, i) {
            let start = i;
            i += 3;
            while i < n
                && !matches!(
                    bytes[i],
                    b' ' | b'\t' | b'\n' | b'\r' | b'"' | b'\'' | b'`' | b'<' | b'>' | b'|'
                )
            {
                i += 1;
            }
            push_unique(&mut out, &mut seen, &text[start..i]);
            continue;
        }

        // Advance to next UTF-8 char boundary
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }

    out
}

fn hard_denied_dirs() -> Vec<PathBuf> {
    let mut homes = vec![crate::config::home_dir()];
    if let Some(real) = real_user_home() {
        if !homes.contains(&real) {
            homes.push(real);
        }
    }
    let rels = [
        ".ssh",
        ".aws",
        ".gnupg",
        ".config/gh",
        ".config/gcloud",
        ".kube",
        ".docker",
        ".azure",
        ".password-store",
        "Library/Keychains",
        "Library/Cookies",
    ];
    let mut dirs = Vec::new();
    for h in homes {
        for r in rels {
            dirs.push(crate::guard::canon(&h.join(r)));
        }
    }
    dirs.push(crate::guard::canon(Path::new("/Volumes/Private")));
    dirs.push(crate::guard::canon(Path::new("/Library/Keychains")));
    dirs.push(crate::guard::canon(Path::new("/private/var/db")));
    dirs
}

fn real_user_home() -> Option<PathBuf> {
    #[cfg(test)]
    {
        None
    }
    #[cfg(not(test))]
    {
        let h = crate::config::home_dir();
        if !h.to_string_lossy().contains("/.godterm/accounts/") {
            return Some(h);
        }
        #[cfg(target_os = "macos")]
        {
            let user = std::env::var("USER")
                .ok()
                .filter(|u| !u.is_empty())
                .or_else(|| {
                    let out = std::process::Command::new("id").arg("-un").output().ok()?;
                    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    (!s.is_empty()).then_some(s)
                })?;
            let out = std::process::Command::new("dscl")
                .args([".", "-read", &format!("/Users/{user}"), "NFSHomeDirectory"])
                .output()
                .ok()?;
            let txt = String::from_utf8_lossy(&out.stdout);
            let path = txt.split_whitespace().nth(1)?.trim();
            if !path.is_empty() {
                return Some(PathBuf::from(path));
            }
        }
        Some(crate::qwen4::discovery_home())
    }
}

pub fn base_allowed_roots() -> Vec<PathBuf> {
    let mut roots = vec![
        crate::assistant_images::uploads_dir(),
        crate::assistant_images::dir(),
        crate::config::app_home().join("assistant").join("images"),
        crate::config::app_home().join("assistant").join("uploads"),
        crate::config::app_home().join("accounts"),
        std::env::temp_dir(),
    ];
    #[cfg(unix)]
    {
        roots.push(PathBuf::from("/tmp"));
    }
    if let Some(real) = real_user_home() {
        roots.push(real.join(".godterm").join("assistant").join("images"));
        roots.push(real.join(".godterm").join("assistant").join("uploads"));
        roots.push(real.join(".godterm").join("accounts"));
    }
    roots
}

pub fn register_tab_roots(roots: impl IntoIterator<Item = PathBuf>) {
    let mut dedup = Vec::new();
    let mut seen = HashSet::new();
    for r in roots {
        let c = crate::guard::canon(&r);
        if c.parent().is_none() {
            continue;
        }
        if seen.insert(c.clone()) {
            dedup.push(c);
        }
    }
    if let Ok(mut reg) = registry().write() {
        reg.tab_roots = dedup;
    }
}

fn is_under_home_or_temp(canon: &Path) -> bool {
    let mut bases = vec![crate::guard::canon(&std::env::temp_dir())];
    #[cfg(unix)]
    bases.push(crate::guard::canon(Path::new("/tmp")));
    bases.push(crate::guard::canon(&crate::config::home_dir()));
    if let Some(real) = real_user_home() {
        bases.push(crate::guard::canon(&real));
    }
    bases
        .iter()
        .any(|b| b.parent().is_some() && canon.starts_with(b))
}

fn resolve_input_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err("empty or invalid image path".into());
    }
    let decoded = if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("file://") {
        normalize_file_uri(trimmed).ok_or_else(|| "invalid file URI".to_string())?
    } else {
        percent_decode(trimmed)
    };
    let low = decoded.to_ascii_lowercase();
    if low.starts_with("http://") || low.starts_with("https://") || low.starts_with("data:") {
        return Err("remote URLs are not served as local chat images".into());
    }
    let expanded = if let Some(rest) = decoded.strip_prefix("~/") {
        real_user_home()
            .unwrap_or_else(crate::config::home_dir)
            .join(rest)
    } else {
        PathBuf::from(&decoded)
    };
    Ok(expanded)
}

/// Register an image path explicitly mentioned in a tab transcript or assistant message,
/// provided it exists, is a valid raster image under the user's home or temp directory,
/// and is NOT in `guard::denied`.
pub fn register_transcript_image(raw: &str) -> Option<PathBuf> {
    let path = resolve_input_path(raw).ok()?;
    if !has_serve_ext(&path) {
        return None;
    }
    if crate::guard::resolve_outside_vault(&path).is_err() {
        return None;
    }
    let canon = fs::canonicalize(&path).ok()?;
    if !has_serve_ext(&canon) {
        return None;
    }
    let md = fs::metadata(&canon).ok()?;
    if !md.is_file() || md.len() == 0 || md.len() > MAX_IMAGE_BYTES {
        return None;
    }
    if hard_denied_dirs().iter().any(|d| canon.starts_with(d)) {
        return None;
    }
    if !is_under_home_or_temp(&canon) {
        return None;
    }
    let base = base_allowed_roots();
    if crate::guard::denied(&canon, &base).is_some() {
        return None;
    }
    if let Ok(mut reg) = registry().write() {
        if reg.transcript_set.insert(canon.clone()) {
            if reg.transcript_files.len() >= MAX_REGISTERED_FILES {
                if let Some(old) = reg.transcript_files.first().cloned() {
                    reg.transcript_files.remove(0);
                    reg.transcript_set.remove(&old);
                }
            }
            reg.transcript_files.push(canon.clone());
        }
    }
    Some(canon)
}

pub fn register_images_in_text(text: &str) {
    for p in extract_image_paths(text) {
        let _ = register_transcript_image(&p);
    }
}

pub fn web_allowed_roots() -> Vec<PathBuf> {
    let mut roots = base_allowed_roots();
    if let Ok(reg) = registry().read() {
        roots.extend(reg.tab_roots.iter().cloned());
        roots.extend(reg.transcript_files.iter().cloned());
    }
    roots
}

/// Strictly validate a local image file path against `allowed_roots` and `guard::denied`.
pub fn validate_image_path(raw: &str, allowed_roots: &[PathBuf]) -> Result<PathBuf, String> {
    validate_image_path_detailed(raw, allowed_roots).map_err(|e| match e {
        ServeError::NotFound => "image file not found".into(),
        ServeError::Forbidden(msg) => msg,
    })
}

fn validate_image_path_detailed(
    raw: &str,
    allowed_roots: &[PathBuf],
) -> Result<PathBuf, ServeError> {
    let path = resolve_input_path(raw).map_err(ServeError::Forbidden)?;

    if !has_serve_ext(&path) {
        return Err(ServeError::Forbidden(
            "unsupported image extension (allowed: png, jpg, jpeg, gif, webp, bmp)".into(),
        ));
    }

    if let Err(why) = crate::guard::resolve_outside_vault(&path) {
        return Err(ServeError::Forbidden(why));
    }

    let canon = fs::canonicalize(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            ServeError::NotFound
        } else {
            ServeError::Forbidden(format!("cannot access image: {e}"))
        }
    })?;

    if !has_serve_ext(&canon) {
        return Err(ServeError::Forbidden(
            "resolved target does not have an allowed image extension".into(),
        ));
    }

    if hard_denied_dirs().iter().any(|d| canon.starts_with(d)) {
        return Err(ServeError::Forbidden(
            "access to private directory is forbidden".into(),
        ));
    }

    let md = fs::metadata(&canon).map_err(|_| ServeError::NotFound)?;
    if !md.is_file() {
        return Err(ServeError::Forbidden("path is not a regular file".into()));
    }
    let len = md.len();
    if len == 0 {
        return Err(ServeError::Forbidden("image file is empty".into()));
    }
    if len > MAX_IMAGE_BYTES {
        return Err(ServeError::Forbidden(
            "image exceeds 25 MB size limit".into(),
        ));
    }

    let mut canon_roots: Vec<PathBuf> = Vec::with_capacity(allowed_roots.len());
    for r in allowed_roots {
        let cr = crate::guard::canon(r);
        if cr.parent().is_none() {
            // Never allow filesystem root `/` as an allowed root.
            continue;
        }
        canon_roots.push(cr);
    }

    if let Some(why) = crate::guard::denied(&canon, &canon_roots) {
        return Err(ServeError::Forbidden(why));
    }

    let inside_root = canon_roots.iter().any(|r| {
        if r.is_file() {
            canon == *r
        } else {
            canon.starts_with(r)
        }
    });
    if !inside_root {
        return Err(ServeError::Forbidden(
            "image path is outside allowed directories".into(),
        ));
    }

    Ok(canon)
}

fn encode_preview_image(
    raw_bytes: &[u8],
    orig_mime: &'static str,
    spec: PreviewSpec,
) -> (&'static str, Vec<u8>) {
    use image::codecs::jpeg::JpegEncoder;
    use image::{ImageDecoder, ImageReader, Rgb, RgbImage};

    let Ok(reader) = ImageReader::new(Cursor::new(raw_bytes)).with_guessed_format() else {
        return (orig_mime, raw_bytes.to_vec());
    };
    let Ok(mut decoder) = reader.into_decoder() else {
        return (orig_mime, raw_bytes.to_vec());
    };
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let Ok(mut img) = image::DynamicImage::from_decoder(decoder) else {
        return (orig_mime, raw_bytes.to_vec());
    };
    img.apply_orientation(orientation);

    let (w, h) = (img.width(), img.height());
    let needs_resize = w > spec.max_dim || h > spec.max_dim;
    if !needs_resize && raw_bytes.len() <= SMALL_PASSTHROUGH_BYTES {
        return (orig_mime, raw_bytes.to_vec());
    }

    let resized = if needs_resize {
        img.thumbnail(spec.max_dim, spec.max_dim)
    } else {
        img
    };

    let rgb: RgbImage = if resized.color().has_alpha() {
        let rgba = resized.to_rgba8();
        let (rw, rh) = rgba.dimensions();
        // Composite semi-transparent pixels over dark neutral charcoal so dark-mode previews stay crisp.
        const BG: [u16; 3] = [22, 22, 26];
        RgbImage::from_fn(rw, rh, |x, y| {
            let p = rgba.get_pixel(x, y).0;
            let a = p[3] as u16;
            if a == 255 {
                Rgb([p[0], p[1], p[2]])
            } else if a == 0 {
                Rgb([BG[0] as u8, BG[1] as u8, BG[2] as u8])
            } else {
                let inv = 255 - a;
                let r = ((p[0] as u16 * a + BG[0] * inv + 127) / 255) as u8;
                let g = ((p[1] as u16 * a + BG[1] * inv + 127) / 255) as u8;
                let b = ((p[2] as u16 * a + BG[2] * inv + 127) / 255) as u8;
                Rgb([r, g, b])
            }
        })
    } else {
        resized.to_rgb8()
    };

    let mut out = Vec::with_capacity((raw_bytes.len() / 8).clamp(4096, 131_072));
    let mut enc = JpegEncoder::new_with_quality(&mut out, spec.quality);
    if enc.encode_image(&rgb).is_err() {
        return (orig_mime, raw_bytes.to_vec());
    }
    if !needs_resize && out.len() >= raw_bytes.len() {
        return (orig_mime, raw_bytes.to_vec());
    }
    ("image/jpeg", out)
}

#[cfg(test)]
pub fn read_for_web(raw_query_param: &str) -> Result<(&'static str, Vec<u8>), ServeError> {
    read_for_web_preview(raw_query_param, None)
}

pub fn read_for_web_preview(
    raw_query_param: &str,
    preview: Option<PreviewSpec>,
) -> Result<(&'static str, Vec<u8>), ServeError> {
    let decoded = percent_decode(raw_query_param);
    let roots = web_allowed_roots();
    let canon = validate_image_path_detailed(&decoded, &roots)?;
    let mime = mime_for_path(&canon)
        .ok_or_else(|| ServeError::Forbidden("unsupported image type".into()))?;
    let Some(spec) = preview else {
        let bytes = fs::read(&canon).map_err(|_| ServeError::NotFound)?;
        return Ok((mime, bytes));
    };

    let md = fs::metadata(&canon).map_err(|_| ServeError::NotFound)?;
    let mtime_ns = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let cache_key = ThumbCacheKey {
        path: canon.clone(),
        mtime_ns,
        size: md.len(),
        max_dim: spec.max_dim,
        quality: spec.quality,
    };

    if let Ok(mut cache) = thumb_cache().lock() {
        if let Some(hit) = cache.get(&cache_key) {
            return Ok(hit);
        }
    }

    let raw_bytes = fs::read(&canon).map_err(|_| ServeError::NotFound)?;
    let (out_mime, out_bytes) = encode_preview_image(&raw_bytes, mime, spec);

    if let Ok(mut cache) = thumb_cache().lock() {
        cache.insert(cache_key, out_mime, out_bytes.clone());
    }

    Ok((out_mime, out_bytes))
}

struct RawHit {
    path: String,
    sender: ImageSender,
    timestamp: Option<String>,
    caption: Option<String>,
}

fn short_caption(text: &str, path: &str) -> Option<String> {
    let cleaned = text.replace(path, "").replace("file://", "");
    let compact: String = cleaned
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("```"))
        .collect::<Vec<_>>()
        .join(" ");
    let compact = compact
        .trim_matches(|c: char| matches!(c, '`' | '"' | '\'' | '(' | ')' | '[' | ']' | '!'))
        .trim();
    if compact.is_empty() {
        return None;
    }
    let mut chars = compact.chars();
    let head: String = chars.by_ref().take(100).collect();
    if chars.next().is_some() {
        Some(format!("{}…", head.trim_end()))
    } else {
        Some(head)
    }
}

fn collect_hits_from_text(
    hits: &mut Vec<RawHit>,
    text: &str,
    sender: ImageSender,
    timestamp: &Option<String>,
) {
    if !line_has_any_extract_ext(text) {
        return;
    }
    for p in extract_image_paths(text) {
        hits.push(RawHit {
            caption: short_caption(text, &p),
            path: p,
            sender,
            timestamp: timestamp.clone(),
        });
    }
}

fn collect_strings_in_value(val: &Value, out: &mut Vec<String>) {
    match val {
        Value::String(s) => {
            if line_has_any_extract_ext(s) {
                out.push(s.clone());
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_strings_in_value(item, out);
            }
        }
        Value::Object(map) => {
            for (_, v) in map {
                collect_strings_in_value(v, out);
            }
        }
        _ => {}
    }
}

fn extract_timestamp(v: &Value) -> Option<String> {
    for k in ["timestamp", "ts", "created_at", "time"] {
        if let Some(s) = v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()) {
            return Some(s.to_string());
        }
    }
    None
}

fn scan_claude_full(path: &Path) -> Vec<RawHit> {
    let Ok(f) = fs::File::open(path) else {
        return vec![];
    };
    let mut hits = Vec::new();
    let mut reader = BufReader::new(f);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        let line = String::from_utf8_lossy(&buf);
        if !line_has_any_extract_ext(&line) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let ts = extract_timestamp(&v);
        match v.get("type").and_then(Value::as_str) {
            Some("user") => {
                if v.get("isMeta").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                let content = &v["message"]["content"];
                match content {
                    Value::String(s) => {
                        collect_hits_from_text(&mut hits, s, ImageSender::User, &ts)
                    }
                    Value::Array(arr) => {
                        for b in arr {
                            match b.get("type").and_then(Value::as_str) {
                                Some("tool_result") => {
                                    let mut strs = Vec::new();
                                    collect_strings_in_value(&b["content"], &mut strs);
                                    for s in strs {
                                        collect_hits_from_text(
                                            &mut hits,
                                            &s,
                                            ImageSender::Agent,
                                            &ts,
                                        );
                                    }
                                }
                                Some("text") => {
                                    if let Some(s) = b.get("text").and_then(Value::as_str) {
                                        collect_hits_from_text(
                                            &mut hits,
                                            s,
                                            ImageSender::User,
                                            &ts,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            Some("assistant") => {
                let content = &v["message"]["content"];
                match content {
                    Value::String(s) => {
                        collect_hits_from_text(&mut hits, s, ImageSender::Agent, &ts)
                    }
                    Value::Array(arr) => {
                        for b in arr {
                            match b.get("type").and_then(Value::as_str) {
                                Some("text") => {
                                    if let Some(s) = b.get("text").and_then(Value::as_str) {
                                        collect_hits_from_text(
                                            &mut hits,
                                            s,
                                            ImageSender::Agent,
                                            &ts,
                                        );
                                    }
                                }
                                Some("tool_use") => {
                                    let mut strs = Vec::new();
                                    collect_strings_in_value(&b["input"], &mut strs);
                                    for s in strs {
                                        collect_hits_from_text(
                                            &mut hits,
                                            &s,
                                            ImageSender::Agent,
                                            &ts,
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            Some("attachment") | Some("queue-operation") => {
                let mut strs = Vec::new();
                collect_strings_in_value(&v, &mut strs);
                for s in strs {
                    collect_hits_from_text(&mut hits, &s, ImageSender::User, &ts);
                }
            }
            _ => {}
        }
    }
    hits
}

fn scan_grok_full(path: &Path) -> Vec<RawHit> {
    let Ok(f) = fs::File::open(path) else {
        return vec![];
    };
    let mut hits = Vec::new();
    let mut reader = BufReader::new(f);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        if reader.read_until(b'\n', &mut buf).unwrap_or(0) == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&buf);
        if !line_has_any_extract_ext(&line) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let ts = extract_timestamp(&v);
        match v.get("type").and_then(Value::as_str) {
            Some("user") => {
                if v.get("synthetic_reason")
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.is_empty())
                {
                    continue;
                }
                let mut strs = Vec::new();
                collect_strings_in_value(&v["content"], &mut strs);
                for s in strs {
                    collect_hits_from_text(&mut hits, &s, ImageSender::User, &ts);
                }
            }
            Some("assistant") | Some("tool") => {
                let mut strs = Vec::new();
                collect_strings_in_value(&v["content"], &mut strs);
                collect_strings_in_value(&v["tool_calls"], &mut strs);
                for s in strs {
                    collect_hits_from_text(&mut hits, &s, ImageSender::Agent, &ts);
                }
            }
            _ => {}
        }
    }
    hits
}

fn scan_antigravity_full(path: &Path) -> Vec<RawHit> {
    let Ok(f) = fs::File::open(path) else {
        return vec![];
    };
    let mut hits = Vec::new();
    let mut reader = BufReader::new(f);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        if reader.read_until(b'\n', &mut buf).unwrap_or(0) == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&buf);
        if !line_has_any_extract_ext(&line) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let ts = extract_timestamp(&v);
        match v.get("type").and_then(Value::as_str) {
            Some("USER_INPUT") => {
                if let Some(raw) = v["content"].as_str() {
                    let clean =
                        crate::antigravity::user_text(raw).unwrap_or_else(|| raw.to_string());
                    collect_hits_from_text(&mut hits, &clean, ImageSender::User, &ts);
                }
            }
            Some("PLANNER_RESPONSE") | Some("TOOL_RESPONSE") | Some("TOOL_CALL") => {
                let mut strs = Vec::new();
                collect_strings_in_value(&v["content"], &mut strs);
                collect_strings_in_value(&v["tool_calls"], &mut strs);
                for s in strs {
                    collect_hits_from_text(&mut hits, &s, ImageSender::Agent, &ts);
                }
            }
            _ => {}
        }
    }
    hits
}

fn scan_codex_full(path: &Path) -> Vec<RawHit> {
    let Ok(f) = fs::File::open(path) else {
        return vec![];
    };
    let mut hits = Vec::new();
    let mut reader = BufReader::new(f);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        if reader.read_until(b'\n', &mut buf).unwrap_or(0) == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&buf);
        if !line_has_any_extract_ext(&line) {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let ts = extract_timestamp(&v);
        let ty = v.get("type").and_then(Value::as_str).unwrap_or("");
        let p = &v["payload"];
        let pty = p.get("type").and_then(Value::as_str).unwrap_or("");
        match (ty, pty) {
            ("event_msg", "user_message") => {
                if let Some(msg) = p.get("message").and_then(Value::as_str) {
                    collect_hits_from_text(&mut hits, msg, ImageSender::User, &ts);
                }
            }
            ("response_item", "message")
                if p.get("role").and_then(Value::as_str) == Some("user") =>
            {
                let mut strs = Vec::new();
                collect_strings_in_value(&p["content"], &mut strs);
                for s in strs {
                    collect_hits_from_text(&mut hits, &s, ImageSender::User, &ts);
                }
            }
            ("event_msg", "agent_message") | ("event_msg", "task_complete") => {
                let mut strs = Vec::new();
                collect_strings_in_value(p, &mut strs);
                for s in strs {
                    collect_hits_from_text(&mut hits, &s, ImageSender::Agent, &ts);
                }
            }
            ("response_item", _) => {
                let mut strs = Vec::new();
                collect_strings_in_value(p, &mut strs);
                for s in strs {
                    collect_hits_from_text(&mut hits, &s, ImageSender::Agent, &ts);
                }
            }
            _ => {}
        }
    }
    hits
}

fn scan_rich_turns(turns: &[crate::handoff::RichTurn]) -> Vec<RawHit> {
    let mut hits = Vec::new();
    for t in turns {
        if !t.user.is_empty() {
            collect_hits_from_text(&mut hits, &t.user, ImageSender::User, &None);
        }
        if let Some(a) = &t.assistant {
            collect_hits_from_text(&mut hits, a, ImageSender::Agent, &None);
        }
        for tc in &t.tool_calls {
            if let Some(d) = &tc.detail {
                collect_hits_from_text(&mut hits, d, ImageSender::Agent, &None);
            }
        }
    }
    hits
}

fn scan_screen_fallback(screen_text: &str) -> Vec<RawHit> {
    let mut hits = Vec::new();
    for line in screen_text.lines() {
        if !line_has_any_extract_ext(line) {
            continue;
        }
        let trimmed = line.trim_start();
        let sender = if trimmed.starts_with('❯') || trimmed.starts_with("> ") {
            ImageSender::User
        } else {
            ImageSender::Agent
        };
        collect_hits_from_text(&mut hits, line, sender, &None);
    }
    hits
}

fn format_mtime(t: SystemTime) -> String {
    let dt: chrono::DateTime<chrono::Utc> = t.into();
    dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// Extract, validate, and deduplicate all shared images from a tab's full transcript
/// (and optional queued prompts / screen fallback).
pub fn collect_tab_images(
    tab_id: &str,
    harness: Harness,
    transcript_path: Option<&Path>,
    opencode_turns: Option<&[crate::handoff::RichTurn]>,
    queued_prompts: &[String],
    screen_text: Option<&str>,
    extra_roots: &[PathBuf],
    sender_filter: Option<&str>,
) -> TabImagesResult {
    let mut raw_hits: Vec<RawHit> = if let Some(path) = transcript_path {
        match harness {
            Harness::Claude | Harness::Qwen => scan_claude_full(path),
            Harness::Grok => scan_grok_full(path),
            Harness::Antigravity => scan_antigravity_full(path),
            Harness::Codex => scan_codex_full(path),
            Harness::Cursor => {
                let page = crate::handoff::read_rich_turns_page(harness, path, 0, 80);
                scan_rich_turns(&page.turns)
            }
            Harness::OpenCode => {
                let turns = crate::handoff::read_opencode_rich(path, None, None);
                scan_rich_turns(&turns)
            }
        }
    } else if let Some(turns) = opencode_turns {
        scan_rich_turns(turns)
    } else {
        Vec::new()
    };

    for q in queued_prompts {
        collect_hits_from_text(&mut raw_hits, q, ImageSender::User, &None);
    }

    if (transcript_path.is_none() || raw_hits.is_empty()) && screen_text.is_some() {
        if let Some(sc) = screen_text {
            raw_hits.extend(scan_screen_fallback(sc));
        }
    }

    // Build validation roots: base roots + open tab roots + explicit transcript images under home/temp
    let mut allowed = base_allowed_roots();
    allowed.extend(extra_roots.iter().cloned());
    for hit in &raw_hits {
        if let Some(canon) = register_transcript_image(&hit.path) {
            allowed.push(canon);
        }
    }

    let mut by_canon: HashMap<PathBuf, usize> = HashMap::new();
    let mut all_images: Vec<ChatImage> = Vec::new();

    for hit in raw_hits {
        let Ok(canon) = validate_image_path(&hit.path, &allowed) else {
            continue;
        };
        if by_canon.contains_key(&canon) {
            continue;
        }
        let Ok(md) = fs::metadata(&canon) else {
            continue;
        };
        let size_bytes = md.len();
        let timestamp = hit
            .timestamp
            .or_else(|| md.modified().ok().map(format_mtime));
        let path_str = canon.to_string_lossy().into_owned();
        let filename = canon
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path_str.clone());
        let idx = all_images.len();
        by_canon.insert(canon, idx);
        all_images.push(ChatImage {
            url: image_url(&path_str),
            path: path_str,
            filename,
            sender: hit.sender,
            timestamp,
            caption: hit.caption,
            size_bytes,
        });
    }

    let total = all_images.len();
    let user_count = all_images
        .iter()
        .filter(|i| i.sender == ImageSender::User)
        .count();
    let agent_count = all_images
        .iter()
        .filter(|i| i.sender == ImageSender::Agent)
        .count();

    let images = match sender_filter
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("user") => all_images
            .into_iter()
            .filter(|i| i.sender == ImageSender::User)
            .collect(),
        Some("agent") | Some("assistant") => all_images
            .into_iter()
            .filter(|i| i.sender == ImageSender::Agent)
            .collect(),
        _ => all_images,
    };

    TabImagesResult {
        tab: tab_id.to_string(),
        total,
        user_count,
        agent_count,
        images,
    }
}

/// Extract & validate inline images for a single turn text (used by `read_tab` transcript turns).
pub fn inline_images_for_text(text: &str, extra_roots: &[PathBuf]) -> Vec<Value> {
    let paths = extract_image_paths(text);
    if paths.is_empty() {
        return vec![];
    }
    let mut allowed = base_allowed_roots();
    allowed.extend(extra_roots.iter().cloned());
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw in paths {
        if let Some(c) = register_transcript_image(&raw) {
            allowed.push(c);
        }
        if let Ok(canon) = validate_image_path(&raw, &allowed) {
            if seen.insert(canon.clone()) {
                let path_str = canon.to_string_lossy().into_owned();
                let filename = canon
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path_str.clone());
                out.push(serde_json::json!({
                    "path": path_str,
                    "url": image_url(&path_str),
                    "filename": filename,
                }));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn tmp_dir(tag: &str) -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(1);
        let d = std::env::temp_dir().join(format!(
            "gt-chat-images-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    // Minimal valid 1x1 PNG bytes
    const TINY_PNG: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D',
        b'R', 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, b'I', b'D', b'A', b'T', 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, b'I',
        b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82,
    ];

    #[test]
    fn extract_handles_posix_windows_markdown_file_uri_and_punct() {
        let text = concat!(
            "Check this screenshot: /Users/dan/.godterm/assistant/images/20261207-012711-7.jpg.\n",
            "And markdown ![chart](/tmp/out/perf_chart.PNG) plus ![uri](file:///Users/dan/My%20Shot.webp)!\n",
            "Also file:///tmp/render/frame_1.gif, and Windows C:\\Users\\dan\\Pictures\\bug.jpeg;\n",
            "Quoted \"/Users/dan/Screen Shots/screen 1.bmp\" and escaped /tmp/my\\ chart.png.\n",
            "SVG in markdown: ![icon](/tmp/logo.svg).\n",
            "Ignore remote https://example.com/images/remote.png and http://foo.bar/a.jpg and //cdn.site/x.png\n",
            "Ignore non-image /etc/hosts, /tmp/notes.txt, /Users/dan/src/main.rs.\n",
            "Duplicate should be deduped: /tmp/out/perf_chart.PNG"
        );
        let got = extract_image_paths(text);
        assert_eq!(
            got,
            vec![
                "/Users/dan/.godterm/assistant/images/20261207-012711-7.jpg",
                "/tmp/out/perf_chart.PNG",
                "/Users/dan/My Shot.webp",
                "/tmp/render/frame_1.gif",
                "C:\\Users\\dan\\Pictures\\bug.jpeg",
                "/Users/dan/Screen Shots/screen 1.bmp",
                "/tmp/my chart.png",
                "/tmp/logo.svg",
            ]
        );
    }

    #[test]
    fn validate_accepts_safe_images_and_rejects_secrets_traversal_and_bad_exts() {
        let root = tmp_dir("validate");
        let allowed_dir = root.join("project");
        let outside_dir = root.join("outside");
        fs::create_dir_all(&allowed_dir).unwrap();
        fs::create_dir_all(&outside_dir).unwrap();

        let good_png = allowed_dir.join("shot.png");
        let good_jpg = allowed_dir.join("photo.JPG");
        let txt_file = allowed_dir.join("notes.txt");
        let rs_file = allowed_dir.join("lib.rs");
        let svg_file = allowed_dir.join("icon.svg");
        let empty_png = allowed_dir.join("empty.png");
        let outside_png = outside_dir.join("secret.png");

        fs::write(&good_png, TINY_PNG).unwrap();
        fs::write(&good_jpg, &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]).unwrap();
        fs::write(&txt_file, b"hello").unwrap();
        fs::write(&rs_file, b"fn main() {}").unwrap();
        fs::write(&svg_file, b"<svg></svg>").unwrap();
        fs::write(&empty_png, b"").unwrap();
        fs::write(&outside_png, TINY_PNG).unwrap();

        let roots = vec![allowed_dir.clone()];

        // Valid PNG and JPG (plus file:// URI with spaces)
        assert_eq!(
            validate_image_path(&good_png.to_string_lossy(), &roots).unwrap(),
            fs::canonicalize(&good_png).unwrap()
        );
        assert_eq!(
            validate_image_path(&format!("file://{}", good_jpg.to_string_lossy()), &roots).unwrap(),
            fs::canonicalize(&good_jpg).unwrap()
        );

        // Rejects non-image extensions & SVG
        assert!(validate_image_path(&txt_file.to_string_lossy(), &roots).is_err());
        assert!(validate_image_path(&rs_file.to_string_lossy(), &roots).is_err());
        assert!(validate_image_path(&svg_file.to_string_lossy(), &roots).is_err());

        // Rejects empty file & nonexistent file
        assert!(validate_image_path(&empty_png.to_string_lossy(), &roots).is_err());
        assert!(
            validate_image_path(&allowed_dir.join("missing.png").to_string_lossy(), &roots)
                .is_err()
        );

        // Rejects path traversal escaping allowed root
        let traversal = format!("{}/../outside/secret.png", allowed_dir.to_string_lossy());
        assert!(validate_image_path(&traversal, &roots).is_err());

        // Rejects .ssh/id_rsa (and even a fake .png inside .ssh)
        let ssh_key = crate::config::home_dir().join(".ssh/id_rsa");
        assert!(validate_image_path(&ssh_key.to_string_lossy(), &roots).is_err());
        let ssh_dir = root.join(".ssh");
        fs::create_dir_all(&ssh_dir).unwrap();
        let fake_id_rsa = ssh_dir.join("id_rsa.png");
        fs::write(&fake_id_rsa, TINY_PNG).unwrap();
        // `guard::secret_name` rejects `id_rsa*` regardless of directory
        assert!(validate_image_path(&fake_id_rsa.to_string_lossy(), &[ssh_dir]).is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tab_images_extracts_dedups_and_counts_user_and_agent_images() {
        let root = tmp_dir("tab-images");
        let u1 = root.join("user-upload-1.jpg");
        let u2 = root.join("user-upload-2.png");
        let a1 = root.join("agent-chart.png");
        let a2 = root.join("agent-tool-shot.webp");
        let missing = root.join("deleted.png");

        fs::write(&u1, &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]).unwrap();
        fs::write(&u2, TINY_PNG).unwrap();
        fs::write(&a1, TINY_PNG).unwrap();
        fs::write(&a2, b"RIFF\x10\x00\x00\x00WEBPVP8 ").unwrap();

        let tx = root.join("session.jsonl");
        let lines = vec![
            serde_json::json!({
                "type": "user",
                "timestamp": "2026-12-07T01:00:00Z",
                "message": {"content": format!("Look at this bug: {}", u1.display())}
            })
            .to_string(),
            serde_json::json!({
                "type": "assistant",
                "timestamp": "2026-12-07T01:00:10Z",
                "message": {"content": [
                    {"type": "tool_use", "name": "Read", "input": {"file_path": u1.to_string_lossy()}},
                    {"type": "text", "text": format!("I generated ![chart]({}) and missed {}", a1.display(), missing.display())}
                ]}
            })
            .to_string(),
            serde_json::json!({
                "type": "user",
                "timestamp": "2026-12-07T01:00:15Z",
                "message": {"content": [
                    {"type": "tool_result", "content": format!("Saved screenshot to {}", a2.display())}
                ]}
            })
            .to_string(),
            serde_json::json!({
                "type": "user",
                "timestamp": "2026-12-07T01:01:00Z",
                "message": {"content": format!("Here is another one: file://{}", u2.display())}
            })
            .to_string(),
        ];
        fs::write(&tx, lines.join("\n")).unwrap();

        let all = collect_tab_images(
            "t7",
            Harness::Claude,
            Some(&tx),
            None,
            &[],
            None,
            &[root.clone()],
            None,
        );
        assert_eq!(all.tab, "t7");
        assert_eq!(all.total, 4);
        assert_eq!(all.user_count, 2);
        assert_eq!(all.agent_count, 2);
        assert_eq!(all.images.len(), 4);
        // u1 must remain sender=User even though agent later called Read on u1
        assert_eq!(all.images[0].sender, ImageSender::User);
        assert_eq!(all.images[0].filename, "user-upload-1.jpg");
        assert!(all.images[0].url.starts_with("/api/chat-image?path="));
        assert_eq!(all.images[1].sender, ImageSender::Agent);
        assert_eq!(all.images[1].filename, "agent-chart.png");
        assert_eq!(all.images[2].sender, ImageSender::Agent);
        assert_eq!(all.images[2].filename, "agent-tool-shot.webp");
        assert_eq!(all.images[3].sender, ImageSender::User);
        assert_eq!(all.images[3].filename, "user-upload-2.png");

        // Filter by sender=user
        let only_user = collect_tab_images(
            "t7",
            Harness::Claude,
            Some(&tx),
            None,
            &[],
            None,
            &[root.clone()],
            Some("user"),
        );
        assert_eq!(only_user.total, 4);
        assert_eq!(only_user.user_count, 2);
        assert_eq!(only_user.agent_count, 2);
        assert_eq!(only_user.images.len(), 2);
        assert!(only_user
            .images
            .iter()
            .all(|i| i.sender == ImageSender::User));

        // Filter by sender=agent
        let only_agent = collect_tab_images(
            "t7",
            Harness::Claude,
            Some(&tx),
            None,
            &[],
            None,
            &[root.clone()],
            Some("agent"),
        );
        assert_eq!(only_agent.total, 4);
        assert_eq!(only_agent.images.len(), 2);
        assert!(only_agent
            .images
            .iter()
            .all(|i| i.sender == ImageSender::Agent));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn read_for_web_serves_temp_and_registered_tab_root_and_rejects_bad_paths() {
        let root = tmp_dir("web-serve");
        let img = root.join("preview.png");
        fs::write(&img, TINY_PNG).unwrap();

        let encoded = percent_encode_query(&img.to_string_lossy());
        let (mime, bytes) = read_for_web(&encoded).unwrap();
        assert_eq!(mime, "image/png");
        assert_eq!(bytes, TINY_PNG);

        // Missing file -> NotFound
        let missing = percent_encode_query(&root.join("nope.png").to_string_lossy());
        assert_eq!(read_for_web(&missing), Err(ServeError::NotFound));

        // Bad extension -> Forbidden
        let txt = root.join("secret.txt");
        fs::write(&txt, b"nope").unwrap();
        let txt_enc = percent_encode_query(&txt.to_string_lossy());
        assert!(matches!(
            read_for_web(&txt_enc),
            Err(ServeError::Forbidden(_))
        ));

        // Remote URL -> Forbidden
        assert!(matches!(
            read_for_web(&percent_encode_query("https://example.com/a.png")),
            Err(ServeError::Forbidden(_))
        ));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn tab_images_falls_back_to_screen_text_when_no_transcript() {
        let root = tmp_dir("screen-fallback");
        let shot = root.join("screen_shot.png");
        let chart = root.join("chart.jpg");
        fs::write(&shot, TINY_PNG).unwrap();
        fs::write(&chart, &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]).unwrap();

        let screen = format!(
            "❯ please inspect {}\n⏺ Generated plot at {}\n",
            shot.display(),
            chart.display()
        );
        let res = collect_tab_images(
            "t2",
            Harness::Claude,
            None,
            None,
            &[],
            Some(&screen),
            &[root.clone()],
            None,
        );
        assert_eq!(res.total, 2);
        assert_eq!(res.user_count, 1);
        assert_eq!(res.agent_count, 1);
        assert_eq!(res.images[0].sender, ImageSender::User);
        assert_eq!(res.images[1].sender, ImageSender::Agent);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn preview_spec_parses_and_clamps_bounds() {
        assert_eq!(PreviewSpec::from_query(None, None), None);
        assert_eq!(PreviewSpec::from_query(Some("0"), None), None);
        assert_eq!(PreviewSpec::from_query(Some("abc"), None), None);
        assert_eq!(
            PreviewSpec::from_query(Some("16"), Some("10")),
            Some(PreviewSpec {
                max_dim: PREVIEW_MIN_DIM,
                quality: PREVIEW_MIN_QUALITY,
            })
        );
        assert_eq!(
            PreviewSpec::from_query(Some("99999"), Some("120")),
            Some(PreviewSpec {
                max_dim: PREVIEW_MAX_DIM,
                quality: PREVIEW_MAX_QUALITY,
            })
        );
        assert_eq!(
            PreviewSpec::from_query(Some("480"), None),
            Some(PreviewSpec {
                max_dim: 480,
                quality: PREVIEW_DEFAULT_QUALITY,
            })
        );
    }

    #[test]
    fn read_for_web_preview_downscales_and_compresses_large_png() {
        let root = tmp_dir("preview-compress");
        let img_path = root.join("large_render.png");

        // Create a noisy 800x600 RGBA PNG that is large when uncompressed.
        let mut rgba = image::RgbaImage::new(800, 600);
        for (x, y, px) in rgba.enumerate_pixels_mut() {
            let r = ((x.wrapping_mul(37) ^ y.wrapping_mul(17)) & 0xff) as u8;
            let g = ((x.wrapping_mul(13).wrapping_add(y.wrapping_mul(29))) & 0xff) as u8;
            let b = ((x.wrapping_add(y).wrapping_mul(7)) & 0xff) as u8;
            *px = image::Rgba([r, g, b, 255]);
        }
        rgba.save(&img_path).unwrap();
        let orig_size = fs::metadata(&img_path).unwrap().len() as usize;
        assert!(orig_size > 100_000, "expected large PNG, got {orig_size}");

        let encoded = percent_encode_query(&img_path.to_string_lossy());

        // Without preview spec -> original PNG bytes untouched
        let (orig_mime, orig_bytes) = read_for_web_preview(&encoded, None).unwrap();
        assert_eq!(orig_mime, "image/png");
        assert_eq!(orig_bytes.len(), orig_size);

        // With w=200&q=78 -> much smaller JPEG bounded to <= 200px on both axes
        let spec = PreviewSpec::from_query(Some("200"), Some("78")).unwrap();
        let (thumb_mime, thumb_bytes) = read_for_web_preview(&encoded, Some(spec)).unwrap();
        assert_eq!(thumb_mime, "image/jpeg");
        assert!(
            thumb_bytes.len() < orig_size / 5,
            "expected >5x size reduction: orig={orig_size}, thumb={}",
            thumb_bytes.len()
        );
        let decoded = image::load_from_memory(&thumb_bytes).unwrap();
        assert!(decoded.width() <= 200 && decoded.height() <= 200);
        assert_eq!(decoded.width(), 200);
        assert_eq!(decoded.height(), 150);

        // Second call hits cache and returns identical bytes
        let (cached_mime, cached_bytes) = read_for_web_preview(&encoded, Some(spec)).unwrap();
        assert_eq!(cached_mime, thumb_mime);
        assert_eq!(cached_bytes, thumb_bytes);

        let _ = fs::remove_dir_all(&root);
    }
}
