use serde_json::{json, Value};
use std::process::{Command, Stdio};

const MAX_URL_LEN: usize = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetOs {
    Mac,
    Linux,
    Windows,
}

impl TargetOs {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchCmd {
    pub program: &'static str,
    pub args: Vec<String>,
}

/// Strictly validate an external URL before passing it to an OS URL launcher.
///
/// Only `http://` and `https://` URLs with a non-empty host are accepted.
/// Control characters, whitespace, quotes, and leading dashes are rejected.
pub fn validate_url(raw: &str) -> Result<String, String> {
    if raw.is_empty() {
        return Err("url is empty".into());
    }
    if raw.len() > MAX_URL_LEN {
        return Err("url is too long".into());
    }
    if raw.starts_with('-') {
        return Err("url must not start with '-'".into());
    }
    if raw
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '"')
    {
        return Err("url contains disallowed control, whitespace, or quote characters".into());
    }

    let (scheme, rest) = raw
        .split_once("://")
        .ok_or_else(|| "url must include an http:// or https:// scheme".to_string())?;

    let scheme_lower = scheme.to_ascii_lowercase();
    if scheme_lower != "http" && scheme_lower != "https" {
        return Err(format!(
            "unsupported url scheme '{scheme_lower}': only http and https are allowed"
        ));
    }

    // Authority ends at the first '/', '?', or '#'.
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    if authority.is_empty() {
        return Err("url must include a host".into());
    }

    // Strip optional userinfo (user[:pass]@).
    let hostport = match authority.rsplit_once('@') {
        Some((_userinfo, hp)) => hp,
        None => authority,
    };
    if hostport.is_empty() {
        return Err("url must include a host".into());
    }

    validate_hostport(hostport)?;

    // Preserve the original URL (canonicalizing only the scheme to lowercase isn't required,
    // keeping raw intact ensures signatures/query strings are untouched; lowercase scheme if mixed).
    if scheme != scheme_lower {
        Ok(format!("{scheme_lower}://{rest}"))
    } else {
        Ok(raw.to_string())
    }
}

fn validate_hostport(hostport: &str) -> Result<(), String> {
    if let Some(after_open) = hostport.strip_prefix('[') {
        // Bracketed IPv6 literal, e.g. [::1] or [::1]:8080
        let (addr, tail) = after_open
            .split_once(']')
            .ok_or_else(|| "url has an unclosed IPv6 host bracket".to_string())?;
        if addr.is_empty()
            || !addr
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.')
        {
            return Err("url has an invalid IPv6 host".into());
        }
        if !tail.is_empty() {
            let port_str = tail
                .strip_prefix(':')
                .ok_or_else(|| "url has invalid trailing characters after IPv6 host".to_string())?;
            validate_port(port_str)?;
        }
        return Ok(());
    }

    let (host, port_opt) = match hostport.rsplit_once(':') {
        Some((h, p)) => (h, Some(p)),
        None => (hostport, None),
    };

    if host.is_empty() || host.starts_with('.') || host.starts_with('-') {
        return Err("url has an invalid host".into());
    }
    if host
        .chars()
        .any(|c| matches!(c, '\\' | '<' | '>' | '{' | '}' | '|' | '^' | '`'))
    {
        return Err("url host contains invalid characters".into());
    }
    if let Some(p) = port_opt {
        validate_port(p)?;
    }
    Ok(())
}

fn validate_port(port_str: &str) -> Result<(), String> {
    if port_str.is_empty() || !port_str.bytes().all(|b| b.is_ascii_digit()) {
        return Err("url has an invalid port".into());
    }
    let port: u16 = port_str
        .parse()
        .map_err(|_| "url port is out of range".to_string())?;
    if port == 0 {
        return Err("url port must be greater than 0".into());
    }
    Ok(())
}

/// Build the ordered list of OS-native commands (never via a shell) to open a validated URL.
pub fn launch_commands(os: TargetOs, validated_url: &str) -> Vec<LaunchCmd> {
    match os {
        TargetOs::Mac => vec![LaunchCmd {
            program: "open",
            args: vec!["--".into(), validated_url.into()],
        }],
        TargetOs::Linux => vec![
            LaunchCmd {
                program: "xdg-open",
                args: vec![validated_url.into()],
            },
            LaunchCmd {
                program: "gio",
                args: vec!["open".into(), validated_url.into()],
            },
            LaunchCmd {
                program: "sensible-browser",
                args: vec![validated_url.into()],
            },
        ],
        TargetOs::Windows => vec![LaunchCmd {
            // rundll32.exe invokes url.dll directly via CreateProcessW without cmd.exe,
            // preventing shell metacharacter (&, |, ^, %) injection.
            program: "rundll32.exe",
            args: vec!["url.dll,FileProtocolHandler".into(), validated_url.into()],
        }],
    }
}

/// Validate and open an http(s) URL in the OS default browser without invoking a shell.
pub fn open_in_default_browser(raw_url: &str) -> Result<String, String> {
    let url = validate_url(raw_url)?;
    if cfg!(test) || std::env::var_os("GODTERM_NO_OPEN").is_some() {
        return Ok(url);
    }

    let cmds = launch_commands(TargetOs::current(), &url);
    let mut last_err = String::from("no browser launcher available");

    for spec in cmds {
        let mut cmd = Command::new(spec.program);
        cmd.args(&spec.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        match cmd.spawn() {
            Ok(mut child) => {
                // Reap in a detached thread so we don't block the event loop or leave zombies.
                let _ = std::thread::Builder::new()
                    .name("open-url-wait".into())
                    .spawn(move || {
                        let _ = child.wait();
                    });
                return Ok(url);
            }
            Err(e) => {
                last_err = format!("{}: {e}", spec.program);
            }
        }
    }

    Err(format!("could not open default browser ({last_err})"))
}

impl crate::app::App {
    pub(crate) fn open_url_tool(&mut self, args: &Value) -> Result<Value, String> {
        if !self.web_caller {
            return Err("open_url is only for user clicks in the web app".into());
        }
        let raw = args
            .get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| "url is required".to_string())?;
        let url = open_in_default_browser(raw)?;
        crate::log::info(&format!(
            "control: open_url {}",
            crate::admin::safe_target(&url)
        ));
        Ok(json!({
            "ok": true,
            "url": url,
            "say": "Opened link in default browser."
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_http_and_https_urls() {
        let cases = [
            "https://example.com",
            "https://example.com/a?b=1&c=2#frag",
            "http://localhost:3000/test",
            "http://127.0.0.1:7878/?tab=t1",
            "http://[::1]:8080/api/v1",
            "https://en.wikipedia.org/wiki/Rust_(programming_language)",
            "https://github.com/org/repo/pull/55?diff=split&w=1#discussion_r123",
            "HTTPS://EXAMPLE.COM/Path",
            // Query strings containing shell metacharacters are safe because we never invoke a shell.
            "https://x.com/search?q=$(whoami)&a=1|2;echo%20hi",
        ];
        for url in cases {
            let res = validate_url(url);
            assert!(res.is_ok(), "expected valid URL for {url:?}, got {res:?}");
        }
        assert_eq!(
            validate_url("HTTPS://EXAMPLE.COM/Path").unwrap(),
            "https://EXAMPLE.COM/Path"
        );
    }

    #[test]
    fn rejects_dangerous_and_malformed_urls() {
        let bad = [
            "",
            "   ",
            "javascript:alert(1)",
            "JAVASCRIPT:alert(1)",
            "file:///etc/passwd",
            "data:text/html,<script>alert(1)</script>",
            "ftp://example.com/file.txt",
            "mailto:user@example.com",
            "vbscript:msgbox(1)",
            "about:blank",
            "-a Safari https://example.com",
            "--args https://example.com",
            "https://example.com/a\nb",
            "https://example.com/a\rb",
            "https://example.com/a\0b",
            "https://example.com/a\tb",
            "https://example.com/has space",
            "https://example.com/\"quote\"",
            "https://",
            "http://",
            "https:///etc/passwd",
            "http://:3000/test",
            "http://localhost:0/test",
            "http://localhost:99999/test",
            "http://localhost:abc/test",
            "http://[::1/bad",
            "http://user@/path",
            "https://-badhost.example.com",
            "https://.badhost.example.com",
            "example.com/no-scheme",
        ];
        for url in bad {
            let res = validate_url(url);
            assert!(res.is_err(), "expected rejection for {url:?}, got {res:?}");
        }
    }

    #[test]
    fn rejects_overlong_urls() {
        let huge = format!("https://example.com/{}", "a".repeat(MAX_URL_LEN));
        assert!(validate_url(&huge).is_err());
    }

    #[test]
    fn launch_commands_never_invoke_a_shell() {
        let url = "https://example.com/a?b=1&c=$(whoami)|calc";

        let mac = launch_commands(TargetOs::Mac, url);
        assert_eq!(mac.len(), 1);
        assert_eq!(mac[0].program, "open");
        assert_eq!(mac[0].args, vec!["--", url]);

        let linux = launch_commands(TargetOs::Linux, url);
        assert_eq!(linux.len(), 3);
        assert_eq!(linux[0].program, "xdg-open");
        assert_eq!(linux[0].args, vec![url]);
        assert_eq!(linux[1].program, "gio");
        assert_eq!(linux[1].args, vec!["open", url]);
        assert_eq!(linux[2].program, "sensible-browser");
        assert_eq!(linux[2].args, vec![url]);

        let win = launch_commands(TargetOs::Windows, url);
        assert_eq!(win.len(), 1);
        assert_eq!(win[0].program, "rundll32.exe");
        assert_eq!(win[0].args, vec!["url.dll,FileProtocolHandler", url]);

        for os in [TargetOs::Mac, TargetOs::Linux, TargetOs::Windows] {
            for cmd in launch_commands(os, url) {
                assert!(
                    !matches!(
                        cmd.program,
                        "sh" | "/bin/sh"
                            | "bash"
                            | "zsh"
                            | "cmd"
                            | "cmd.exe"
                            | "powershell"
                            | "powershell.exe"
                    ),
                    "must never launch a shell: {:?}",
                    cmd
                );
            }
        }
    }

    #[test]
    fn open_url_tool_requires_web_caller_and_validates_url() {
        let _g = crate::config::testing::LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (mut app, home, _t) = crate::tab_browser_tests::setup("open-url-tool");

        // Non-web callers (agents / brain) must be refused.
        let r = app.control_call(
            "open_url",
            &json!({"_client": "brain", "url": "https://example.com"}),
        );
        assert_eq!(r["ok"], false, "expected refusal for brain: {r}");

        // Web caller with valid URL succeeds (no-op spawn under cfg(test)).
        let r = app.control_call(
            "open_url",
            &json!({"_client": "web", "url": "https://example.com/a?b=1&c=2#frag"}),
        );
        assert_eq!(r["ok"], true, "expected ok for web caller: {r}");

        // Web caller with dangerous URL is rejected.
        let r = app.control_call(
            "open_url",
            &json!({"_client": "web", "url": "javascript:alert(1)"}),
        );
        assert_eq!(r["ok"], false, "expected refusal for javascript URL: {r}");

        let _ = std::fs::remove_dir_all(home);
    }
}
