use anyhow::{bail, Context, Result};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const ICON: &[u8] = include_bytes!("../assets/godterm.icns");
const LSREGISTER: &str =
    "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

pub fn app_path() -> PathBuf {
    crate::config::home_dir()
        .join("Applications")
        .join("GodTerm.app")
}

pub fn cli_link() -> PathBuf {
    crate::config::home_dir()
        .join(".local")
        .join("bin")
        .join("godterm")
}

pub fn real_exe() -> Result<PathBuf> {
    let exe = std::env::current_exe().context("finding this binary")?;
    Ok(std::fs::canonicalize(&exe).unwrap_or(exe))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub app: Option<PathBuf>,

    pub app_runs: Option<PathBuf>,

    pub cli: Option<PathBuf>,
    pub cli_on_path: bool,
}

impl Status {
    pub fn read() -> Status {
        let app = app_path();
        let app_runs = std::fs::read_to_string(app.join("Contents/Resources/bin.path"))
            .ok()
            .map(|s| PathBuf::from(s.trim()));
        let link = cli_link();
        let cli = std::fs::read_link(&link)
            .ok()
            .map(|t| {
                if t.is_absolute() {
                    t
                } else {
                    link.parent().unwrap_or(Path::new("/")).join(t)
                }
            })
            .or_else(|| link.is_file().then(|| link.clone()));
        Status {
            app: app.is_dir().then_some(app),
            app_runs,
            cli,
            cli_on_path: on_path(link.parent().unwrap_or(Path::new("/"))),
        }
    }

    pub fn lines(&self) -> Vec<String> {
        let mut v = vec![];
        v.push(match (&self.app, &self.app_runs) {
            (Some(a), Some(b)) => format!(
                "App: {} (runs {})",
                crate::config::tilde(a),
                crate::config::tilde(b)
            ),
            (Some(a), None) => format!("App: {}", crate::config::tilde(a)),
            (None, _) => "App: not installed (godterm install)".into(),
        });
        v.push(match &self.cli {
            Some(t) => format!(
                "Command: {} -> {}{}",
                crate::config::tilde(&cli_link()),
                crate::config::tilde(t),
                if self.cli_on_path {
                    ""
                } else {
                    " (~/.local/bin is not on PATH)"
                }
            ),
            None => "Command: not installed (godterm install)".into(),
        });
        v
    }
}

pub fn on_path(dir: &Path) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d == dir))
        .unwrap_or(false)
}

fn plist(version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>GodTerm</string>
  <key>CFBundleDisplayName</key><string>GodTerm</string>
  <key>CFBundleIdentifier</key><string>dev.godterm.launcher</string>
  <key>CFBundleVersion</key><string>{version}</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleExecutable</key><string>GodTerm</string>
  <key>CFBundleIconFile</key><string>godterm</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSMicrophoneUsageDescription</key><string>GodTerm listens for voice commands to control your Claude Code sessions. Audio is transcribed locally and never leaves this Mac.</string>
  <key>NSAppleEventsUsageDescription</key><string>GodTerm opens a terminal window to run godterm.</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLName</key><string>dev.godterm.url</string>
      <key>CFBundleURLSchemes</key>
      <array><string>godterm</string></array>
    </dict>
  </array>
</dict>
</plist>
"#
    )
}

fn run_sh(bin: &Path) -> String {
    format!(
        r#"#!/bin/zsh -l
# Opened from inside a Claude Code session, the environment would carry its
# markers (CLAUDECODE, CLAUDE_CODE_*), which make every child claude act as
# a subagent with transcripts off. Start clean.
for v in $(env | sed -nE 's/^(CLAUDECODE|CLAUDE_CODE_[A-Za-z0-9_]*|CLAUDE_PID|CLAUDE_EFFORT)=.*/\1/p'); do
  unset "$v"
done
printf '\033]0;godterm\007'
"{bin}" "$@"
code=$?
echo
echo "godterm exited with code $code. Press Enter to close this window."
read -r _
"#,
        bin = bin.display()
    )
}

const LAUNCHER: &str = r#"#!/bin/sh
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$HOME/.bun/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
res="$(cd "$(dirname "$0")/../Resources" && pwd)"
run="$res/run.sh"
bin="$(cat "$res/bin.path")"
# Strip Claude Code nested-session markers.
for v in $(env | sed -nE 's/^(CLAUDECODE|CLAUDE_CODE_[A-Za-z0-9_]*|CLAUDE_PID|CLAUDE_EFFORT)=.*/\1/p'); do
  unset "$v"
done

if [ "${1:-}" = "--backend-only" ]; then
  nohup "$bin" --headless --web >/dev/null 2>&1 </dev/null &
  exit 0
fi

if [ "${1:-}" = "--ensure-backend" ]; then
  mode="$("$bin" app-mode 2>/dev/null || echo tui)"
  if [ "$mode" != "gui" ]; then
    printf 'tui\n'
    exit 0
  fi
  url="$("$bin" gui-url 2>/dev/null || true)"
  port="$(printf '%s' "$url" | sed -nE 's|^http://127\.0\.0\.1:([0-9]+)/.*|\1|p')"
  [ -n "$port" ] || port=7878
  if ! /usr/bin/nc -z 127.0.0.1 "$port" >/dev/null 2>&1; then
    nohup "$bin" --headless --web >/dev/null 2>&1 </dev/null &
    i=0
    while [ "$i" -lt 50 ]; do
      /usr/bin/nc -z 127.0.0.1 "$port" >/dev/null 2>&1 && break
      sleep 0.1
      i=$((i + 1))
    done
  fi
  printf '%s\n' "$url"
  exit 0
fi

if [ "${1:-}" != "--tui" ]; then
  mode="$("$bin" app-mode 2>/dev/null || echo tui)"
  if [ "$mode" = "gui" ]; then
    url="$("$bin" gui-url 2>/dev/null || true)"
    port="$(printf '%s' "$url" | sed -nE 's|^http://127\.0\.0\.1:([0-9]+)/.*|\1|p')"
    [ -n "$port" ] || port=7878
    if ! /usr/bin/nc -z 127.0.0.1 "$port" >/dev/null 2>&1; then
      nohup "$bin" --headless --web >/dev/null 2>&1 </dev/null &
      i=0
      while [ "$i" -lt 50 ]; do
        /usr/bin/nc -z 127.0.0.1 "$port" >/dev/null 2>&1 && break
        sleep 0.1
        i=$((i + 1))
      done
    fi
    if [ -n "$url" ]; then
      if [ -d "/Applications/Google Chrome.app" ]; then
        open -na "Google Chrome" --args --user-data-dir="$HOME/.godterm/chrome-app" --disable-extensions --no-first-run --no-default-browser-check --app="$url" >/dev/null 2>&1 && exit 0
      fi
      open "$url" >/dev/null 2>&1 && exit 0
    fi
  fi
fi

# TUI mode (or fallback): focus existing terminal window, else open one.
if "$bin" window focus >/dev/null 2>&1; then
  exit 0
fi
bounds="$("$bin" window place 2>/dev/null | head -1)"
set -- $bounds
if [ -d "/Applications/iTerm.app" ] || [ -d "$HOME/Applications/iTerm.app" ]; then
  osascript - "$run" "${1:-}" "${2:-}" "${3:-}" "${4:-}" <<'OSA'
on run argv
  set cmd to item 1 of argv
  tell application "iTerm"
    activate
    set w to (create window with default profile command cmd)
    if (item 2 of argv) is not "" then
      set bounds of w to {(item 2 of argv) as integer, (item 3 of argv) as integer, (item 4 of argv) as integer, (item 5 of argv) as integer}
    end if
  end tell
end run
OSA
else
  osascript - "$run" "${1:-}" "${2:-}" "${3:-}" "${4:-}" <<'OSA'
on run argv
  tell application "Terminal"
    activate
    do script quoted form of (item 1 of argv)
    if (item 2 of argv) is not "" then
      set bounds of front window to {(item 2 of argv) as integer, (item 3 of argv) as integer, (item 4 of argv) as integer, (item 5 of argv) as integer}
    end if
  end tell
end run
OSA
fi
"#;

fn chmod_x(p: &Path) -> Result<()> {
    use crate::platform::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

const MACOS_APP_M: &str = include_str!("mac_app.m");

fn parse_codesign_identity(out: &str) -> Option<String> {
    let mut dev_id: Option<String> = None;
    let mut apple_dev: Option<String> = None;
    for line in out.lines() {
        if line.contains("CSSMERR_TP_CERT_") || line.contains("REVOKED") || line.contains("EXPIRED")
        {
            continue;
        }
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let _idx = parts.next();
        let Some(hash) = parts.next() else {
            continue;
        };
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        if line.contains("\"Developer ID Application:") && dev_id.is_none() {
            dev_id = Some(hash.to_string());
        } else if line.contains("\"Apple Development:") && apple_dev.is_none() {
            apple_dev = Some(hash.to_string());
        }
    }
    dev_id.or(apple_dev)
}

pub fn pick_codesign_identity() -> String {
    if let Ok(explicit) = std::env::var("GODTERM_CODESIGN_IDENTITY") {
        let t = explicit.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    if !cfg!(target_os = "macos") || cfg!(test) {
        return "-".into();
    }
    Command::new("/usr/bin/security")
        .args(["find-identity", "-v", "-p", "codesigning"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| parse_codesign_identity(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_else(|| "-".into())
}

fn shell_stamp(plist_xml: &str, bin: &Path, identity: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(MACOS_APP_M.as_bytes());
    h.update(b"\0");
    h.update(plist_xml.as_bytes());
    h.update(b"\0");
    h.update(LAUNCHER.as_bytes());
    h.update(b"\0");
    h.update(bin.to_string_lossy().as_bytes());
    h.update(b"\0");
    h.update(identity.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn app_signature_valid(app: &Path) -> bool {
    Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn is_developer_id_signed_output(codesign_dvv: &str) -> bool {
    codesign_dvv
        .lines()
        .any(|line| line.trim().starts_with("Authority=Developer ID Application:"))
}

fn has_valid_developer_id_signature(bin: &Path) -> bool {
    let verified = Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict"])
        .arg(bin)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !verified {
        return false;
    }
    Command::new("/usr/bin/codesign")
        .args(["-dvv"])
        .arg(bin)
        .output()
        .ok()
        .is_some_and(|o| {
            o.status.success()
                && is_developer_id_signed_output(&String::from_utf8_lossy(&o.stderr))
        })
}

fn sign_binary_stable(bin: &Path, identity: &str) {
    if identity == "-" || !bin.is_file() {
        return;
    }
    // Never overwrite a valid notarized Developer ID release binary with a local cert.
    if has_valid_developer_id_signature(bin) {
        return;
    }
    let _ = Command::new("/usr/bin/codesign")
        .args(["--force", "-s", identity, "--identifier", "dev.godterm.cli"])
        .arg(bin)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

pub fn write_app(app: &Path, bin: &Path) -> Result<()> {
    let contents = app.join("Contents");
    let exe = contents.join("MacOS/GodTerm");
    let stamp_path = contents.join("Resources/shell.sha");
    let plist_xml = plist(env!("CARGO_PKG_VERSION"));

    let mac_native = cfg!(target_os = "macos") && !cfg!(test);
    let identity = if mac_native {
        pick_codesign_identity()
    } else {
        "-".into()
    };
    let want_stamp = shell_stamp(&plist_xml, bin, &identity);

    // If the bundle already matches this exact build+identity and its code signature is valid,
    // leave the sealed bundle untouched so macOS TCC (Full Disk Access, Accessibility) stays intact.
    if mac_native {
        sign_binary_stable(bin, &identity);
        let unchanged = exe.is_file()
            && std::fs::read_to_string(&stamp_path)
                .ok()
                .is_some_and(|s| s.trim() == want_stamp)
            && app_signature_valid(app);
        if unchanged {
            return Ok(());
        }
    }

    std::fs::create_dir_all(contents.join("MacOS"))?;
    std::fs::create_dir_all(contents.join("Resources"))?;
    std::fs::write(contents.join("Resources/godterm.icns"), ICON)?;
    std::fs::write(contents.join("Info.plist"), &plist_xml)?;
    let run = contents.join("Resources/run.sh");
    std::fs::write(&run, run_sh(bin))?;
    chmod_x(&run)?;
    let launcher_sh = contents.join("Resources/launcher.sh");
    std::fs::write(&launcher_sh, LAUNCHER)?;
    chmod_x(&launcher_sh)?;
    std::fs::write(
        contents.join("Resources/bin.path"),
        format!("{}\n", bin.display()),
    )?;

    let mut built_macho = false;
    if mac_native {
        // Write shell.sha BEFORE codesign so the sealed bundle contains it and verifies cleanly.
        let _ = std::fs::write(&stamp_path, format!("{want_stamp}\n"));
        let tmp_m = std::env::temp_dir().join(format!("godterm-shell-{}.m", std::process::id()));
        if std::fs::write(&tmp_m, MACOS_APP_M).is_ok() {
            let ok = Command::new("/usr/bin/cc")
                .args([
                    "-x",
                    "objective-c",
                    "-fobjc-arc",
                    "-mmacosx-version-min=12.0",
                    "-O2",
                    "-Wall",
                ])
                .arg(&tmp_m)
                .args(["-framework", "Cocoa", "-framework", "WebKit", "-o"])
                .arg(&exe)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success());
            let _ = std::fs::remove_file(&tmp_m);
            if ok {
                let _ = chmod_x(&exe);
                let signed = Command::new("/usr/bin/codesign")
                    .args([
                        "--force",
                        "--deep",
                        "-s",
                        &identity,
                        "--identifier",
                        "dev.godterm.launcher",
                    ])
                    .arg(app)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success());
                if !signed && identity != "-" {
                    let _ = Command::new("/usr/bin/codesign")
                        .args([
                            "--force",
                            "--deep",
                            "-s",
                            "-",
                            "--identifier",
                            "dev.godterm.launcher",
                        ])
                        .arg(app)
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status();
                }
                built_macho = true;
            }
        }
    }
    if !built_macho {
        std::fs::write(&exe, LAUNCHER)?;
        chmod_x(&exe)?;
    }
    Ok(())
}

pub fn ensure_macos_app() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let app = app_path();
    if let Ok(bin) = real_exe() {
        let _ = write_app(&app, &bin);
    }
    app.is_dir().then_some(app)
}

pub fn link_cli(link: &Path, bin: &Path) -> Result<bool> {
    if let Some(d) = link.parent() {
        std::fs::create_dir_all(d)?;
    }
    match std::fs::symlink_metadata(link) {
        Ok(m) if m.file_type().is_symlink() => {
            if std::fs::read_link(link).ok().as_deref() == Some(bin) {
                return Ok(true);
            }
            std::fs::remove_file(link)?;
        }
        Ok(_) => return Ok(false),
        Err(_) => {}
    }
    crate::platform::symlink(bin, link)?;
    Ok(true)
}

fn confirm(question: &str) -> bool {
    print!("{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    matches!(line.trim(), "y" | "Y" | "yes")
}

fn in_dock(app: &Path) -> bool {
    Command::new("defaults")
        .args(["read", "com.apple.dock", "persistent-apps"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(&*app.to_string_lossy()))
        .unwrap_or(false)
}

fn add_to_dock(app: &Path) -> Result<()> {
    if in_dock(app) {
        println!("dock         already there");
        return Ok(());
    }
    if !confirm("Add GodTerm to the Dock (restarts the Dock)?") {
        println!("dock         skipped");
        return Ok(());
    }
    let entry = format!(
        "<dict><key>tile-data</key><dict><key>file-data</key><dict><key>_CFURLString</key><string>{}</string><key>_CFURLStringType</key><integer>0</integer></dict></dict></dict>",
        app.display()
    );
    let ok = Command::new("defaults")
        .args([
            "write",
            "com.apple.dock",
            "persistent-apps",
            "-array-add",
            &entry,
        ])
        .status()?
        .success();
    if !ok {
        bail!("defaults write failed");
    }
    let _ = Command::new("killall").arg("Dock").status();
    println!("dock         added");
    Ok(())
}

pub fn install(dock: bool) -> Result<()> {
    let bin = real_exe()?;
    let app = app_path();
    write_app(&app, &bin)?;
    let _ = Command::new("touch").arg(&app).status();
    if Path::new(LSREGISTER).exists() {
        let _ = Command::new(LSREGISTER).arg("-f").arg(&app).status();
    }
    println!("app          {} (runs {})", app.display(), bin.display());
    let link = cli_link();
    match link_cli(&link, &bin)? {
        true => println!("command      {} -> {}", link.display(), bin.display()),
        false => println!(
            "command      {} is a regular file, left as is",
            link.display()
        ),
    }
    if !on_path(link.parent().unwrap_or(Path::new("/"))) {
        println!("             ~/.local/bin is not on PATH: add  export PATH=\"$HOME/.local/bin:$PATH\"  to ~/.zshrc");
    }
    replace_old_install(&bin)?;
    match build_speech_helper() {
        Ok(p) => println!("speech       {} (Apple on-device recognition)", p.display()),
        Err(e) => println!("speech       Apple helper not built ({e:#}); whisper is used"),
    }
    if dock {
        add_to_dock(&app)?;
    }
    println!("Open GodTerm from ~/Applications, Spotlight or Launchpad, or run godterm.");
    Ok(())
}

const SPEECH_SRC: &str = include_str!("../helpers/godterm-speech/main.swift");
const SPEECH_PLIST: &str = include_str!("../helpers/godterm-speech/Info.plist");

pub fn build_speech_helper() -> Result<PathBuf> {
    if let Ok(exe) = real_exe() {
        if let Some(dir) = exe.parent() {
            let bundled = dir.join("godterm-speech");
            if bundled.is_file() {
                return Ok(bundled);
            }
        }
    }
    let out = crate::voice::user_apple_helper_path();
    let dir = out.parent().context("no bin dir")?.to_path_buf();
    std::fs::create_dir_all(&dir)?;
    let src = dir.join("godterm-speech.swift");
    let plist = dir.join("godterm-speech.plist");
    if out.is_file() && std::fs::read_to_string(&src).is_ok_and(|s| s == SPEECH_SRC) {
        return Ok(out);
    }
    let major = Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .split('.')
                .next()
                .and_then(|s| s.parse::<u32>().ok())
        })
        .unwrap_or(0);
    if major < 26 {
        anyhow::bail!("requires macOS 26+");
    }
    let arch = if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else {
        "arm64"
    };
    std::fs::write(&src, SPEECH_SRC)?;
    std::fs::write(&plist, SPEECH_PLIST)?;
    let st = Command::new("xcrun")
        .args(["swiftc", "-O", "-target", &format!("{arch}-apple-macos26.0")])
        .arg(&src)
        .arg("-o")
        .arg(&out)
        .args([
            "-Xlinker",
            "-sectcreate",
            "-Xlinker",
            "__TEXT",
            "-Xlinker",
            "__info_plist",
            "-Xlinker",
        ])
        .arg(&plist)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .context("running xcrun swiftc (install the Xcode command line tools)")?;
    if !st.success() {
        let _ = std::fs::remove_file(&src);
        anyhow::bail!("swiftc failed");
    }
    Ok(out)
}

fn replace_old_install(bin: &Path) -> Result<()> {
    let home = crate::config::home_dir();
    let old_app = home.join("Applications").join("ClaudeGo.app");
    if old_app.is_dir() {
        println!(
            "old app      removing {} (claudego is now GodTerm)",
            old_app.display()
        );
        std::fs::remove_dir_all(&old_app)?;
        if Path::new(LSREGISTER).exists() {
            let _ = Command::new(LSREGISTER).arg("-u").arg(&old_app).status();
        }
    }
    let old_link = home.join(".local").join("bin").join("claudego");
    let is_link = std::fs::symlink_metadata(&old_link).is_ok_and(|m| m.file_type().is_symlink());
    let is_shim =
        std::fs::read_to_string(&old_link).is_ok_and(|t| t.contains("renamed to godterm"));
    if is_link || is_shim {
        std::fs::remove_file(&old_link)?;
        std::fs::write(&old_link, shim(bin))?;
        chmod_x(&old_link)?;
        println!(
            "old command  {} now says \"renamed to godterm\" and runs godterm",
            old_link.display()
        );
    }
    Ok(())
}

pub fn shim(bin: &Path) -> String {
    format!("#!/bin/sh\necho \"claudego was renamed to godterm; running godterm\" >&2\nexec \"{}\" \"$@\"\n", bin.display())
}

pub fn uninstall(purge: bool) -> Result<()> {
    let app = app_path();
    let link = cli_link();
    println!("This removes {} and {}.", app.display(), link.display());
    if !confirm("Uninstall?") {
        println!("Nothing removed.");
        return Ok(());
    }
    if app.exists() {
        std::fs::remove_dir_all(&app)?;
        println!("removed      {}", app.display());
    }
    if std::fs::symlink_metadata(&link).is_ok_and(|m| m.file_type().is_symlink()) {
        std::fs::remove_file(&link)?;
        println!("removed      {}", link.display());
    }
    if in_dock(&app) {
        println!("             the Dock still shows GodTerm: drag it out to remove it");
    }
    let home = crate::config::app_home();
    if purge {
        if confirm(&format!(
            "Also delete {} (config, logins of every account, state)?",
            home.display()
        )) {
            std::fs::remove_dir_all(&home)?;
            println!("removed      {}", home.display());
        }
    } else {
        println!(
            "kept         {} (config and account logins; --purge deletes it)",
            home.display()
        );
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn writes_a_bundle_and_links() {
        let d = std::env::temp_dir().join(format!("cg-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let app = d.join("Applications/GodTerm.app");
        let bin = PathBuf::from("/opt/godterm/target/release/godterm");
        write_app(&app, &bin).unwrap();
        let c = app.join("Contents");
        assert!(std::fs::read_to_string(c.join("Info.plist"))
            .unwrap()
            .contains("dev.godterm.launcher"));
        assert_eq!(
            std::fs::read_to_string(c.join("Resources/bin.path"))
                .unwrap()
                .trim(),
            bin.to_string_lossy()
        );
        assert!(std::fs::read_to_string(c.join("Resources/run.sh"))
            .unwrap()
            .contains("\"/opt/godterm/target/release/godterm\" \"$@\""));
        assert!(c.join("Resources/godterm.icns").is_file());
        use crate::platform::PermissionsExt;
        assert!(
            std::fs::metadata(c.join("MacOS/GodTerm"))
                .unwrap()
                .permissions()
                .mode()
                & 0o111
                != 0
        );

        write_app(&app, &bin).unwrap();

        let link = d.join("bin/godterm");
        assert!(link_cli(&link, &bin).unwrap());
        assert_eq!(std::fs::read_link(&link).unwrap(), bin);
        let other = PathBuf::from("/elsewhere/godterm");
        assert!(link_cli(&link, &other).unwrap());
        assert_eq!(std::fs::read_link(&link).unwrap(), other);
        std::fs::remove_file(&link).unwrap();
        std::fs::write(&link, "not a link").unwrap();
        assert!(!link_cli(&link, &bin).unwrap());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn picks_valid_developer_id_skipping_revoked_certs() {
        let sample = r#"
  1) 27524689932B923923DB6921850155F2BFDF3044 "Apple Development: Daniel Farina (589K868KGM)" (CSSMERR_TP_CERT_REVOKED)
  2) DF23E745E6884B7C1B5014219CEA03C5681B4D87 "Apple Development: Daniel Farina (589K868KGM)"
  3) 2835EC126AFA5B2ABC0C157DCA9C414A52C2EFCE "Developer ID Application: Daniel Farina (ST6RKUS2KP)"
  4) 8261BB680A3938FC590376E4C7E42DB80901C237 "Apple Distribution: Daniel Farina (ST6RKUS2KP)"
"#;
        assert_eq!(
            parse_codesign_identity(sample).as_deref(),
            Some("2835EC126AFA5B2ABC0C157DCA9C414A52C2EFCE")
        );
        let dev_only = r#"
  1) 27524689932B923923DB6921850155F2BFDF3044 "Apple Development: Test" (CSSMERR_TP_CERT_REVOKED)
  2) DF23E745E6884B7C1B5014219CEA03C5681B4D87 "Apple Development: Test"
"#;
        assert_eq!(
            parse_codesign_identity(dev_only).as_deref(),
            Some("DF23E745E6884B7C1B5014219CEA03C5681B4D87")
        );
        assert_eq!(parse_codesign_identity("0 valid identities found"), None);
    }

    #[test]
    fn detects_developer_id_codesign_authority() {
        let dev_id = "Executable=/usr/local/bin/godterm\nIdentifier=dev.godterm.cli\nAuthority=Developer ID Application: Daniel Farina (ST6RKUS2KP)\nAuthority=Developer ID Certification Authority\nAuthority=Apple Root CA\n";
        assert!(is_developer_id_signed_output(dev_id));

        let local_dev = "Executable=/usr/local/bin/godterm\nIdentifier=dev.godterm.cli\nAuthority=Apple Development: Some User (ABC123)\n";
        assert!(!is_developer_id_signed_output(local_dev));

        let adhoc = "Executable=/usr/local/bin/godterm\nIdentifier=godterm-55554944\nSignature=adhoc\n";
        assert!(!is_developer_id_signed_output(adhoc));
    }
}
