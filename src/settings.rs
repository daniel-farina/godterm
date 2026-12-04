use anyhow::{anyhow, Context, Result};
use std::path::Path;
use toml_edit::{value, Array, DocumentMut, Item};

use crate::config::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    General,
    Layout,
    Accounts,
    Voice,
    Assistant,
    Memory,
    Setup,
    Browser,
    Sync,

    Git,
    Keys,
    About,
}

pub const SECTIONS: &[(Section, &str)] = &[
    (Section::General, "General"),
    (Section::Layout, "Layout"),
    (Section::Accounts, "Accounts"),
    (Section::Voice, "Voice and Audio"),
    (Section::Assistant, "Assistant"),
    (Section::Memory, "Memory"),
    (Section::Setup, "Setup"),
    (Section::Browser, "Browser"),
    (Section::Keys, "Keys"),
    (Section::About, "About"),
    (Section::Sync, "Sync"),
    (Section::Git, "GitHub"),
];

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Toggle,

    Choice(&'static [&'static str]),

    Number { min: i64, max: i64, step: i64 },

    Float { min: f64, max: f64, step: f64 },

    Pick(Vec<String>),

    Text,

    List,

    Secret,
}

pub const XAI_KEY: &str = "voice.grok.api_key";

#[derive(Debug, Clone, PartialEq)]
pub enum Key {
    Global(&'static str),

    Account(usize, &'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    pub key: Key,
    pub label: String,
    pub kind: Kind,
    pub help: &'static str,

    pub soon: bool,

    pub inherit: bool,

    pub group: &'static str,

    pub hidden: Option<String>,
}

fn g(key: &'static str, label: &str, kind: Kind, help: &'static str) -> Setting {
    Setting {
        key: Key::Global(key),
        label: label.into(),
        kind,
        help,
        soon: false,
        inherit: false,
        group: "",
        hidden: None,
    }
}

pub const MODES: &[&str] = &[
    "bypass",
    "default",
    "auto",
    "accept-edits",
    "plan",
    "manual",
    "dont-ask",
];

pub fn all_settings(sec: Section, cfg: &Config) -> Vec<Setting> {
    match sec {
        Section::Voice => voice_rows(cfg, true),
        Section::Assistant => assistant_rows(cfg, true),
        s => settings_for(s, cfg),
    }
}

pub fn search(cfg: &Config, query: &str) -> Vec<(Section, Setting)> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    for (sec, _) in SECTIONS {
        for s in all_settings(*sec, cfg) {
            let key = match &s.key {
                Key::Global(k) => k.to_string(),
                Key::Account(_, k) => k.to_string(),
            };
            let hay = format!("{} {} {}", s.label, key, s.help).to_lowercase();
            if q.split_whitespace().all(|w| hay.contains(w)) {
                out.push((*sec, s));
            }
        }
    }
    out
}

pub fn settings_for(sec: Section, cfg: &Config) -> Vec<Setting> {
    match sec {
        Section::General => vec![
            g("permission_mode", "Permission mode", Kind::Choice(MODES), "How new tabs start: bypass skips every permission check (--dangerously-skip-permissions); default lets the tool decide."),
            g("auto_trust", "Auto trust folders", Kind::Toggle, "Trust each tab's folder automatically so the folder trust dialog does not come back."),
            g("trusted_dirs", "Trusted folders", Kind::List, "Limit auto trust to these folders, comma separated. Empty: any folder."),
            g("new_tab_base", "New tab base folder", Kind::Text, "New tabs get a dated folder inside this one (accounts can override)."),
            g("new_tab_name_pattern", "New tab folder name", Kind::Text, "strftime pattern; -1, -2 ... is added. Default %Y-%m-%d."),
            g("new_tab_create_folder", "Create the new tab folder", Kind::Toggle, "Create the dated folder; off means it must already exist."),
            g("recent_paths_limit", "Recent folders kept", Kind::Number { min: 1, max: 50, step: 1 }, "Recent folders listed in the New Tab dialog."),
            g("remember_window", "Remember window position", Kind::Toggle, "Reopen the window (from GodTerm.app) where it was; moves to the main screen if that monitor is gone."),
            g("splash", "Show splash at start", Kind::Choice(&["once", "never"]), "once: the GodTerm splash plays on the first launch and once after an update (any key skips it). never: skip it. godterm splash shows it any time."),
            g("splash_motion", "Splash animation", Kind::Choice(&["on", "auto", "off"]), "on: always animate; auto: a still frame when macOS Reduce Motion is on; off: always a still frame."),
            g("restore", "Restore tabs", Kind::Choice(&["eager", "lazy"]), "eager starts every restored tab at launch; lazy when it is first shown."),
            g("restore_continue_working", "Continue working tabs after a restart", Kind::Toggle, "After a restart, update or crash, tabs that were in the middle of a turn (not idle, not waiting for approval) are resumed and told to continue where they left off, once. Marks older than 30 minutes are ignored."),
            g("auto_restart", "Auto restart crashed tabs", Kind::Toggle, "Restart a tab (resuming its session) when it exits with an error."),
            g("notifications", "Desktop notifications", Kind::Toggle, "Notify when a background tab needs approval or finishes, while the terminal is not in front."),
            g("glowline.enabled", "Show agent status on Glowline", Kind::Toggle, "Needs the Glowline app for macOS. Shows a clickable pill for every active tab (with per-provider icons, hover previews, and inline approve/deny actions) and lights the screen edge when a tab needs you, fails or finishes."),
            g("glowline.voice_pill", "Show voice status pill on Glowline", Kind::Toggle, "When Glowline is on, show a menu bar pill whenever GodTerm's microphone is listening or speaking."),
            g("autostart", "Start tabs at launch", Kind::Toggle, "Start sessions in logged in panes when godterm opens."),
            g("update.enabled", "Check for updates", Kind::Toggle, "Look for a new version on GitHub at start and every few hours (Settings > About shows it; Ctrl-a N restarts into it)."),
            g("update.channel", "Update channel", Kind::Choice(&["stable", "prerelease"]), "stable: releases only; prerelease: also release candidates."),
            g("supervisor.enabled", "Relaunch after a crash", Kind::Toggle, "With the supervisor installed (godterm supervisor install), GodTerm is opened again after a crash, a kill or a closed window, with every tab and the assistant's session back; a quit stays quit. At most 3 relaunches in 10 minutes."),
            g("supervisor.hang_restart", "Restart when hung", Kind::Toggle, "The supervisor restarts GodTerm when its control socket has not answered for 2 minutes."),
            g("update.auto_download", "Download updates", Kind::Toggle, "Download and verify a new version in the background, so a restart is all it takes. Homebrew and system packages only get a notice."),
            g("update.require_signature", "Require signed updates", Kind::Toggle, "On (recommended): an update is installed only if its SHA256SUMS carries a valid signature from GodTerm's release key. Turning this off is not recommended: an unsigned release would then be trusted on its checksums alone."),
            g("grok_claude_compat.hooks", "Grok: Claude hooks", Kind::Toggle, "Let grok tabs run the hooks of your Claude Code setup (~/.claude plugins and settings). Off by default: grok fails on them (command not found .../hooks/node)."),
            g("grok_claude_compat.skills", "Grok: Claude skills", Kind::Toggle, "Let grok tabs use your Claude Code skills."),
            g("grok_claude_compat.rules", "Grok: Claude rules", Kind::Toggle, "Let grok tabs read Claude Code rules."),
            g("grok_claude_compat.agents", "Grok: CLAUDE.md", Kind::Toggle, "Let grok tabs read your CLAUDE.md instructions."),
            g("grok_claude_compat.mcps", "Grok: Claude MCP servers", Kind::Toggle, "Let grok tabs start the MCP servers from your ~/.claude.json (off by default)."),
            g("grok_claude_compat.sessions", "Grok: Claude sessions", Kind::Toggle, "grok's (staged) access to Claude Code sessions."),
            g("show_path", "Show the folder", Kind::Toggle, "Show the active tab's folder in each pane header (label · folder · email) and under each tab. Click it to copy, double click for Finder, right click for more."),
            g("show_email", "Show account email", Kind::Toggle, "Show each account's email in the pane header (Ctrl-a e). Accounts can override it."),
            g("privacy", "Privacy mode", Kind::Toggle, "Hide emails everywhere, doctor included, for screen sharing (Ctrl-a E)."),
            g("suggest_move_below", "Suggest moving tabs below (% 5h left)", Kind::Float { min: 0.0, max: 50.0, step: 5.0 }, "When a tab's account has less than this left, its header offers a one click move to the account with the most left. 0 turns it off."),
            g("refresh_secs", "Usage refresh (seconds)", Kind::Number { min: 60, max: 3600, step: 30 }, "How often usage is fetched per account (never more than once a minute)."),
            g("usage.auto_failover", "When an account runs out", Kind::Choice(&["ask", "auto", "off"]), "ask: a notice offers to move the tab to the account of the same provider with the most left, one yes (Ctrl-a F, a click, or \"move it\") moves it; auto: idle tabs move by themselves and it says so, busy ones are offered; off: nothing."),
            g("ui.blink_attention", "Blink when approval is needed", Kind::Toggle, "The Approvals button in the menu bar turns brick red and blinks slowly (once a second) while anything waits for your yes. Off: it stays solid red without blinking. The blink pauses while the terminal window is not in front."),
            g("tabs.jobs_tools", "Job tools for tab agents", Kind::Toggle, "Give the agent in each Claude and Grok tab a godterm server with only create_job, list_jobs, update_job, delete_job and adopt_loop, limited to that tab, plus a hint to prefer them over CronCreate and /loop (GodTerm jobs survive restarts and show in Loops & schedules). Each new job asks you first. Applies to tabs started or resumed from now on. Codex, Cursor, Antigravity and OpenCode tabs get the tools their CLI can take (docs/CLI_HARNESSES.md)."),
            g("tabs.cross_tab_messaging", "Cross-tab messaging & handoffs", Kind::Toggle, "Let tab agents discover sibling tabs (list_sibling_tabs), send structured handoffs or questions to another tab (send_tab_message), and read another tab's recent turns (read_sibling_tab). Messages are tagged with the sender tab's name and id. Turn off to isolate tabs from each other."),
            g("tabs.auto_approve_safe", "Auto-approve safe prompts", Kind::Toggle, "Automatically approve read-only, test, and lint permission prompts (cargo test, git status, pytest, etc.) across tabs. Destructive commands (rm -rf, git push, deploys, sudo) always require explicit review. Per-project overrides can also be configured in ~/.godterm/approval-policies.json."),
            g("codex_bin", "Codex CLI binary", Kind::Text, "Path to codex; empty uses PATH."),
            g("cursor_bin", "Cursor CLI binary", Kind::Text, "Path to cursor-agent or agent; empty detects either on PATH."),
            g("antigravity_bin", "Antigravity CLI binary", Kind::Text, "Path to agy; empty uses PATH."),
            g("opencode_bin", "OpenCode binary", Kind::Text, "Path to opencode; empty uses PATH."),
            g("web.enabled", "Web app", Kind::Toggle, "Serve GodTerm's interface to a browser on 127.0.0.1, and on this Mac's tailnet address (godterm web-url prints the links; tailscale serve gives the https one a phone needs for the mic). Starts or stops at once."),
            g("web.app_mode", "GodTerm.app launch mode", Kind::Choice(&["auto", "gui", "tui"]), "auto: launch silently as a headless backend and open the GUI when Web app is on (else Terminal TUI). gui: always run headless backend + GUI window with no Terminal window. tui: always open in iTerm/Terminal."),
            g("web.port", "Web app port", Kind::Number { min: 1024, max: 65535, step: 1 }, "The port it serves on 127.0.0.1 (and that tailscale serve proxies). A busy port is tried again every 5 seconds. GODTERM_WEB_PORT or --web-port override it for one run."),
            g("web.tailnet_sign_in", "Tailnet sign in", Kind::Toggle, "Sign in with no token any device logged into this Mac's own tailnet account (and the logins in [web] tailnet_users in config.toml), through tailscale serve or the tailnet address. Other tailnet users and tagged devices are refused. Off: the token link only."),
            g("web.tailnet_ip", "Serve on the tailnet address", Kind::Toggle, "Also listen on this Mac's tailnet IPv4 (plain http, for browsers that cannot resolve *.ts.net). Follows the address when it changes."),
            g("web.tab_avatars", "Tab avatars", Kind::Toggle, "Show a round avatar for every tab in the web app: a generated pixel picture by default, or a logo or image set from the tab menu or by the tab's agent (set_tab_avatar), with the harness as a small badge. Off: the plain status dot and harness mark. The web app can also turn it off per device."),
            g("web.embedded_browser", "Embedded browser", Kind::Toggle, "A browser inside GodTerm for building and checking sites locally: dev servers, local apps and pages that need no login. In the web app each tab gets a Browser button that opens it beside the terminal (address bar, back, forward, reload, live and clickable), and each tab's agent gets an embedded_browser tool (open, navigate, screenshot, snapshot, click, type, text, console, network, close) for its own tab only. All tabs share one separate Chrome or Chromium with its own empty throwaway profile, listening on 127.0.0.1 only, never your Chrome profiles, cookies or logins; a tab only sees and drives its own pages, though pages of different tabs share that throwaway profile's cookies. A tab's pages close with the tab, and the browser quits with GodTerm. Pages that need your accounts (Gmail, X) still go through BrowserSkill in your own Chrome. Off by default."),
            g("web.embedded_browser_max_pages", "Embedded browser pages", Kind::Number { min: 6, max: 200, step: 1 }, "How many pages the embedded browser keeps awake at once, counted over all tabs. Every tab can have 6 page tabs; pages that are asleep do not count. A safety limit for memory: each awake page uses roughly 100 MB."),
            g("web.embedded_browser_sleep_minutes", "Embedded browser page sleep (minutes)", Kind::Number { min: 0, max: 1440, step: 5 }, "A page nobody has looked at or driven for this long is put to sleep: its memory is released and its tab stays, with its address and scroll position. Opening it again reloads the page, so unsaved input in the page is gone. 0 never puts pages to sleep."),
            g("web.embedded_browser_bin", "Embedded browser program", Kind::Text, "Path to the Chrome, Chromium, Edge or Brave the embedded browser runs; empty finds one (Chrome first)."),
            g("web.ip_port", "Tailnet address port", Kind::Number { min: 1024, max: 65535, step: 1 }, "The port on the tailnet address. A busy port is tried again every 5 seconds."),
            g("usage.failover_pct", "Runs out below (% left)", Kind::Float { min: 0.0, max: 50.0, step: 1.0 }, "An account counts as running out under this much left (its binding limit, 5 hour or weekly), or when a tab says it hit its limit."),
        ],
        Section::Layout => vec![
            g("confirm_close", "Confirm closing a tab", Kind::Choice(&["busy", "always", "never"]), "busy: ask when the tab is working, waiting for an answer or has loops; always: whenever it runs; never. Closed tabs can be reopened (Ctrl-a W)."),
            g("tab_position", "Tab list position", Kind::Choice(&["left", "right", "top"]), "Where each pane lists its tabs. A pane can override it (Ctrl-a S)."),
            g("layout", "Pane layout", Kind::Choice(&["auto", "grid", "columns", "rows", "focus"]), "auto: 1, 2, 2+1, 2x2, 3x2, 3x3, paging past what fits at 40x10 per pane. grid uses Grid below; focus makes the focused pane large. Ctrl-a L cycles; drag pane borders to resize."),
            g("grid", "Grid (e.g. 3x2)", Kind::Text, "Columns x rows for layout = grid."),
            g("tab_list_columns", "Tab list width (columns)", Kind::Number { min: 0, max: 64, step: 2 }, "Width of the side tab lists, 22 to 64 columns (0: a share of the pane). From 36 each tab also shows its session's own title. A list dragged or resized with Ctrl-a < / > keeps its own width."),
            g("expand_collapsed_on_focus", "Expand collapsed panes on focus", Kind::Toggle, "A collapsed pane (a one row strip, Ctrl-a _, or a sideways column, Ctrl-a \\) expands when it gets the focus from keys or the assistant. Off: only a click on its strip or Ctrl-a _ expands it."),
            g("tab_model_bar", "Model bar in each pane", Kind::Toggle, "A row under each pane's tab with its harness's top models (Haiku, Sonnet, Opus; Grok's for Grok tabs), the current one highlighted. A click switches the tab with its own /model command, at once when it is idle, else after its turn (Ctrl-a # then a number). Hidden on panes under 12 rows. Codex, Cursor, Antigravity and OpenCode panes have no bar: pick their model inside the CLI."),
            g("tab_models.claude", "Model bar: Claude models", Kind::List, "Models for Claude tabs' model bar, comma separated (/model aliases, name=Label for a label), at most 4. Empty: the newest of each family Claude Code lists (Haiku, Sonnet, Opus, Fable). Note: Claude Code's /model also saves the model as the account's default for new sessions."),
            g("tab_models.grok", "Model bar: Grok models", Kind::List, "Models for Grok tabs' model bar, comma separated (model ids, id=Label for a label), at most 4. Empty: the first models `grok models` lists."),
            g("ungrouped_tabs", "Ungrouped tabs", Kind::Choice(&["bottom", "top"]), "Where tabs outside any group sit in a tab list: under the groups, or above them (pinned tabs are always first)."),
            g("usage_colors", "Usage colors", Kind::Choice(&["gradient", "bands", "mono"]), "By percent left: gradient blends sage, sand and clay; bands uses five steps (75+, 50, 25, 10, under 10); mono is gray, bright under 10%. Under 10% is bold, under 5% gets a ▼."),
        ],
        Section::Accounts => {
            let mut v = vec![];
            for (i, a) in cfg.accounts.iter().enumerate() {
                let n = a.display().to_string();
                let acc = |k: &'static str, label: &str, kind: Kind, help: &'static str, inherit: bool, is_soon: bool| Setting {
                    key: Key::Account(i, k),
                    label: format!("{n}: {label}"),
                    kind,
                    help,
                    soon: is_soon,
                    inherit,
                    group: "",
                    hidden: None,
                };
                v.push(acc("label", "label", Kind::Text, "Name shown in the pane header and status bar.", false, false));
                v.push(acc("harness", "harness", Kind::Choice(crate::harness::NAMES), "The coding agent: claude, grok, codex, cursor, antigravity or opencode. OpenCode uses its shared login store; the rest isolate logins per account. Restart tabs after a change.", false, false));
                v.push(acc("color", "color", Kind::Choice(&crate::theme::ROTATION), "Accent color of the account.", false, false));
                v.push(acc("cwd", "default folder", Kind::Text, "Folder new tabs of this account start in.", false, false));
                v.push(acc("new_tab_base", "new tab base", Kind::Text, "Base folder for this account's new tabs.", true, false));
                v.push(acc("args", "extra args", Kind::List, "Extra command line arguments for this account, comma separated.", false, false));
                v.push(acc("permission_mode", "permission mode", Kind::Choice(MODES), "Overrides the global permission mode for this account.", true, false));
                v.push(acc("auto_trust", "auto trust", Kind::Toggle, "Overrides auto trust for this account.", true, false));
                v.push(acc("show_email", "show email", Kind::Toggle, "Overrides show email for this account.", true, false));
                v.push(acc("scrollback_lines", "history lines", Kind::Number { min: 0, max: 100_000, step: 500 }, "Overrides the history kept per tab for this account.", true, false));
            }
            v
        }
        Section::Voice => voice_rows(cfg, false),
        Section::Assistant => assistant_rows(cfg, false),
        Section::Memory => vec![
            g("memory_saver", "Memory saver", Kind::Toggle, "Low memory profile (Ctrl-a Z, the Mem button): 200 lines of history on screen, none in the background, lazy restore, idle background tabs paused, caches dropped, voice helpers stopped when idle, small queues."),
            g("suspend_idle_after", "Pause idle background tabs after", Kind::Text, "With the memory saver: e.g. 10m, 30m, off. A paused tab (zz) stops its claude and resumes the conversation when you open it. Never a working, waiting or looping tab."),
            g("scrollback_lines", "History lines per tab", Kind::Number { min: 0, max: 100_000, step: 500 }, "Scrollback kept for the tab on screen; 0 keeps none. Accounts can override it."),
            g("background_scrollback_lines", "History for background tabs", Kind::Number { min: 0, max: 100_000, step: 100 }, "Tabs not on screen keep at most this much; trimmed when they go to the background."),
            g("writer_queue_kb", "Input queue per tab", Kind::Number { min: 16, max: 65536, step: 64 }, "Writes queued to a tab before more input is dropped (new tabs)."),
            g("pty_read_buffer_kb", "Read buffer per tab (KB)", Kind::Number { min: 1, max: 256, step: 4 }, "Bytes read from claude at a time (new tabs)."),
            g("transcript_cache", "Parsed sessions cached", Kind::Number { min: 0, max: 1000, step: 10 }, "Sessions kept parsed in memory per account; older ones are read again when needed."),
            g("usage_history", "Usage samples kept", Kind::Number { min: 0, max: 1000, step: 10 }, "5 hour usage samples kept per account (the dashboard trend)."),
            g("voice_idle_stop_min", "Stop voice helpers when idle (min)", Kind::Number { min: 0, max: 240, step: 5 }, "In push to talk, stop whisper-server and Kokoro after this many idle minutes (0: keep them). The memory saver uses 5."),
            g("viz.reduced_motion", "Reduced motion (live map)", Kind::Toggle, "The live map draws 8 frames a second with fewer particles (it does with the memory saver too)."),
        ],
        Section::Keys
        | Section::About
        | Section::Setup
        | Section::Browser
        | Section::Sync
        | Section::Git => {
            vec![]
        }
    }
}

pub fn current(cfg: &Config, s: &Setting) -> Option<toml::Value> {
    let root = toml::Value::try_from(cfg).ok()?;
    match &s.key {
        Key::Global(k) => {
            let mut v = &root;
            for part in k.split('.') {
                v = v.get(part)?;
            }
            if *k == "voice.talk_level" && v.as_str() == Some("") {
                return Some(toml::Value::String("normal".into()));
            }
            Some(v.clone())
        }
        Key::Account(i, k) => root.get("account")?.get(*i)?.get(*k).cloned(),
    }
}

pub fn display(cfg: &Config, s: &Setting) -> String {
    if s.kind == Kind::Secret {
        return match crate::voice::grok_tts::key_saved() {
            Some(true) => format!("saved ({})", crate::voice::grok_tts::key_store().place()),
            Some(false) => "not set".into(),
            None => "checking...".into(),
        };
    }
    match current(cfg, s) {
        None if s.inherit => "inherit".into(),
        None => String::new(),
        Some(toml::Value::Boolean(b)) => if b { "on" } else { "off" }.into(),
        Some(toml::Value::String(t)) => t,
        Some(toml::Value::Integer(n)) => n.to_string(),
        Some(toml::Value::Float(f)) => fmt_float(f),
        Some(toml::Value::Array(a)) => a
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| v.to_string())
            })
            .collect::<Vec<_>>()
            .join(", "),
        Some(other) => other.to_string(),
    }
}

pub fn describe(cfg: &Config, s: &Setting) -> Option<String> {
    let v = display(cfg, s);
    match s.key {
        Key::Global("voice.tts_engine") => {
            crate::voice::catalog::engine_line(&v).map(str::to_string)
        }
        Key::Global("voice.kokoro_voice") => crate::voice::catalog::kokoro_label(&v),
        Key::Global("voice.local.ming_voice") => {
            crate::voice::catalog::ming_label(&v).map(str::to_string)
        }
        _ => None,
    }
}

pub fn fmt_float(f: f64) -> String {
    let s = format!("{f:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" {
        "0".into()
    } else {
        s.to_string()
    }
}

pub fn stepped(cfg: &Config, s: &Setting, dir: i64) -> Option<Item> {
    let cur = current(cfg, s);
    Some(match &s.kind {
        Kind::Toggle => {
            let b = match &cur {
                Some(toml::Value::Boolean(b)) => *b,
                _ => match &s.key {
                    Key::Account(_, "auto_trust") => cfg.auto_trust,
                    Key::Account(_, "show_email") => cfg.show_email,
                    _ => false,
                },
            };
            value(!b)
        }
        Kind::Choice(opts) => {
            let opts: Vec<String> = opts.iter().map(|o| o.to_string()).collect();
            value(cycle(&opts, cur.as_ref(), dir)?)
        }
        Kind::Pick(opts) => value(cycle(opts, cur.as_ref(), dir)?),
        Kind::Number { min, max, step } => {
            let n = cur.as_ref().and_then(|v| v.as_integer()).unwrap_or(*min);
            value((n + dir * step).clamp(*min, *max))
        }
        Kind::Float { min, max, step } => {
            let f = cur.as_ref().and_then(|v| v.as_float()).unwrap_or(*min);
            let f = ((f + dir as f64 * step).clamp(*min, *max) * 100.0).round() / 100.0;
            value(f)
        }
        Kind::Text | Kind::List | Kind::Secret => return None,
    })
}

fn cycle(opts: &[String], cur: Option<&toml::Value>, dir: i64) -> Option<String> {
    if opts.is_empty() {
        return None;
    }
    let now = match cur {
        Some(toml::Value::String(s)) => s.clone(),
        Some(toml::Value::Integer(n)) => n.to_string(),
        Some(toml::Value::Float(f)) => fmt_float(*f),
        _ => String::new(),
    };
    let n = opts.len() as i64;
    let next = match opts.iter().position(|o| *o == now) {
        Some(i) => (i as i64 + dir).rem_euclid(n) as usize,
        None => 0,
    };
    Some(opts[next].clone())
}

#[derive(Debug, Clone, Default)]
pub struct AudioLists {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub models: Vec<String>,
    pub kokoro_voices: Vec<String>,
    pub say_voices: Vec<String>,

    pub grok_voices: Vec<String>,
}

pub static AUDIO_LISTS: std::sync::Mutex<Option<AudioLists>> = std::sync::Mutex::new(None);

#[derive(Debug, Clone, PartialEq)]
pub enum ListState {
    NotStarted,
    Detecting,
    Done,

    Failed(String),
}

pub static LIST_STATE: std::sync::Mutex<ListState> = std::sync::Mutex::new(ListState::NotStarted);

pub fn list_state() -> ListState {
    LIST_STATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn start_audio_lists(vc: &crate::config::VoiceCfg, retry: bool) {
    {
        let mut st = LIST_STATE.lock().unwrap_or_else(|e| e.into_inner());
        match &*st {
            ListState::Detecting => return,
            ListState::Done | ListState::Failed(_) if !retry => return,
            _ => {}
        }
        *st = ListState::Detecting;
    }
    let vc = vc.clone();
    std::thread::spawn(move || detect_audio_lists(&vc));
}

fn within<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(crate::voice::LIST_TIMEOUT).ok()
}

#[cfg(test)]
pub static HANG_LISTS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn detect_audio_lists(vc: &crate::config::VoiceCfg) {
    #[cfg(test)]
    if HANG_LISTS.load(std::sync::atomic::Ordering::SeqCst) {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    }
    let mut failed: Vec<&str> = vec![];
    let inputs = match crate::voice::input_devices_timed(&vc.ffmpeg) {
        Ok(v) => v,
        Err(_) => {
            failed.push("microphones");
            vec![]
        }
    };
    let outputs = within(crate::voice::player::output_devices).unwrap_or_else(|| {
        failed.push("speakers");
        vec![]
    });
    let dir = crate::config::expand_tilde(&vc.model)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default();
    let mut models: Vec<String> = std::fs::read_dir(&dir)
        .map(|it| {
            it.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("ggml-") && n.ends_with(".bin"))
                })
                .map(|p| crate::config::tilde(&p))
                .collect()
        })
        .unwrap_or_default();
    models.sort();
    let kokoro_voices =
        crate::voice::tts::kokoro_voices(&crate::config::expand_tilde(&vc.kokoro_voices));
    let say_voices = crate::voice::say_voices();
    crate::voice::grok_tts::refresh_key_status();
    let grok_voices = if crate::voice::engines::chain(vc).contains(&"grok") {
        crate::voice::grok_tts::live_voices(&vc.grok)
    } else {
        vec![]
    };
    *AUDIO_LISTS.lock().unwrap_or_else(|e| e.into_inner()) = Some(AudioLists {
        inputs,
        outputs,
        models,
        kokoro_voices,
        say_voices,
        grok_voices,
    });
    *LIST_STATE.lock().unwrap_or_else(|e| e.into_inner()) = if failed.is_empty() {
        ListState::Done
    } else {
        ListState::Failed(format!("{} did not answer in time", failed.join(" and ")))
    };
}

fn with_default(first: &str, rest: &[String]) -> Vec<String> {
    let mut v = vec![first.to_string()];
    v.extend(rest.iter().filter(|r| r.as_str() != first).cloned());
    v
}

fn pick_or_text(list: Option<Vec<String>>) -> Kind {
    match list {
        Some(v) if v.len() > 1 => Kind::Pick(v),
        _ => Kind::Text,
    }
}

const NOISE_FLOORS: &[&str] = &[
    "auto", "-75", "-70", "-65", "-60", "-55", "-50", "-45", "-40",
];

struct Rows {
    v: Vec<Setting>,
    all: bool,
    group: &'static str,
}

impl Rows {
    fn new(all: bool) -> Rows {
        Rows {
            v: vec![],
            all,
            group: "",
        }
    }

    fn group(&mut self, g: &'static str) {
        self.group = g;
    }

    fn add(&mut self, mut s: Setting) {
        s.group = self.group;
        self.v.push(s);
    }

    fn when(&mut self, cond: bool, applies: &str, s: Setting) {
        if cond {
            self.add(s);
        } else if self.all {
            let mut s = s;
            s.hidden = Some(format!("applies when {applies}"));
            self.add(s);
        }
    }
}

pub const COLLAPSED_BY_DEFAULT: &[&str] = &["Advanced and debugging"];

fn talk_back_rows(r: &mut Rows, cfg: &Config, l: Option<&AudioLists>) {
    let vc = &cfg.voice;
    let on = vc.tts && vc.tts_engine != "off";
    let eng = vc.tts_engine.as_str();
    r.group("Talk back");
    r.add(g(
        "voice.tts",
        "Talk back",
        Kind::Toggle,
        "Spoken replies, confirmations and announcements. Off means text only. The same switch as Spoken replies in the web voice menu.",
    ));
    r.when(vc.tts, "talk back is on", g("voice.tts_engine", "Voice engine", Kind::Choice(crate::voice::catalog::engine_choices()), "kokoro: built in, the default and recommended, local. chatterbox and ming: optional local voices on Apple Silicon (install below). say: the macOS voices, local. grok: xAI's cloud voices (the spoken text is sent to xAI). off: silent."));
    let others: Vec<&str> = ["kokoro", "say", "grok"]
        .into_iter()
        .filter(|e| *e != eng)
        .collect();
    let _ = &others;
    r.when(on, "talk back is on", g("voice.tts_fallback", "Fallback engines", Kind::List, "Tried in order when the engine fails or gives no audio in time, comma separated: any of the engines other than the one above (kokoro, say, grok)."));
    r.when(
        on,
        "talk back is on",
        g(
            "voice.tts_volume",
            "Volume",
            Kind::Float {
                min: 0.0,
                max: 1.0,
                step: 0.1,
            },
            "0 to 1, every engine.",
        ),
    );
    r.when(
        on,
        "talk back is on",
        g(
            "voice.output_device",
            "Output device",
            pick_or_text(l.map(|l| with_default("default", &l.outputs))),
            "Where talk back plays.",
        ),
    );

    let grok = on && eng == "grok";
    let sources = crate::voice::grok_tts::sources(cfg);
    let mut ids: Vec<String> = vec!["auto".into()];
    ids.extend(sources.iter().map(|s| s.id.clone()));
    r.when(grok, "engine = grok", g("voice.grok.auth", "Grok: sign in with", Kind::Choice(&["oauth", "api_key"]), "oauth: a grok login (the Grok Build login of a grok account here, or the main ~/.grok); api_key: an xAI API key from console.x.ai, kept in the Keychain. Shared with Grok speech recognition."));
    r.when(grok && vc.grok.auth == "api_key", "engine = grok and sign in = api_key", g(XAI_KEY, "Grok: xAI API key", Kind::Secret, "Typed masked and kept in the Keychain (service GodTerm-xai-api-key), never in config.toml. Test checks it; Remove deletes it."));
    r.when(grok && vc.grok.auth != "api_key", "engine = grok and sign in = oauth", Setting {
        label: "Grok login".to_string(),
        ..g("voice.grok.source", "", Kind::Pick(ids), "auto: the first logged in grok account, then the main ~/.grok. Or one account, or main. The token is read when speaking and never logged.")
    });
    let voices = l
        .map(|l| l.grok_voices.clone())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| {
            crate::voice::grok_tts::KNOWN_VOICES
                .iter()
                .map(|s| s.to_string())
                .collect()
        });
    r.when(
        grok,
        "engine = grok",
        g(
            "voice.grok.voice",
            "Grok: voice",
            Kind::Pick(voices),
            "An xAI voice (eve, ara, leo, rex, sal, ...). Preview plays a sample.",
        ),
    );
    r.when(
        grok,
        "engine = grok",
        g(
            "voice.grok.speed",
            "Grok: speed",
            Kind::Float {
                min: 0.7,
                max: 1.5,
                step: 0.05,
            },
            "Speaking rate, 0.7 to 1.5; 1.0 is normal.",
        ),
    );
    r.when(
        grok,
        "engine = grok",
        g(
            "voice.grok.language",
            "Grok: language",
            Kind::Text,
            "BCP-47 code (en, es-ES, fr, ...) or auto.",
        ),
    );
    r.when(
        grok,
        "engine = grok",
        g(
            "voice.grok.timeout_ms",
            "Grok: timeout (ms)",
            Kind::Number {
                min: 1000,
                max: 15000,
                step: 500,
            },
            "No audio within this many milliseconds: the sentence goes to the fallback.",
        ),
    );
    let kokoro = on && eng == "kokoro";
    r.when(
        kokoro,
        "engine = kokoro",
        g(
            "voice.kokoro_voice",
            "Kokoro: voice",
            Kind::Pick(crate::voice::catalog::kokoro_choices(
                &l.map(|l| l.kokoro_voices.clone()).unwrap_or_default(),
            )),
            "The 28 English voices, American then British, female then male, with the official grade (A best). Preview speaks a short line. Or say \"use the Bella voice\".",
        ),
    );
    local_voice_rows(r, cfg);
    r.when(
        on && matches!(eng, "kokoro" | "say" | "chatterbox" | "ming"),
        "engine = kokoro, chatterbox, ming or say",
        g(
            "voice.tts_speed",
            "Speed",
            Kind::Float {
                min: 0.5,
                max: 2.0,
                step: 0.1,
            },
            "Speaking rate, 0.5 to 2; 1.0 is normal.",
        ),
    );
    r.when(kokoro, "engine = kokoro", g("voice.tts_provider", "Kokoro: runs on", Kind::Choice(&["cpu", "coreml"]), "cpu loads in a fraction of a second; CoreML loads slower and is not faster for this model."));
    r.when(kokoro, "engine = kokoro", g("voice.tts_unload_after_s", "Kokoro: unload after (s)", Kind::Number { min: 0, max: 3600, step: 60 }, "Free the model (about 800 MB) after this many idle seconds; it reloads in a fraction of a second. 0 keeps it loaded."));
    let local = on && matches!(eng, "chatterbox" | "ming");
    r.when(local, "engine = chatterbox or ming", g("voice.tts_unload_after_s", "Local voice: unload after (s)", Kind::Number { min: 0, max: 3600, step: 60 }, "Stop the voice helper and free its memory (4 to 5 GB) after this many idle seconds; it starts again in a few seconds when needed (Kokoro speaks meanwhile). 0 keeps it loaded."));
    r.when(
        on && eng == "say",
        "engine = say",
        g(
            "voice.tts_voice",
            "say: voice",
            pick_or_text(l.map(|l| with_default("system", &l.say_voices))),
            "The macOS voice. Preview plays a sample.",
        ),
    );
}

pub const LOCAL_INSTALL: &[(&str, &str)] = &[
    ("chatterbox", "voice.local_install.chatterbox"),
    ("ming", "voice.local_install.ming"),
];

pub fn local_install_row(key: &Key) -> Option<&'static str> {
    LOCAL_INSTALL
        .iter()
        .find(|(_, k)| *key == Key::Global(k))
        .map(|(id, _)| *id)
}

fn local_voice_rows(r: &mut Rows, cfg: &Config) {
    use crate::voice::local_tts;
    let vc = &cfg.voice;
    let on = vc.tts && vc.tts_engine != "off";
    let eng = vc.tts_engine.as_str();
    if local_tts::supported() || r.all {
        let help: &'static str = "Optional local voices beside Kokoro, on this Mac only. Enter shows what the install needs (size, memory, speed, license) and asks first; when installed, Enter removes it.";
        for (i, (_, key)) in LOCAL_INSTALL.iter().enumerate() {
            let label = format!("{}: install", local_tts::LOCALS[i].name);
            r.when(
                local_tts::supported(),
                "this is a Mac with Apple Silicon",
                g(key, &label, Kind::Toggle, help),
            );
        }
    }
    r.when(on && eng == "chatterbox", "engine = chatterbox", g("voice.local.chatterbox_ref", "Chatterbox: voice clip", Kind::Text, "A WAV of the voice to clone (over 5 seconds of clear speech); empty for its own voice. Choose... picks a file. Preview speaks a short line."));
    r.when(on && eng == "ming", "engine = ming", g("voice.local.ming_voice", "Ming: voice", Kind::Pick(crate::voice::catalog::ming_choices()), "US_Emma, US_Stella, US_James, UK_George, UK_Charlotte, or design (a voice made from the description). Preview speaks a short line."));
    r.when(
        on && eng == "ming" && vc.local.ming_voice == "design",
        "engine = ming and voice = design",
        g(
            "voice.local.ming_design",
            "Ming: voice description",
            Kind::Text,
            "Describe the voice, e.g. a calm, warm male narrator in his forties.",
        ),
    );
}

fn voice_rows(cfg: &Config, all: bool) -> Vec<Setting> {
    let lists = AUDIO_LISTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let l = lists.as_ref();
    let vc = &cfg.voice;
    let mut r = Rows::new(all);
    r.group("Listening");
    r.add(g("voice.mode", "Mode", Kind::Choice(&["push", "wake", "open"]), "push: Ctrl-a space or the Mic button. wake: listening for the wake word. open: open mic, every utterance is a command (a red OPEN MIC shows while on)."));
    let hands_free = vc.mode != "push";
    r.when(
        hands_free,
        "mode = wake or open",
        g(
            "voice.wake_words",
            "Wake words",
            Kind::List,
            "Comma separated, e.g. hey god, god term (hey go still works).",
        ),
    );
    r.when(hands_free, "mode = wake or open", g("voice.wake_sensitivity", "Wake sensitivity", Kind::Float { min: 0.5, max: 1.0, step: 0.05 }, "0.5 loose to 1.0 exact: how close a heard phrase must be to a wake word or a learned alias."));
    r.when(
        vc.mode == "open",
        "mode = open",
        g(
            "voice.open_mic_sleep_min",
            "Open mic sleeps after (min)",
            Kind::Number {
                min: 0,
                max: 240,
                step: 5,
            },
            "Silent minutes before open mic goes back to waiting for the wake word. 0: never.",
        ),
    );
    r.add(g("voice.wake_follow_up_s", "After the wake word alone (s)", Kind::Number { min: 3, max: 30, step: 1 }, "Say the wake word alone and GodTerm answers \"Yes?\"; what you say within this many seconds is the command."));
    r.add(g("voice.direct_reply", "Direct mode replies", Kind::Choice(&["auto", "sentences"]), "Talking to one tab directly (Ctrl-a K, or \"let me talk to that tab\"): auto says the tab's reply as it is, in its own words, and you cut it off by talking; sentences says only its first sentences. Once \"How much is said\" is chosen, that level decides instead. Lists, options and questions are always said, and code and tables are never read out."));
    r.add(g(
        "voice.direct_sentences",
        "Direct mode: sentences said",
        Kind::Number {
            min: 1,
            max: 10,
            step: 1,
        },
        "How many sentences of a tab's reply are said in direct mode when replies are set to sentences.",
    ));
    r.add(g(
        "voice.direct_follow",
        "Direct mode follows the active tab",
        Kind::Toggle,
        "off: direct mode stays with the tab you started it on until you move it. on: when you switch to another running tab, in the app or in the web app, your voice moves to that tab after a moment and GodTerm says who you are talking to now.",
    ));
    r.add(g("voice.pause_default_s", "Pause: default (s)", Kind::Number { min: 10, max: 3600, step: 30 }, "\"Hold on\" without a duration stops acting on speech this many seconds; the wake word resumes sooner."));
    r.add(g(
        "voice.pause_max_s",
        "Pause: longest (s)",
        Kind::Number {
            min: 60,
            max: 14400,
            step: 300,
        },
        "The longest pause the assistant may set, in seconds (\"give me an hour\").",
    ));
    r.add(g(
        "voice.enabled",
        "Start at launch",
        Kind::Toggle,
        "Superseded: the mic starts off and reopens at launch only when it was on the last time GodTerm quit (a restart or relaunch).",
    ));
    r.add(g(
        "voice.mute_on_start",
        "Start muted",
        Kind::Toggle,
        "Start with the mic muted (the red MUTED button or Ctrl-a X unmutes).",
    ));
    r.add(g("voice.instant_commands", "Instant one-word commands", Kind::Toggle, "stop, yes, no, approve, deny, sleep, stop talking, next tab, previous tab run at once when they are the whole utterance; everything else goes to the assistant."));
    r.add(g("voice.headphone_tap", "Headphone tap", Kind::Toggle, "Play/pause on your headphones (AirPods or headset tap, EarPods button) or the media key turns the mic on or off; what is being said is never cut off. GodTerm takes Now Playing while this is on, so the press does not reach Music or Spotify; off gives it back. With the headset mic open (call mode) the stop is its mute gesture on macOS 14 and later; before 14, stop from the screen or by voice. macOS only for now."));

    r.group("Microphone");
    r.add(g(
        "voice.device",
        "Microphone",
        pick_or_text(l.map(|l| with_default("default", &l.inputs))),
        "The input device. Test mic shows the live level and what was heard.",
    ));
    r.add(g("voice.capture", "Capture", Kind::Choice(&["auto", "apple", "ffmpeg"]), "apple: Apple voice processing through godterm-speech (echo cancellation, noise suppression, gain, Voice Isolation); ffmpeg: plain capture; auto: apple on macOS with the default mic, else ffmpeg."));
    let apple_cap = vc.capture != "ffmpeg";
    r.when(apple_cap, "capture = apple or auto", g("voice.voice_processing", "Apple voice processing", Kind::Toggle, "Echo cancellation, noise suppression and gain control. Pick Voice Isolation with Open macOS mic modes."));
    r.when(
        !(apple_cap && vc.voice_processing),
        "Apple voice processing is off (it cleans the signal itself)",
        g(
            "voice.denoise",
            "Noise suppression",
            Kind::Choice(&["auto", "on", "off"]),
            "RNNoise before the endpointer for fans, hum and keys (not voices).",
        ),
    );
    r.add(g(
        "voice.gain_db",
        "Gain (dB)",
        Kind::Float {
            min: -12.0,
            max: 24.0,
            step: 1.0,
        },
        "Boost a quiet mic or tame a hot one, in dB. The meter turns amber near clipping.",
    ));

    r.group("Speech recognition");
    r.add(g("voice.engine", "Recognizer", Kind::Choice(&["auto", "apple", "whisper", "grok"]), "apple: Apple's on-device recognizer (macOS 26+); whisper: whisper.cpp, local; auto: Apple when available, else whisper; grok: xAI's cloud recognizer: your microphone audio (each utterance, after the speaker lock) is sent to xAI."));
    let whisper = vc.engine == "whisper" || vc.engine == "auto";
    let grok = vc.engine == "grok";
    r.add(g(
        "voice.language",
        "Language",
        Kind::Text,
        "Spoken language code, e.g. en, or auto (Grok).",
    ));
    r.when(
        whisper,
        "engine = whisper or auto",
        g(
            "voice.model",
            "Whisper model",
            pick_or_text(l.map(|l| l.models.clone())),
            "The ggml model for final transcripts (large-v3-turbo is accurate and quick).",
        ),
    );
    r.when(
        whisper,
        "engine = whisper or auto",
        g(
            "voice.partial_model",
            "Live partials",
            Kind::Choice(&["auto", "main", "off"]),
            "Partial transcripts while you talk: auto uses the small wake model when there is one.",
        ),
    );
    r.when(
        whisper,
        "engine = whisper or auto",
        g(
            "voice.wake_model",
            "Wake word model",
            Kind::Text,
            "auto, off, or a path to a small model that screens for the wake word.",
        ),
    );
    r.when(
        whisper,
        "engine = whisper or auto",
        g(
            "voice.whisper_threads",
            "Threads",
            Kind::Number {
                min: 0,
                max: 16,
                step: 1,
            },
            "CPU threads for whisper; 0 picks about half of the idle cores.",
        ),
    );
    r.when(whisper, "engine = whisper or auto", g("voice.beam_size", "Beam size", Kind::Number { min: 1, max: 8, step: 1 }, "1 to 8: beam search for final transcripts (5 is more accurate; 1 is greedy and quicker)."));
    r.when(whisper, "engine = whisper or auto", g("voice.stt_unload_after_s", "Speech model: unload after (s)", Kind::Number { min: 0, max: 3600, step: 60 }, "Stop the whisper server and free its memory (about 2 GB) after this many seconds with the mic muted or in push to talk and unused; it loads again when you talk or unmute, and what you say meanwhile is kept. Voice off always frees it. 0 keeps it loaded."));
    r.when(whisper, "engine = whisper or auto", g("voice.whisper_vad", "Whisper VAD", Kind::Toggle, "whisper.cpp's own voice activity detection trims non speech inside each utterance (a 1 MB model, fetched once)."));

    let sources = crate::voice::grok_tts::sources(cfg);
    let mut ids: Vec<String> = vec!["auto".into()];
    ids.extend(sources.iter().map(|s| s.id.clone()));
    r.when(grok, "engine = grok", g("voice.grok.auth", "Grok: sign in with", Kind::Choice(&["oauth", "api_key"]), "The xAI login, shared with Grok talk back: oauth is a grok login (a grok account here, or the main ~/.grok); api_key an xAI API key, kept in the Keychain."));
    r.when(grok && vc.grok.auth == "api_key", "engine = grok and sign in = api_key", g(XAI_KEY, "Grok: xAI API key", Kind::Secret, "Typed masked and kept in the Keychain (GodTerm-xai-api-key), never in config.toml. Shared with Grok talk back."));
    r.when(grok && vc.grok.auth != "api_key", "engine = grok and sign in = oauth", Setting {
        label: "Grok login".to_string(),
        ..g("voice.grok.source", "", Kind::Pick(ids), "auto: the first logged in grok account, then the main ~/.grok. Shared with Grok talk back; the token is never logged.")
    });
    r.when(
        grok,
        "engine = grok",
        g(
            "voice.grok_stt.timeout_ms",
            "Grok: timeout (ms)",
            Kind::Number {
                min: 1000,
                max: 30000,
                step: 500,
            },
            "No text within this many milliseconds: the utterance goes to the fallback.",
        ),
    );
    r.when(
        grok,
        "engine = grok",
        g(
            "voice.grok_stt.local_partials",
            "Live partials (local)",
            Kind::Toggle,
            "Show partial transcripts from whisper or Apple, on this Mac, while you talk.",
        ),
    );
    r.when(grok, "engine = grok", g("voice.grok_stt.fallback", "Fallback", Kind::Choice(&["whisper", "apple"]), "Used when Grok fails or is slow (then the other local one). A lasting failure (no login, no credits) skips Grok for 5 minutes."));

    r.group("Background voices");
    r.add(g("voice.speaker_lock", "Speaker lock", Kind::Choice(&["off", "open_mic_only", "always"]), "Only your voice gets through: utterances that do not sound like you (a phone call, a TV) are ignored before transcription. open_mic_only checks open mic; always every hands free utterance. Needs Train my voice."));
    let lock = vc.speaker_lock != "off";
    r.when(lock, "speaker lock is on", g("voice.speaker_threshold", "Threshold", Kind::Float { min: 0.0, max: 0.9, step: 0.02 }, "Score needed to count as you, 0 to 0.9. 0 uses the one calibrated when you trained your voice."));
    r.when(
        lock,
        "speaker lock is on",
        g(
            "voice.speaker_margin",
            "Margin",
            Kind::Float {
                min: -0.2,
                max: 0.2,
                step: 0.02,
            },
            "Added to the calibrated threshold, -0.2 to 0.2: higher is stricter.",
        ),
    );
    r.when(lock, "speaker lock is on", g("voice.speaker_model", "Speaker model", Kind::Text, "auto (WeSpeaker ResNet34 in ~/.cache/godterm-models), or a path to another ONNX speaker embedding model."));
    r.add(g("voice.near_field", "Ignore far-away speech", Kind::Toggle, "Drop speech much quieter and duller than your voice (a speakerphone or TV across the room)."));
    r.when(
        vc.near_field,
        "ignore far-away speech is on",
        g(
            "voice.near_field_db",
            "Far away below (dB)",
            Kind::Float {
                min: 6.0,
                max: 30.0,
                step: 1.0,
            },
            "How many dB under your usual level counts as far away.",
        ),
    );

    talk_back_rows(&mut r, cfg, l);

    r.group("Talk back behavior");
    r.add(g(
        "voice.speaker_muted",
        "Speaker mute",
        Kind::Toggle,
        "Nothing is said out loud; answers still show as text. Separate from the mic mute (Ctrl-a O, or say \"be quiet\").",
    ));
    r.add(g(
        "assistant.speak_typed",
        "Speak replies to typed messages",
        Kind::Toggle,
        "off: a typed message gets a text answer only; a spoken one is answered out loud (unless the speaker is muted).",
    ));
    r.add(g(
        "voice.talk_level",
        "How much is said",
        Kind::Choice(crate::app_talkback::TalkLevel::NAMES),
        "How talkative the spoken voice is; what is written never changes. brief: one short sentence, the answer only, and in direct mode the first sentence of a tab's reply. normal: a couple of sentences, and in direct mode the opening of the reply. detailed: full spoken detail, and in direct mode the whole reply. Questions and numbered options a tab asks are said at every level.",
    ));
    r.add(g(
        "voice.speak_confirm",
        "Confirmations",
        Kind::Toggle,
        "Short confirmations like \"sent\" and \"new tab\".",
    ));
    r.add(g(
        "voice.announce",
        "Announcements",
        Kind::Toggle,
        "Say when a background tab needs approval or finishes.",
    ));
    r.add(g(
        "voice.conversation",
        "Conversation mode",
        Kind::Toggle,
        "After talking back, listen for a reply without the wake word (wake mode).",
    ));
    r.add(g("voice.barge_in", "Barge-in", Kind::Toggle, "Talking over a reply stops it and takes what you say as the next request. It needs words: noise, coughs and its own voice never count."));
    r.when(
        vc.barge_in,
        "barge-in is on",
        g(
            "voice.barge_margin_db",
            "Barge-in margin (dB)",
            Kind::Float {
                min: 6.0,
                max: 30.0,
                step: 1.0,
            },
            "How many dB over the threshold speech must be to cut through.",
        ),
    );
    r.when(
        vc.barge_in,
        "barge-in is on",
        g(
            "voice.barge_in_min_words",
            "Barge-in words",
            Kind::Number {
                min: 1,
                max: 6,
                step: 1,
            },
            "Real words heard over a reply before it stops (a command like \"stop\" stops it at once). Noise, coughs and fillers never do.",
        ),
    );
    r.when(
        vc.barge_in,
        "barge-in is on",
        g(
            "voice.barge_in_duck",
            "Duck while deciding",
            Kind::Toggle,
            "Lower the reply's volume for a moment while it checks whether you said words.",
        ),
    );
    r.add(g(
        "voice.chime",
        "Wake chime",
        Kind::Toggle,
        "A short sound when the wake word is heard.",
    ));
    r.add(g("voice.pronounce", "Pronunciation fixes", Kind::List, "word=spoken form, comma separated, applied before speaking. E.g. godterm=clawed go, CLI=C L I."));

    r.group("Advanced and debugging");
    r.add(g(
        "voice.vad_threshold",
        "Speech threshold",
        Kind::Float {
            min: 1.5,
            max: 10.0,
            step: 0.5,
        },
        "Speech starts this many times above the noise floor (the bar on the meter).",
    ));
    r.add(g(
        "voice.end_silence_ms",
        "Silence timeout (ms)",
        Kind::Number {
            min: 300,
            max: 3000,
            step: 100,
        },
        "Milliseconds of silence that end an utterance.",
    ));
    r.add(g(
        "voice.connective_hold_ms",
        "Unfinished sentence wait (ms)",
        Kind::Number {
            min: 0,
            max: 4000,
            step: 250,
        },
        "Extra silence allowed when what you said so far ends with \"and\", \"so\", \"um\" or a comma, so a pause mid sentence does not send it. 0: off.",
    ));
    r.add(g(
        "voice.brainstorm_timeout_min",
        "Brainstorm ends after (min)",
        Kind::Number {
            min: 1,
            max: 120,
            step: 1,
        },
        "Brainstorm mode (Ctrl-a B, or say \"brainstorm mode\"): silent minutes before it ends; the draft stays in the box.",
    ));
    r.add(g(
        "voice.brainstorm_suggest",
        "Suggest brainstorm mode",
        Kind::Toggle,
        "When speech sounds unfinished, suggest brainstorm mode (at most every few minutes).",
    ));
    r.add(g(
        "voice.updates",
        "Update mode",
        Kind::Toggle,
        "Keep me posted: say what changed in each active project as things move (or say \"update mode\", \"stop updates\"). Voice off: shown in the assistant panel.",
    ));
    r.add(g(
        "voice.updates_gap_s",
        "Updates at most every (s)",
        Kind::Number {
            min: 15,
            max: 600,
            step: 15,
        },
        "Update mode: the shortest time between two updates, even for big news (approvals, errors, finished work).",
    ));
    r.add(g(
        "voice.updates_every_min",
        "Updates roundup every (min)",
        Kind::Number {
            min: 1,
            max: 30,
            step: 1,
        },
        "Update mode: progress is told in a roundup this often, only when something changed.",
    ));
    r.add(g(
        "voice.max_utterance_s",
        "Longest utterance (s)",
        Kind::Number {
            min: 5,
            max: 60,
            step: 5,
        },
        "Seconds; one utterance is cut there.",
    ));
    r.add(g(
        "voice.preroll_ms",
        "Pre-roll (ms)",
        Kind::Number {
            min: 0,
            max: 1200,
            step: 60,
        },
        "Milliseconds kept from just before speech starts, so the first word is not clipped.",
    ));
    r.add(g(
        "voice.noise_floor",
        "Noise floor (dBFS)",
        Kind::Choice(NOISE_FLOORS),
        "auto learns the room for half a second, then follows it. A number fixes it.",
    ));
    r.add(g("voice.debug_save_audio", "Save last 20 utterances", Kind::Toggle, "Keeps the exact audio sent to recognition with its partials, final and timings in ~/.godterm/voice/debug (stays on this Mac)."));
    r.when(vc.instant_commands, "instant commands are on", g("voice.instant", "Instant set", Kind::List, "Comma separated phrases, or phrase=action (stop, approve, deny, sleep, wake, stop_talking, next_tab, previous_tab), e.g. yep=approve."));
    r.v
}

fn assistant_rows(cfg: &Config, all: bool) -> Vec<Setting> {
    let cur_prov = crate::providers::by_id(&cfg.assistant.provider);
    let eff_h = crate::providers::effective_harness(cur_prov);
    let mut accts = vec!["best".to_string()];
    accts.extend(
        cfg.accounts
            .iter()
            .filter(|a| eff_h.is_none_or(|h| a.harness() == h))
            .map(|a| a.name.clone()),
    );
    let on = cfg.assistant.mode != "off";
    let why = "the assistant is on";
    let mut r = Rows::new(all);
    r.group("Assistant");
    r.when(on, why, g("assistant.provider", "Provider", Kind::Choice(crate::providers::PROVIDER_IDS), "Which CLI provider runs the assistant (claude, grok, antigravity, cursor, codex, or opencode), using your signed-in accounts. Conversation context carries over when you switch."));
    r.when(on, why, g("assistant.panel", "Panel", Kind::Choice(&["docked", "overlay", "auto"]), "docked: beside the panes, which make room; overlay: floats over the right side and the panes keep their size; auto: docked while every pane keeps about 80 columns, otherwise overlay."));
    r.when(on, why, g("assistant.panel_width", "Panel width (columns)", Kind::Number { min: 0, max: 200, step: 8 }, "0: automatic (half the screen, 44 to 76 columns). Otherwise kept between 36 and what leaves the panes 40 columns. The < > carets in its title, Ctrl-a { and }, or a drag on its left edge set it too."));
    r.when(
        on,
        why,
        g(
            "assistant.input_rows",
            "Input grows to (rows)",
            Kind::Number {
                min: 3,
                max: 20,
                step: 1,
            },
            "The input starts 3 rows tall and grows with what you type, up to this many rows.",
        ),
    );
    r.when(on, why, g("assistant.speak_typed", "Speak replies to typed messages", Kind::Toggle, "off: a typed message gets a text answer only; a spoken one is answered out loud (unless the speaker is muted)."));
    r.when(
        on,
        why,
        g(
            "voice.speaker_muted",
            "Speaker mute",
            Kind::Toggle,
            "Nothing is said out loud; answers still show as text. Separate from the mic mute.",
        ),
    );
    r.add(g("assistant.mode", "Mode", Kind::Choice(&["always", "off"]), "always: the assistant understands everything you say or type (apart from the instant one word commands); off: only the instant commands work. About your sessions it only gets metadata and short snippets, never whole transcripts."));
    r.when(on, why, g("assistant.account", "Account", Kind::Pick(accts), "Whose quota it spends. best: the logged in account with the most 5 hour quota left (it moves when that one runs low)."));

    let mut models: Vec<String> = crate::model_list::assistant_models(&cfg.assistant.provider, cfg)
        .unwrap_or_else(|| {
            crate::providers::by_id(&cfg.assistant.provider)
                .models
                .iter()
                .map(|m| m.0.to_string())
                .collect()
        });
    if !models.contains(&cfg.assistant.model) && !cfg.assistant.model.is_empty() {
        models.push(cfg.assistant.model.clone());
    }
    let model_kind = if models.len() > 1 {
        Kind::Pick(models)
    } else {
        Kind::Text
    };
    r.when(on, why, g("assistant.model", "Model", model_kind, "claude-sonnet-5-5 (default, balanced), claude-haiku-4-5 (quickest and lightest on quota), opus or fable for harder requests."));
    r.when(
        on,
        why,
        g(
            "assistant.effort",
            "Effort",
            Kind::Choice(&["low", "medium", "high"]),
            "low is quickest (no extended thinking); higher thinks more before answering.",
        ),
    );
    r.when(
        on,
        why,
        g(
            "assistant.prewarm",
            "Keep it warm",
            Kind::Toggle,
            "Start its process at launch and when you start talking, so the first answer is quick.",
        ),
    );
    r.when(
        on,
        why,
        g(
            "assistant.resume",
            "Resume its session",
            Kind::Toggle,
            "Every restart (launch, crash, update) continues the assistant's own claude session; a missing or very large one starts fresh with the memory summary. New starts a fresh one.",
        ),
    );
    r.when(
        on,
        why,
        g(
            "assistant.remote_control",
            "Keep Remote Control on",
            Kind::Toggle,
            "Turns Remote Control on whenever the assistant starts, and again when it drops, so claude.ai/code and the Claude app can always reach it. Anyone signed in to its claude.ai account gets its admin tools. Claude only.",
        ),
    );
    r.when(
        on,
        why,
        g(
            "assistant.auto_switch",
            "When its own account runs out",
            Kind::Choice(&["auto", "ask", "off"]),
            "auto: at the switch level (or when a request fails on a usage limit) it moves itself to the account of the same provider with the most left; the conversation and Remote Control come along. ask: one Yes/No first. off: it stays.",
        ),
    );
    r.when(
        on,
        why,
        g(
            "assistant.switch_warn_pct",
            "Warn about its account below (% left)",
            Kind::Float { min: 0.0, max: 50.0, step: 1.0 },
            "Once per usage window it says its account is running low (the binding limit, 5 hour or weekly) and where it will move.",
        ),
    );
    r.when(
        on,
        why,
        g(
            "assistant.switch_at_pct",
            "Move itself at (% left)",
            Kind::Float { min: 0.0, max: 50.0, step: 1.0 },
            "At this much left or less on either limit it moves to another account (see When its own account runs out).",
        ),
    );
    r.group("Speaking");
    r.when(
        on,
        why,
        g(
            "assistant.style",
            "Speaking style",
            Kind::Choice(&["concise", "chatty"]),
            "concise: one or two short sentences; chatty: a little more.",
        ),
    );
    r.when(
        on,
        why,
        g(
            "assistant.max_output_tokens",
            "Longest reply (tokens)",
            Kind::Number {
                min: 1024,
                max: 32000,
                step: 1024,
            },
            "Upper limit for one reply including tool calls; spoken answers are kept short separately.",
        ),
    );
    r.when(on, why, g("assistant.endpoint_ms", "End of speech (ms)", Kind::Number { min: 250, max: 2000, step: 50 }, "Milliseconds of silence that end what you say while the assistant or open mic is on; shorter answers sooner."));
    r.when(
        on,
        why,
        g(
            "assistant.follow_up_s",
            "Follow up window (s)",
            Kind::Number {
                min: 0,
                max: 60,
                step: 2,
            },
            "Seconds after it speaks to listen for your reply without the wake word (wake mode).",
        ),
    );
    r.when(
        on,
        why,
        g(
            "assistant.spoken_sentences",
            "Spoken sentences",
            Kind::Number {
                min: 0,
                max: 10,
                step: 1,
            },
            "Say at most this many sentences of a reply (0: all); the rest stays in the panel, and saying \"more\" reads it.",
        ),
    );
    r.when(
        on,
        why,
        g(
            "assistant.answer_wait_min",
            "Wait for tab answers (min)",
            Kind::Number {
                min: 1,
                max: 120,
                step: 5,
            },
            "A question the assistant asks a tab's agent is reported back when it answers, for up to this many minutes (longer while the tab is still working on it).",
        ),
    );
    r.when(
        on,
        why,
        g(
            "assistant.update_quiet_s",
            "Quiet before updates (s)",
            Kind::Number {
                min: 0,
                max: 30,
                step: 1,
            },
            "Updates you did not ask for (a tab's answer, a tab finished, progress) wait until you have not spoken or typed for this many seconds, and never cut in while you talk.",
        ),
    );
    r.group("Confirmations and limits");
    r.when(on, why, g("assistant.confirm", "Ask before", Kind::Choice(&["destructive", "always", "never"]), "destructive: a spoken yes before closing several or busy tabs, stopping loops, broadcasting, denying, or approving rm, push, force and the like; always: every approval too; never: no confirmations (not recommended)."));
    r.when(
        on,
        why,
        g(
            "assistant.max_tool_calls",
            "Most actions per request",
            Kind::Number {
                min: 1,
                max: 50,
                step: 1,
            },
            "It stops and reports after this many actions in one turn.",
        ),
    );
    r.group("Memory and history");
    r.when(on, why, g("assistant.memory_days", "Remember (days)", Kind::Number { min: 0, max: 30, step: 1 }, "Days of chats a new assistant process gets as a short summary (the last one word for word). 0: no memory."));
    r.when(
        on,
        why,
        g(
            "assistant.reset_after_turns",
            "Fresh conversation after (turns)",
            Kind::Number {
                min: 2,
                max: 200,
                step: 2,
            },
            "Keeps its context small and quick; a one line summary carries over.",
        ),
    );
    r.add(g(
        "assistant.history_days",
        "Keep conversations (days)",
        Kind::Number {
            min: 0,
            max: 3650,
            step: 5,
        },
        "Saved conversations older than this many days are deleted. 0 keeps them all.",
    ));
    r.v
}

#[cfg(test)]
#[test]
fn floats_read_well() {
    assert_eq!(fmt_float(0.800000011920929), "0.8");
    assert_eq!(fmt_float(1.0), "1");
    assert_eq!(fmt_float(-12.5), "-12.5");
    assert_eq!(fmt_float(0.0), "0");
}

pub fn from_text(s: &Setting, text: &str) -> Item {
    match s.kind {
        Kind::List => {
            let mut a = Array::new();
            for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                a.push(part);
            }
            value(a)
        }
        _ => value(text.trim()),
    }
}

pub fn append_account(path: &Path, a: &crate::config::AccountCfg) -> Result<()> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut doc: DocumentMut = text.parse().context("config.toml does not parse")?;
    let mut t = toml_edit::Table::new();
    t["name"] = value(&a.name);
    t["label"] = value(&a.label);
    t["color"] = value(&a.color);
    if a.harness != "claude" {
        t["harness"] = value(&a.harness);
    }
    if let Some(qh) = &a.qwen_harness {
        t["qwen_harness"] = value(qh);
    }
    if let Some(c) = &a.cwd {
        t["cwd"] = value(c);
    }
    if !doc.contains_key("account") {
        doc["account"] = Item::ArrayOfTables(toml_edit::ArrayOfTables::new());
    }
    doc["account"]
        .as_array_of_tables_mut()
        .ok_or_else(|| anyhow!("account is not a list of tables"))?
        .push(t);
    let out = doc.to_string();
    Config::parse(&out)?;
    let tmp = path.with_extension("toml.tmp");
    crate::config::write_private(&tmp, out)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

fn set_keep_decor(t: &mut toml_edit::Table, k: &str, item: Item) {
    match (
        t.get(k).and_then(Item::as_value).map(|v| v.decor().clone()),
        item,
    ) {
        (Some(decor), Item::Value(mut v)) => {
            *v.decor_mut() = decor;
            t[k] = Item::Value(v);
        }
        (_, item) => {
            t[k] = item;
        }
    }
}

pub fn write(path: &Path, key: &Key, item: Option<Item>) -> Result<()> {
    if *key == Key::Global(XAI_KEY) {
        return Err(anyhow!("API keys are never written to config.toml"));
    }
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut doc: DocumentMut = text.parse().context("config.toml does not parse")?;
    match key {
        Key::Global(k) => {
            let parts: Vec<&str> = k.split('.').collect();
            let (table_path, last) = parts.split_at(parts.len() - 1);
            let mut t = doc.as_table_mut();
            for p in table_path {
                if !t.contains_key(p) {
                    t.insert(p, toml_edit::table());
                }
                t = t[*p]
                    .as_table_mut()
                    .ok_or_else(|| anyhow!("{p} is not a table"))?;
            }
            match item {
                Some(i) => set_keep_decor(t, last[0], i),
                None => {
                    t.remove(last[0]);
                }
            }
        }
        Key::Account(i, k) => {
            let arr = doc
                .get_mut("account")
                .and_then(Item::as_array_of_tables_mut)
                .ok_or_else(|| anyhow!("no [[account]] tables"))?;
            let t = arr.get_mut(*i).ok_or_else(|| anyhow!("no account {i}"))?;
            match item {
                Some(it) => set_keep_decor(t, k, it),
                None => {
                    t.remove(k);
                }
            }
        }
    }
    let out = doc.to_string();
    Config::parse(&out).context("that value would make config.toml invalid")?;
    let tmp = path.with_extension("toml.tmp");
    crate::config::write_private(&tmp, out)?;
    std::fs::rename(tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_keep_comments_and_validate() {
        let dir = std::env::temp_dir().join(format!("godterm-settings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("config.toml");
        std::fs::write(
            &p,
            "# my notes\npermission_mode = \"bypass\" # keep\n\n[[account]]\n# work account\nname = \"work\"\n\n[voice]\ntts = true\n",
        )
        .unwrap();
        write(&p, &Key::Global("permission_mode"), Some(value("plan"))).unwrap();
        write(&p, &Key::Global("voice.tts"), Some(value(false))).unwrap();
        write(&p, &Key::Global("voice.end_silence_ms"), Some(value(900))).unwrap();
        write(&p, &Key::Account(0, "label"), Some(value("Work"))).unwrap();
        write(&p, &Key::Account(0, "auto_trust"), Some(value(false))).unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(
            t.contains("# my notes") && t.contains("# work account") && t.contains("# keep"),
            "{t}"
        );
        let cfg = Config::parse(&t).unwrap();
        assert_eq!(cfg.permission_mode, "plan");
        assert!(!cfg.voice.tts);
        assert_eq!(cfg.voice.end_silence_ms, 900);
        assert_eq!(cfg.accounts[0].label, "Work");
        assert_eq!(cfg.accounts[0].auto_trust, Some(false));

        write(&p, &Key::Account(0, "auto_trust"), None).unwrap();
        write(&p, &Key::Global("permission_mode"), None).unwrap();
        let cfg = Config::parse(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(cfg.accounts[0].auto_trust, None);
        assert_eq!(cfg.permission_mode, "bypass");

        let before = std::fs::read_to_string(&p).unwrap();
        assert!(write(&p, &Key::Account(0, "name"), Some(value("../bad"))).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn values_display_and_step() {
        let mut cfg = Config::default();
        let s = &settings_for(Section::General, &cfg)[0];
        assert_eq!(display(&cfg, s), "bypass");
        assert_eq!(stepped(&cfg, s, 1).unwrap().as_str(), Some("default"));
        assert_eq!(stepped(&cfg, s, -1).unwrap().as_str(), Some("dont-ask"));
        let trust = settings_for(Section::General, &cfg)
            .into_iter()
            .find(|s| s.key == Key::Global("auto_trust"))
            .unwrap();
        assert_eq!(display(&cfg, &trust), "on");
        assert_eq!(stepped(&cfg, &trust, 1).unwrap().as_bool(), Some(false));
        let sb = settings_for(Section::Memory, &cfg)
            .into_iter()
            .find(|s| s.key == Key::Global("scrollback_lines"))
            .unwrap();
        assert_eq!(stepped(&cfg, &sb, 1).unwrap().as_integer(), Some(2500));
        cfg.scrollback_lines = 0;
        assert_eq!(stepped(&cfg, &sb, -1).unwrap().as_integer(), Some(0));
        let accts = settings_for(Section::Accounts, &cfg);
        let pm = accts
            .iter()
            .find(|s| s.key == Key::Account(0, "permission_mode"))
            .unwrap();
        assert_eq!(display(&cfg, pm), "inherit");
        let wake = all_settings(Section::Voice, &cfg)
            .into_iter()
            .find(|s| s.key == Key::Global("voice.wake_words"))
            .unwrap();
        assert_eq!(display(&cfg, &wake), "hey god, god term");
        assert_eq!(
            from_text(&wake, "jarvis, computer ,")
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert!(
            SECTIONS
                .iter()
                .all(|(sec, _)| settings_for(*sec, &cfg).iter().all(|s| !s.soon)),
            "nothing is coming soon any more"
        );
    }
}
