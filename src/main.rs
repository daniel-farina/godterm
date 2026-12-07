mod acct_tokens;
mod activity;
mod add_account;
mod admin;
mod antigravity;
mod app;
mod app_accounts;
mod app_admin;
mod app_archive;
mod app_assistant;
mod app_bglock;
mod app_brainstorm;
mod app_browser;
mod app_busy;
mod app_catalog;
#[cfg(test)]
mod app_catalog_tests;
mod app_claude_desktop;
#[cfg(test)]
mod app_claude_desktop_tests;
mod app_continue;
mod app_direct;
mod app_embedded;
mod app_events;
mod app_failover;
mod app_followup;
mod app_grid;
mod app_headtap;
mod app_images;
mod app_input;
mod app_jobs;
mod app_layout;
mod app_learned;
mod app_lease;
mod app_loops;
mod app_loopsdrawer;
mod app_memory;
mod app_mouse;
mod app_onboarding;
mod app_openmic;
mod app_panelwin;
mod app_pause;
mod app_privacy;
mod app_projects;
mod app_provider;
mod app_quiet;
mod app_receipts;
mod app_remote;
mod app_resume;
mod app_sched;
mod app_select;
mod app_selfswitch;
mod app_sessions;
mod app_settings;
mod app_setup;
mod app_shell;
mod app_speaker;
mod app_startup;
mod app_sync;
mod app_sysprompt;
mod app_tabgroups;
mod app_tabhist;
mod app_tabmodel;
mod app_tabmove;
mod app_tabopts;
mod app_talkback;
mod app_update;
mod app_updates;
mod app_voice;
mod app_voices;
mod app_wake;
mod app_workstatus;
mod approval_policy;
mod archive;
#[cfg(test)]
mod archive_tests;
mod assistant;
mod assistant_history;
mod assistant_images;
mod assistant_memory;
mod attention;
#[cfg(test)]
mod attention_tests;
#[cfg(test)]
mod background_busy_tests;
#[cfg(test)]
mod bglock_tests;
mod browser;
mod browser_skill;
#[cfg(test)]
mod browser_tests;
mod browser_view;
#[cfg(test)]
mod browser_view_tests;
#[cfg(test)]
mod busy_tests;
mod chat_images;
#[cfg(test)]
mod click_focus_tests;
mod clock;
mod closed;
mod color_pick;
mod config;
#[cfg(test)]
mod confirm_click_tests;
mod control;
mod creds;
mod cursor;
mod datapath;
mod demo;
mod demo_agent;
mod demo_seed;
mod deps;
#[cfg(test)]
mod draft_tests;
mod embedded;
#[cfg(test)]
mod embedded_tests;
#[cfg(test)]
mod events_tests;
#[cfg(test)]
mod failover_tests;
mod find_all;
mod first_run;
mod fspath;
#[cfg(test)]
mod fuzz_tests;
mod fuzzy;
mod grid_layout;
#[cfg(test)]
mod grid_tests;
mod grok_logins;
mod guard;
mod handoff;
mod harness;
#[cfg(test)]
mod harness_tests;
#[cfg(test)]
mod headtap_tests;
mod hits;
#[cfg(test)]
mod image_tests;
mod input_edit;
#[cfg(test)]
mod input_tests;
mod install;
mod instance;
mod instant;
mod jobs;
mod keys;
mod layout;
mod learned;
#[cfg(test)]
mod live_tests;
mod livemap;
mod local_models;
#[cfg(test)]
mod local_voice_tests;
mod log;
mod login_screen;
mod loops;
mod lost_sessions;
mod mcp;
mod mcp_sync;
mod md;
mod media_keys;
#[cfg(target_os = "macos")]
mod media_keys_mac;
mod menus;
#[cfg(test)]
mod mic_badge_tests;
mod migrate;
mod migrate_accounts;
mod model_list;
#[cfg(test)]
mod model_list_tests;
#[cfg(test)]
mod newfolder_tests;
mod notify;
mod onboarding;
#[cfg(test)]
mod onboarding_tests;
mod open_ext;
#[cfg(test)]
mod open_ext_tests;
mod open_url;
mod palette;
mod pane;
#[cfg(test)]
mod pane_controls_tests;
#[cfg(test)]
mod panel_split_tests;
#[cfg(test)]
mod panel_view_tests;
mod panel_views;
#[cfg(test)]
mod panel_win_tests;
mod quota_router;
mod qwen4;
#[cfg(test)]
mod scroll_click_tests;
mod supervisor;
mod sync;
mod tab_conv;
#[cfg(test)]
mod tabopts_tests;
mod ui_browser;
mod ui_git;
mod ui_lease;
mod ui_sync;
#[cfg(test)]
mod wheel_mode_tests;

mod app_git;
mod app_gitcfg;
mod app_gitpanel;
mod app_glowline;
mod app_relink;
mod app_routes;
#[cfg(test)]
mod brainstorm_tests;
#[cfg(all(test, unix))]
mod continue_tests;
#[cfg(all(test, unix))]
mod direct_tests;
mod gh_login;
mod git_cfg;
mod git_cred;
mod git_map;
mod git_ops;
mod git_panel;
mod git_scan;
mod glowline;
#[cfg(test)]
mod glowline_tests;
mod interactive_prompt;
#[cfg(test)]
mod jobs_tests;
#[cfg(test)]
mod lease_app_tests;
#[cfg(test)]
mod loopsdrawer_tests;
#[cfg(all(test, unix))]
mod paste_enter_tests;
mod paths;
mod peer;
mod picker;
mod platform;
mod procs;
mod project_git;
mod project_index;
mod project_memory;
mod prompt;
mod prompt_cli;
#[cfg(test)]
mod provider_tests;
mod providers;
#[cfg(test)]
mod quiet_tests;
#[cfg(all(test, unix))]
mod receipt_tests;
mod receipts;
mod recover;
#[cfg(test)]
mod recover_tests;
mod relink;
#[cfg(test)]
mod remote_keep_tests;
#[cfg(test)]
mod remote_tests;
mod risk;
mod routes;
#[cfg(all(test, unix))]
mod routes_tests;
mod routes_ts;
#[cfg(test)]
mod schedcard_tests;
mod scrollbar;
#[cfg(test)]
mod security_tests;
mod select;
#[cfg(test)]
mod selfswitch_tests;
mod sess_sort;
mod session_ids;
mod session_index;
mod session_ops;
mod session_other;
mod session_rename;
#[cfg(test)]
mod session_stable_tests;
mod sessions;
mod settings;
mod setup;
#[cfg(test)]
mod setup_tests;
mod sharing;
mod slot;
mod splash;
#[cfg(test)]
mod stability_tests;
#[cfg(test)]
mod stale_tests;
#[cfg(test)]
mod startup_tests;
mod state;
mod syscheck;
mod sysprompt;
mod tab_avatar;
#[cfg(test)]
mod tab_avatar_tests;
mod tab_browser;
#[cfg(test)]
mod tab_browser_multi_tests;
#[cfg(test)]
mod tab_browser_tests;
#[cfg(test)]
mod tab_conv_tests;
mod tab_groups;
mod tab_history;
mod tab_jobs;
#[cfg(test)]
mod tab_jobs_tests;
mod tab_labels;
#[cfg(test)]
mod tab_labels_tests;
mod tab_names;
#[cfg(test)]
mod tab_names_tests;
mod tab_shell;
#[cfg(test)]
mod tabgroup_tests;
#[cfg(test)]
mod tabmodel_tests;
mod takeover;
#[cfg(test)]
mod talkback_tests;
mod test_guard;
#[cfg(test)]
mod test_sh;
#[cfg(test)]
mod test_stub;
mod theme;
mod told;
#[cfg(test)]
mod told_tests;
mod trust;
mod tty_out;
mod ui;
mod ui_assistant;
mod ui_chrome;
mod ui_livemap;
mod ui_loopsdrawer;
mod ui_modelbar;
mod ui_onboarding;
mod ui_panelwin;
mod ui_schedcard;
mod ui_schedules;
mod ui_settings;
mod ui_updates;
mod update;
#[cfg(test)]
mod update_ui_tests;
mod updates;
#[cfg(test)]
mod updates_tests;
mod usage;
mod usage_share;
mod voice;
mod vt_guard;
#[cfg(test)]
mod wake_tests;
mod web;
mod window;
#[cfg(test)]
mod workstatus_tests;

use anyhow::Result;
use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, supports_keyboard_enhancement, EnterAlternateScreen,
    LeaveAlternateScreen,
};
use std::io::{self, Write};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use app::{App, AppEvent};
use config::Config;

const USAGE_TEXT: &str = "\
godterm: run up to four Claude Code sessions side by side, each on its own account.

USAGE:
    godterm [--voice] [--wake] [--voice-file F]
                        start the TUI; --voice starts voice control (push to
                        talk), --wake listens for the wake word, --voice-file
                        feeds a recording through the voice pipeline (testing)
    godterm --onboarding
                        start with the voice onboarding (again): turn voice on,
                        a mic and speaker check, five short spoken steps
    godterm --demo     demo mode: made up accounts and sessions in ~/.godterm-demo
                        (never touches your real accounts, ~/.claude or ~/.grok);
                        --demo-harnesses: one account per agent CLI (Claude Code,
                        Grok Build, Codex, Cursor, Antigravity, OpenCode)
    godterm --web [--web-port N]
                        also serve the web app on 127.0.0.1 (as [web] enabled)
    godterm web-url    print the links that sign a browser in to the web app
    godterm login [status|reset]
                        web app remote login (passkeys): show it, or turn it off
                        from this Mac if you are locked out
    godterm web-log [--follow] [--client N] [--lines N]
                        print the web app's debug log (what browsers report)
    godterm setup      guided setup: choose accounts, then log each one in
    godterm doctor     check claude, voice tools, mic, terminal and keychain slots
    godterm window reset|place|show
                        forget / compute / show the saved window position
    godterm sync init|clone OWNER/REPO|status|now|plan|doctor
                        back up this machine's state to private GitHub repos,
                        or restore it on a new one (docs/SYNC.md)
    godterm projects [--git] [--filter F] [--fetch] [--in DIR]
                        the git state of every project (F: all, no_remote,
                        not_github, dirty, unpushed, behind); --fetch fetches first
    godterm status     print accounts, config dirs, keychain service names and login state
    godterm usage      like status, plus live usage from the OAuth usage API
    godterm voice-test [--mic N | --file F [--levels] [--partials] [--echo]]
    godterm tts-test [--out DIR] [--play]   time Kokoro on CPU and CoreML
    godterm tts-test --grok TEXT [--source NAME] [--voice V] [--out F.wav]
                                           time one Grok (xAI) sentence, not played
    godterm voice install-speaker | speaker | speaker-eval --dir D | denoise --file F
                        speaker lock: fetch the voice model, show the profile, evaluate offline
    godterm migrate [--dry-run]    move a claudego install to ~/.godterm (runs once on its own)
    godterm migrate-accounts [--dry-run]
                                   move account slots into ~/.godterm/accounts, carrying logins over
    godterm data-path [DIR] [--move]
                                   show where GodTerm keeps its data, or copy (or --move) it to DIR
    godterm mcp                    MCP server (stdio) with the tools of the running godterm
    godterm install [--dock]       the GodTerm app in ~/Applications and the godterm command in ~/.local/bin
    godterm uninstall [--purge]    remove them (--purge also deletes ~/.godterm)
    godterm supervisor install|uninstall|status [--label L] [--interval S]
                                   the launchd watchdog that relaunches GodTerm after a crash
                                   (run: one check, what launchd runs)
                        check the voice setup; with the mic, show live levels,
                        noise floor and threshold for N seconds (default 5),
                        then how each utterance was heard and understood
    godterm --version  print the version
    godterm help       show this text

Config lives at ~/.godterm/config.toml. Move the whole data folder with `godterm data-path DIR`
(or override the root with GODTERM_HOME).
Inside the TUI press Ctrl-a then ? for key bindings.";

#[derive(Default)]
struct TuiOpts {
    setup: bool,
    voice: bool,
    wake: bool,
    headless: bool,
    voice_file: Option<String>,
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn main() -> Result<()> {
    if std::env::var_os(test_guard::ENV).is_some() {
        let a0 = std::env::args().next().unwrap_or_default();
        if matches!(procs::program_name(&a0).as_str(), "claude" | "grok") {
            std::process::exit(99);
        }
    }

    if let Some(flavor) = demo_agent::invoked_as() {
        return demo_agent::run(flavor);
    }

    let headless_flag = std::env::args().any(|a| a == "--headless");
    let mut args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| {
            a != "--test-control" && a != "--control-rw" && a != "--web" && a != "--headless"
        })
        .collect();
    if let Some(i) = args.iter().position(|a| a == "--web-port") {
        args.drain(i..(i + 2).min(args.len()));
    }

    let args: Vec<String> = if args.iter().any(|a| a == "--onboarding") {
        FORCE_ONBOARDING.store(true, std::sync::atomic::Ordering::Relaxed);
        args.into_iter().filter(|a| a != "--onboarding").collect()
    } else {
        args
    };

    if args.iter().any(|a| a == "--demo") && args.iter().any(|a| a == "web-url") {
        std::env::set_var("GODTERM_HOME", demo::home().join("app"));
        return web::url_command();
    }

    if args.iter().any(|a| a == "--demo") && args.iter().any(|a| a == "web-log") {
        std::env::set_var("GODTERM_HOME", demo::home().join("app"));
        return web::clientlog::command(&args);
    }

    if args.iter().any(|a| a == "--demo") {
        demo::enter(&args)?;
        let r = run_tui(TuiOpts {
            headless: headless_flag,
            ..Default::default()
        });
        demo::leave();
        return r;
    }
    let arg = args.first().cloned();

    if arg.as_deref() != Some("data-path") {
        if let Err(e) = datapath::check() {
            eprintln!("godterm: {e:#}");
            std::process::exit(2);
        }
    }

    if arg.as_deref() == Some("git-credential") {
        return git_cred::helper_main(&args[1..]);
    }

    if arg.as_deref() == Some("__ctrl-c") {
        let pid: u32 = args.get(1).and_then(|p| p.parse().ok()).unwrap_or(0);
        #[cfg(windows)]
        let code = if pid == 0 { 1 } else { procs::send_ctrl_c(pid) };
        #[cfg(unix)]
        let code = if pid != 0 && procs::interrupt(pid) {
            0
        } else {
            1
        };
        std::process::exit(code);
    }

    if arg.as_deref() == Some("splash") {
        return splash::run(&args[1..]);
    }

    let launches = match arg.as_deref() {
        None | Some("setup" | "serve" | "daemon" | "tui") => true,
        Some(a) => a.starts_with("--voice") || a == "--wake",
    };
    if launches {
        migrate::auto();
    } else if migrate::pending()
        && !matches!(
            arg.as_deref(),
            Some("migrate" | "mcp" | "window" | "app-mode" | "gui-url" | "refresh-chrome-profiles")
        )
    {
        eprintln!("godterm: migration pending, run godterm");
    }
    match arg.as_deref() {
        Some("refresh-chrome-profiles") => {
            let (profiles, err) = browser::chrome_extensions_checked(&browser::chrome_root());
            if err.is_some() && profiles.is_empty() {
                std::process::exit(2);
            }
            println!("{} Chrome profiles cached", profiles.len());
            Ok(())
        }
        Some("__demo-say") => demo::say_command(&args[1..]),
        Some("__local-voice-test") => voice::local_tts::bench_command(&args[1..]),
        Some("gui-url") => {
            println!("{}", web::local_url()?);
            Ok(())
        }
        Some("app-mode") => {
            let cfg = Config::load_or_init().unwrap_or_default();
            println!("{}", web::resolved_app_mode(&cfg));
            Ok(())
        }
        Some("serve" | "daemon") => run_tui(TuiOpts {
            headless: true,
            ..Default::default()
        }),
        Some("tui") => run_tui(TuiOpts {
            headless: false,
            ..Default::default()
        }),
        None => run_tui(TuiOpts {
            headless: headless_flag,
            ..Default::default()
        }),
        Some(a) if a.starts_with("--voice") || a == "--wake" => run_tui(TuiOpts {
            voice: true,
            wake: args.iter().any(|a| a == "--wake"),
            headless: headless_flag,
            voice_file: flag_value(&args, "--voice-file"),
            ..Default::default()
        }),
        Some("voice-test") => voice_test(
            flag_value(&args, "--file"),
            flag_value(&args, "--mic")
                .or_else(|| flag_value(&args, "--seconds"))
                .and_then(|s| s.parse().ok())
                .unwrap_or(5),
            args.iter().any(|a| a == "--levels"),
            args.iter().any(|a| a == "--partials"),
            args.iter().any(|a| a == "--echo"),
        ),
        Some("tts-test") if args.iter().any(|a| a == "--phonemes") => {
            let cfg = Config::load_or_init()?.voice;
            let e = voice::kokoro::Espeak {
                bin: cfg.espeak.clone(),
                voice: "en-us".into(),
            };
            let v = voice::kokoro::vocab();
            for line in io::stdin().lines() {
                println!("{}", e.phonemize(&line?, &v)?);
            }
            Ok(())
        }
        Some("tts-test") if flag_value(&args, "--grok").is_some() => {
            let cfg = Config::load_or_init()?;
            let mut g = cfg.voice.grok.clone();
            if let Some(v) = flag_value(&args, "--voice") {
                g.voice = v;
            }
            if let Some(s) = flag_value(&args, "--source") {
                g.source = s;
            }
            use voice::grok_tts;
            let all = grok_tts::sources(&cfg);
            let cred = grok_tts::credential(&g, &all, grok_tts::key_store().as_ref())
                .map_err(|e| anyhow::anyhow!(e.reason()))?;
            let text = flag_value(&args, "--grok").unwrap_or_default();
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let mut samples: Vec<f32> = vec![];
            let st = grok_tts::speak(grok_tts::API, &text, &g, &cred.token, &cancel, &mut |s| {
                samples.extend_from_slice(s);
                true
            })
            .map_err(|e| anyhow::anyhow!(e.reason()))?;
            let out = flag_value(&args, "--out")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| config::app_home().join("voice").join("grok-test.wav"));
            if let Some(d) = out.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&out, voice::kokoro::wav(&samples))?;
            println!("credential   {}", cred.from);
            println!("voice        {}", g.voice);
            println!("first audio  {} ms after the request", st.first_audio_ms);
            println!(
                "done         {} ms for {:.2} s of audio",
                st.total_ms,
                st.samples as f32 / grok_tts::SAMPLE_RATE as f32
            );
            println!("wrote        {}", out.display());
            Ok(())
        }
        Some("tts-test") if flag_value(&args, "--say").is_some() => {
            let mut cfg = Config::load_or_init()?.voice;
            if let Some(v) = flag_value(&args, "--volume").and_then(|v| v.parse().ok()) {
                cfg.tts_volume = v;
            }
            if let Some(v) = flag_value(&args, "--voice") {
                cfg.kokoro_voice = v;
            }
            let speaking = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let sp = voice::tts::Speaker::start(&cfg, std::sync::Arc::clone(&speaking));
            let t = Instant::now();
            while sp.engine() == "starting" && t.elapsed() < Duration::from_secs(30) {
                std::thread::sleep(Duration::from_millis(20));
            }
            println!("engine       {}", sp.engine());
            let t = Instant::now();
            sp.say(&flag_value(&args, "--say").unwrap_or_default());
            while !speaking.load(std::sync::atomic::Ordering::SeqCst)
                && t.elapsed() < Duration::from_secs(5)
            {
                std::thread::sleep(Duration::from_millis(5));
            }
            while speaking.load(std::sync::atomic::Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(20));
            }
            println!(
                "spoke        in {:.2}s (see ~/.godterm/godterm.log for time to first audio)",
                t.elapsed().as_secs_f32()
            );
            Ok(())
        }
        Some("tts-test") => voice::tts::bench(
            &flag_value(&args, "--out")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| config::app_home().join("voice").join("tts-test")),
            args.iter().any(|a| a == "--play"),
        ),
        Some("setup") => run_tui(TuiOpts {
            setup: true,
            ..Default::default()
        }),
        Some("doctor") => setup::doctor(),
        Some("voice") => voice::speaker_cli::command(&args[1..]),
        Some("mcp") => mcp::run(),
        Some("data-path") => datapath::command(&args[1..]),
        Some("migrate") => migrate::command(args.iter().any(|a| a == "--dry-run")),
        Some("grok-compat") => {
            let cfg = Config::load_or_init()?;
            for a in cfg
                .accounts
                .iter()
                .filter(|a| a.harness() == harness::Harness::Grok)
            {
                harness::grok::write_slot_compat(&a.config_dir(), &cfg.grok_claude_compat);
                println!(
                    "{}: {}",
                    a.name,
                    a.config_dir().join("config.toml").display()
                );
            }
            Ok(())
        }
        Some("index") => {
            let (tx, _rx) = std::sync::mpsc::channel();
            let app = app::App::new(Config::load_or_init()?, tx);
            let shared = std::sync::Arc::clone(&app.session_index);
            let sources = app.index_sources();
            for round in ["cold or from disk", "warm"] {
                session_index::rebuild(&shared, &sources);
                let ix = shared.lock().unwrap();
                println!(
                    "{round}: {} sessions in {} ms",
                    ix.rows.iter().filter(|r| r.info.parent.is_none()).count(),
                    ix.took_ms
                );
            }
            Ok(())
        }
        Some("projects") => app_git::command(&args[1..]),
        Some("tap-test") => {
            let with_mic = args.iter().any(|a| a == "--with-mic");
            let secs = args[1..]
                .iter()
                .find_map(|s| s.parse().ok())
                .unwrap_or(if with_mic { 60 } else { 20 });
            media_keys::tap_test(secs, with_mic)
        }
        Some("stt-eval") => voice::eval::command(
            flag_value(&args, "--out").map(std::path::PathBuf::from),
            flag_value(&args, "--grok").and_then(|n| n.parse().ok()),
        ),
        Some("migrate-accounts") => {
            migrate_accounts::command(args.iter().any(|a| a == "--dry-run"))
        }
        Some("update") => update::command(&args[1..]),
        Some("supervisor") => supervisor::command(&args[1..]),
        Some("install") => install::install(args.iter().any(|a| a == "--dock")),
        Some("uninstall") => install::uninstall(args.iter().any(|a| a == "--purge")),
        Some("window") => window_cmd(args.get(1).map(String::as_str)),
        Some("web-url") => web::url_command(),
        Some("web-log") => web::clientlog::command(&args[1..]),
        Some("login") => web::login::command(&args[1..]),
        Some("sync") => sync::cli::command(&args[1..]),
        Some("sync-mcps") => mcp_sync::command(&args[1..]),
        Some("status") => print_status(false),
        Some("usage") => print_status(true),
        Some("help" | "-h" | "--help") => {
            println!("{USAGE_TEXT}");
            Ok(())
        }
        Some("-V" | "--version" | "version") => {
            println!(
                "godterm {} ({} {})",
                env!("CARGO_PKG_VERSION"),
                env!("GODTERM_GIT_SHA"),
                env!("GODTERM_BUILD_DATE")
            );
            Ok(())
        }
        Some(other) => {
            eprintln!("unknown command {other:?}\n\n{USAGE_TEXT}");
            std::process::exit(2);
        }
    }
}

fn window_cmd(sub: Option<&str>) -> Result<()> {
    let cfg = Config::load_or_init().unwrap_or_default();
    let mut st = state::AppState::load().unwrap_or_default();
    match sub {
        Some("reset") => {
            st.window = None;
            st.save()?;
            println!("window position forgotten");
        }
        Some("place") | None => {
            if !cfg.remember_window {
                return Ok(());
            }
            let screens = window::query_screens();
            if let Some(r) = window::place(st.window.as_ref(), &screens) {
                let b = r.bounds();
                println!("{} {} {} {}", b[0], b[1], b[2], b[3]);
            }
        }

        Some("focus") => match instance::running() {
            Some(h) if instance::focus(&h) => println!("focused pid {}", h.pid),
            Some(h) => {
                println!("running as pid {} (could not focus its window)", h.pid);
                std::process::exit(1);
            }
            None => std::process::exit(1),
        },
        Some("show") => {
            println!("saved: {:?}", st.window);
            for s in window::query_screens() {
                println!(
                    "screen {:?} frame {:?} visible {:?}",
                    s.id, s.frame, s.visible
                );
            }
        }
        Some(other) => {
            eprintln!("unknown window command {other:?}: use place, focus, reset or show");
            std::process::exit(2);
        }
    }
    Ok(())
}

fn print_status(with_usage: bool) -> Result<()> {
    let cfg = Config::load_or_init()?;
    println!("config: {}", Config::path().display());
    for a in &cfg.accounts {
        let dir = a.config_dir();
        let snap = app::snapshot_of(a, with_usage);
        println!();
        println!("[{}] {}", a.name, a.display());
        println!("  config dir   {}", dir.display());
        println!(
            "  keychain     {}",
            creds::keychain_service(&dir.to_string_lossy())
        );
        match snap.login.source {
            Some(src) => {
                let exp = snap
                    .login
                    .expires_at
                    .and_then(chrono::DateTime::<chrono::Utc>::from_timestamp_millis)
                    .map(|t| {
                        t.with_timezone(&chrono::Local)
                            .format("%Y-%m-%d %H:%M")
                            .to_string()
                    })
                    .unwrap_or_else(|| "?".into());
                println!(
                    "  login        yes (from {}), token expires {exp}",
                    src.label()
                );
            }
            None => println!("  login        no"),
        }
        if let Some(e) = &snap.profile.email {
            if setup::privacy_on(Some(&cfg)) {
                println!("  email        (hidden: privacy mode)");
            } else {
                println!("  email        {e}");
            }
        }
        if let Some(o) = &snap.profile.org_name {
            println!("  org          {o}");
        }
        if let Some(s) = snap
            .login
            .subscription
            .as_ref()
            .or(snap.profile.billing_type.as_ref())
        {
            println!("  plan         {s}");
        }
        match snap.usage {
            Some(Ok(u)) => {
                for w in u.windows {
                    let reset = w
                        .resets_at
                        .map(|t| format!(", resets in {}", usage::countdown(t, chrono::Utc::now())))
                        .unwrap_or_default();
                    println!("  {:<12} {:>5.1}%{reset}", w.label, w.utilization);
                }
            }
            Some(Err(e)) => println!("  usage        {e}"),
            None => {}
        }
    }
    Ok(())
}

fn voice_test(
    file: Option<String>,
    seconds: u32,
    levels: bool,
    partials: bool,
    echo: bool,
) -> Result<()> {
    use voice::audio::{Capture, Endpointer, Source};
    use voice::grammar;
    let cfg = Config::load_or_init()?;
    let vc = &cfg.voice;
    let whisper = voice::make_whisper(vc);
    println!("model        {}", config::expand_tilde(&vc.model).display());
    println!("server       {}", vc.whisper_server);
    println!("cli          {}", vc.whisper_cli);
    println!("ffmpeg       {}", vc.ffmpeg);
    println!("wake words   {}", vc.wake_words.join(", "));
    println!("threads      {}", whisper.threads());
    println!(
        "wake model   {}",
        voice::wake_model_path(vc)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "none (large model screens the wake word)".into())
    );
    println!(
        "vad          threshold x{} over noise floor, min rms {}, end after {} ms silence",
        vc.vad_threshold, vc.vad_min_rms, vc.end_silence_ms
    );
    if let Err(e) = whisper.check() {
        println!("PROBLEM      {e}");
        std::process::exit(1);
    }
    let mut whisper = whisper;
    let t0 = Instant::now();
    match whisper.start_server() {
        Ok(()) => println!("server       ready in {:.1}s", t0.elapsed().as_secs_f32()),
        Err(e) => println!("server       unavailable ({e}), using whisper-cli"),
    }
    let instant = instant::table(&vc.instant);
    whisper.prompt = vc.wake_words.join(", ");

    let mut small = None;
    if partials {
        if let Some(m) = voice::wake_model_path(vc) {
            let mut w = voice::stt::Whisper::new(
                m.clone(),
                vc.whisper_cli.clone(),
                vc.whisper_server.clone(),
                vc.language.clone(),
            );
            if w.start_server().is_ok() {
                println!("partials     {}", m.display());
                small = Some(w);
            }
        }
    }
    let partial_port = small
        .as_ref()
        .and_then(|w| w.port())
        .or_else(|| whisper.port());
    let mut partial_at = 0usize;
    let mut partial_ms: Vec<u128> = vec![];
    let mut gate = voice::audio::EchoGate::new(vc.barge_in, vc.barge_margin_db);
    let (mut echo_muted, mut echo_barge) = (0usize, 0usize);
    let src = match &file {
        Some(f) => Source::File {
            path: f.clone(),
            realtime: false,
        },
        None => {
            println!(
                "listening for {seconds}s on device {:?}, speak now...",
                vc.device
            );
            Source::Mic(vc.device.clone())
        }
    };
    let mut cap = Capture::start(&vc.ffmpeg, &src)?;
    let mut ep = Endpointer::new(voice::vad_cfg(vc));
    let mut frame = vec![];
    let mut utts = vec![];
    let frames_max = (seconds as usize * voice::audio::RATE as usize) / voice::audio::FRAME;
    let mut n = 0;

    let show_levels = file.is_none() || levels;
    let mut peak = 0f32;
    while cap.frame(&mut frame).is_some() {
        n += 1;
        voice::audio::apply_gain(&mut frame, vc.gain_db);
        let level = voice::audio::rms(&frame);
        peak = peak.max(level);

        if echo {
            match gate.push(
                voice::audio::db(level),
                voice::audio::db(ep.threshold()),
                true,
                None,
            ) {
                voice::audio::Gate::Mute => {
                    echo_muted += 1;
                    ep.reset();
                    continue;
                }
                voice::audio::Gate::BargeIn => echo_barge += 1,
                voice::audio::Gate::Feed => {}
            }
        }
        let (_, utt) = ep.push(&frame);
        if let (true, Some(port), Some(buf)) = (partials, partial_port, ep.snapshot()) {
            let step = voice::audio::RATE as usize * 4 / 10;
            if buf.len() > voice::audio::RATE as usize * 6 / 10 && buf.len() >= partial_at + step {
                partial_at = buf.len();
                let t = Instant::now();
                let wav = voice::audio::wav_bytes(buf);
                let text = voice::stt::post_inference(port, &wav, &vc.language, &whisper.prompt)
                    .unwrap_or_else(|e| format!("(failed: {e})"));
                let ms = t.elapsed().as_millis();
                partial_ms.push(ms);
                println!(
                    "  partial at {:.1}s: \"{}\" ({ms} ms)",
                    buf.len() as f32 / voice::audio::RATE as f32,
                    text.trim()
                );
            }
        } else if ep.snapshot().is_none() {
            partial_at = 0;
        }
        if show_levels && n % 5 == 0 {
            let width = 30usize;
            let filled = ((peak / 8000.0).min(1.0) * width as f32) as usize;
            let state = if !ep.calibrated() {
                "calibrating"
            } else if peak > ep.threshold() {
                "SPEECH"
            } else {
                "quiet"
            };
            print!(
                "\r  {}{} {:>4.0} dBFS  rms {:>5.0}  floor {:>5.0}  threshold {:>5.0}  {:<11}",
                "█".repeat(filled),
                "░".repeat(width - filled),
                voice::audio::db(peak),
                peak,
                ep.floor(),
                ep.threshold(),
                state
            );
            let _ = io::stdout().flush();
            peak = 0.0;
        }
        if let Some(u) = utt {
            if show_levels {
                println!();
            }
            utts.push(u);
        }
        if file.is_none() && n >= frames_max {
            break;
        }
    }
    if show_levels {
        println!();
    }
    if n == 0 {
        println!("PROBLEM      no audio: {}", cap.error_text());
        std::process::exit(1);
    }
    if let Some(u) = ep.flush() {
        utts.push(u);
    }
    if echo {
        println!(
            "echo         {echo_muted} frames muted, {echo_barge} barge-in(s) (barge_in = {}), {} utterance(s) got through",
            vc.barge_in,
            utts.len()
        );
    }
    println!(
        "audio        {:.1}s read, {} utterance(s)",
        n as f32 * 0.03,
        utts.len()
    );
    for (i, u) in utts.iter().enumerate() {
        let t = Instant::now();
        let text = whisper.transcribe(u)?;
        let norm = grammar::normalize(&text);
        let woke = grammar::strip_wake(&norm, &vc.wake_words);
        let said = woke.unwrap_or(&norm);
        let route = match instant::match_instant(said, &instant) {
            Some(i) => format!("instant {i:?}"),
            None => "the assistant".to_string(),
        };
        println!(
            "\n[{}] {:.1}s audio, {:.2}s to transcribe\n  heard   {text}\n  wake    {}\n  goes to {route}",
            i + 1,
            u.len() as f32 / voice::audio::RATE as f32,
            t.elapsed().as_secs_f32(),
            if woke.is_some() { "yes" } else { "no" },
        );
    }
    if !partial_ms.is_empty() {
        partial_ms.sort();
        println!(
            "\npartials     {} requests, median {} ms, max {} ms",
            partial_ms.len(),
            partial_ms[partial_ms.len() / 2],
            partial_ms[partial_ms.len() - 1]
        );
    }
    if let Some(mut w) = small {
        w.shutdown();
    }
    whisper.shutdown();
    Ok(())
}

fn run_tui(opts: TuiOpts) -> Result<()> {
    let r = run_tui_inner(opts);
    if TTY_STUCK.load(std::sync::atomic::Ordering::Relaxed) {
        if update::restart_pending() {
            log::error("update: not restarting, the terminal is not reading");
        }
        if let Err(e) = &r {
            log::error(&format!("exit: {e:#}"));
        }
        std::process::exit(if r.is_ok() { 0 } else { 1 });
    }
    if r.is_ok() {
        update::relaunch_if_requested();
    }
    r
}

fn run_tui_inner(opts: TuiOpts) -> Result<()> {
    let _instance = match instance::acquire() {
        Ok(l) => Some(l),
        Err(h) if h.pid != 0 => {
            let at = h
                .tty
                .as_deref()
                .map(|t| format!(" in {t}"))
                .unwrap_or_default();
            eprintln!("GodTerm is already running (pid {}{at}).", h.pid);
            if instance::focus(&h) {
                eprintln!("Switched to its window.");
            } else {
                eprintln!("Switch to that window, or quit it (Ctrl-a q) to start here.");
            }
            std::process::exit(1);
        }
        Err(_) => None,
    };
    config::secure_home();

    if _instance.is_some() {
        supervisor::mark_running();
    }

    let first_run = !Config::path().exists();
    let mut cfg = if first_run && opts.setup {
        Config::default()
    } else if first_run && setup::stdin_is_tty() {
        crate::first_run::new_home_config()?
    } else {
        Config::load_or_recover()?
    };

    let recovered = !first_run && !Config::path().exists();
    if recovered {
        if setup::stdin_is_tty() && !opts.setup {
            cfg = crate::first_run::new_home_config()?;
        } else if !opts.setup {
            let _ = cfg.save();
        }
    }

    if opts.headless {
        cfg.web.enabled = true;
    }

    if !opts.setup && !opts.headless {
        splash::at_start(&cfg);
    }
    let mut onboarding = false;
    if opts.setup {
        cfg = setup::interactive_setup(cfg)?;
        onboarding = true;
    }

    let fresh_home = crate::first_run::fresh_home(first_run, &cfg);
    let (tx, rx) = mpsc::channel::<AppEvent>();
    theme::detect_truecolor();

    let (mut screen, enhanced, restore): (
        Option<tty_out::Screen>,
        bool,
        Option<std::sync::Arc<dyn Fn() -> bool + Send + Sync>>,
    ) = if opts.headless {
        (None, false, None)
    } else {
        enable_raw_mode()?;

        let out = tty_out::Out::spawn("tty-out", io::stdout())?;
        tty_out::install(out.clone());
        let mut setup_bytes = Vec::new();
        let _ = crossterm::queue!(
            setup_bytes,
            EnterAlternateScreen,
            EnableMouseCapture,
            EnableBracketedPaste,
            crossterm::event::EnableFocusChange
        );

        if std::env::var("TERM_PROGRAM").is_ok_and(|v| v == "iTerm.app")
            || std::env::var("LC_TERMINAL").is_ok_and(|v| v == "iTerm2")
        {
            setup_bytes.extend_from_slice(b"\x1b]1337;HighlightCursorLine=false\x07");
        }
        out.send(setup_bytes);

        let enhanced = out.wait_idle(Duration::from_secs(2))
            && matches!(supports_keyboard_enhancement(), Ok(true));
        if enhanced {
            let mut v = Vec::new();
            let _ = crossterm::queue!(
                v,
                PushKeyboardEnhancementFlags(
                    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                        | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                )
            );
            out.send(v);
        }

        const RESTORE_BOUND: Duration = Duration::from_millis(1500);
        let restore_out = out.clone();
        let restore_fn: std::sync::Arc<dyn Fn() -> bool + Send + Sync> =
            std::sync::Arc::new(move || -> bool {
                let mut v = Vec::new();
                if enhanced {
                    let _ = crossterm::queue!(v, PopKeyboardEnhancementFlags);
                }
                let _ = crossterm::queue!(
                    v,
                    crossterm::terminal::EndSynchronizedUpdate,
                    crossterm::event::DisableFocusChange,
                    DisableBracketedPaste,
                    DisableMouseCapture,
                    LeaveAlternateScreen,
                    crossterm::cursor::Show
                );
                let done = restore_out.finish(v, RESTORE_BOUND);
                let _ = disable_raw_mode();
                if !done {
                    log::error("terminal output still stuck at exit; left without restoring it");
                }
                done
            });
        let panic_restore = std::sync::Arc::clone(&restore_fn);
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let me = std::thread::current();
            if me.name() != Some("main") {
                log::error(&format!(
                    "panic in thread '{}': {info}",
                    me.name().unwrap_or("unnamed")
                ));
                return;
            }
            let restored = (*panic_restore)();
            voice::kill_helpers();
            log::error(&format!("panic: {info}"));
            if !restored {
                std::process::exit(101);
            }
            default_hook(info);
        }));

        let screen = tty_out::Screen::new(out.clone())?;

        let itx = tx.clone();
        std::thread::Builder::new()
            .name("input".into())
            .spawn(move || {
                let read = std::panic::AssertUnwindSafe(|| read_input(&itx));
                if std::panic::catch_unwind(read).is_err() {
                    log::error("the input thread panicked; shutting down");
                }

                let _ = itx.send(AppEvent::InputClosed);
            })?;

        (Some(screen), enhanced, Some(restore_fn))
    };

    fn read_input(itx: &mpsc::Sender<AppEvent>) {
        {
            let mut last_key: Option<Instant> = None;

            let mut held: Option<event::Event> = None;
            loop {
                let ev = match held.take() {
                    Some(ev) => ev,
                    None => match event::read() {
                        Ok(ev) => ev,
                        Err(_) => break,
                    },
                };
                let ev = match ev {
                    event::Event::Key(k) => {
                        let burst =
                            last_key.is_some_and(|t| t.elapsed() < Duration::from_millis(15));
                        last_key = Some(Instant::now());
                        AppEvent::KeyRead(k, burst)
                    }

                    event::Event::Mouse(m) if app_mouse::is_wheel(&m) => {
                        let (n, next) = app_mouse::coalesce_wheel(&m, &mut || match event::poll(
                            Duration::ZERO,
                        ) {
                            Ok(true) => event::read().ok(),
                            _ => None,
                        });
                        held = next;
                        AppEvent::Wheel(m, n)
                    }
                    ev => AppEvent::Input(ev),
                };
                if itx.send(ev).is_err() {
                    return;
                }
            }
        }
    }

    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    for &sig in crate::platform::EXIT_SIGNALS {
        let _ = signal_hook::flag::register(sig, std::sync::Arc::clone(&stop));
    }

    pane::set_scrollback(cfg.scrollback_lines);
    let ctl_tx = tx.clone();
    let mut app = App::new(cfg, tx);
    app.apply_buffers();

    let ctl_token = match control::serve(ctl_tx) {
        Ok(t) => Some(t),
        Err(e) => {
            log::info(&format!("control socket unavailable: {e:#}"));
            app.flash(format!(
                "The assistant's control socket is unavailable: {e:#}"
            ));
            None
        }
    };

    app.start_web();

    if let Some(scr) = screen.as_mut() {
        scr.draw(|f| ui::draw(f, &mut app), |_| ())?;
    }

    if std::env::var_os(update::EAGER_ENV).is_some() {
        std::env::remove_var(update::EAGER_ENV);
        app.force_eager = true;
    }

    if supervisor::take_relaunched() {
        log::info("supervisor: started after an unclean exit; every tab comes back");
        app.force_eager = true;
    }
    let first_run = !crate::state::AppState::path().exists();
    app.autostart();

    let notes = recover::take_notes();
    if !notes.is_empty() {
        app.flash(notes.join("; "));
    }
    app.start_update_checker();

    let forced = FORCE_ONBOARDING.load(std::sync::atomic::Ordering::Relaxed);
    if app.voice_onboarding_due(fresh_home, forced) {
        app.start_voice_onboarding(onboarding);
    } else if app.cfg.accounts.is_empty() && setup::stdin_is_tty() {
        app.open_first_account();
    } else {
        app.maybe_show_setup(first_run);
        if onboarding {
            app.start_onboarding();
        } else {
            app.maybe_start_tour();
        }
    }
    app.voice.file = opts.voice_file.clone();
    app.voice.hold_supported = enhanced;
    if demo::active() {
        demo::tune(&mut app);
    }
    log::info(&format!("keyboard enhancement (hold to talk): {enhanced}"));

    if !demo::active() {
        app.open_panel_at_start();
    }
    let start_voice = app.startup_voice(opts.voice);
    if app.cfg.voice.mute_on_start {
        app.voice.muted = true;
        app.voice.muted_prev = match start_voice.as_deref() {
            Some("open") => 3,
            Some("wake") => 2,
            Some(_) => 1,
            None => 0,
        };
    } else if let Some(mode) = start_voice {
        log::info(&format!("voice: starting at launch in {mode} mode"));
        if mode == "open" && !opts.wake {
            app.voice.open_mic = true;
            app.start_voice(true);
        } else {
            let wake = opts.wake || mode != "push";
            app.start_voice(wake);
        }
    } else {
        log::info("voice: the mic starts off (it was off when GodTerm last quit)");
    }
    log::info(if opts.headless {
        "godterm started (headless backend)"
    } else {
        "godterm started"
    });

    let frame_budget = Duration::from_millis(16);
    let mut last_draw = clock::ago(frame_budget);
    let mut last_tick = Instant::now();
    let mut dirty = true;
    let mut mouse_on = true;
    let result = loop {
        let anim = app.anim_interval();
        if screen.is_some() && anim.is_some_and(|d| last_draw.elapsed() >= d) {
            dirty = true;
        }
        let mut timeout = if screen.is_none() {
            Duration::from_millis(100)
        } else if dirty {
            frame_budget.saturating_sub(last_draw.elapsed())
        } else if let Some(d) = anim {
            d.saturating_sub(last_draw.elapsed())
        } else {
            Duration::from_millis(200)
        };

        if let Some(scr) = screen.as_ref() {
            if dirty && !scr.ready() {
                let wait = if scr.stalled() { 50 } else { 4 };
                timeout = timeout.max(Duration::from_millis(wait));
            }
        }

        if app.media.claimed() {
            timeout = timeout.min(Duration::from_millis(100));
        }
        app.media_pump();

        if let Some(d) = app.web_due() {
            timeout = timeout.min(d);
        }
        if let Some(d) = app.web_retry_tick() {
            timeout = timeout.min(d.max(Duration::from_millis(50)));
        }
        match rx.recv_timeout(timeout) {
            Ok(ev) => {
                app.handle(ev);
                dirty = true;

                let budget = Instant::now();
                while budget.elapsed() < frame_budget {
                    match rx.try_recv() {
                        Ok(ev) => app.handle(ev),
                        Err(_) => break,
                    }
                    if app.quit {
                        break;
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break Ok(()),
        }
        if last_tick.elapsed() >= Duration::from_millis(250) {
            app.tick();
            last_tick = Instant::now();
            dirty = true;
        }
        if let Some(w) = app.web.as_mut() {
            w.changed |= dirty;
        }
        app.web_pump();
        if app.quit {
            break Ok(());
        }
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            log::info("signal received, shutting down");
            break Ok(());
        }

        if let Some(scr) = screen.as_mut() {
            if app.mouse_capture != mouse_on {
                mouse_on = app.mouse_capture;
                if mouse_on {
                    scr.command(EnableMouseCapture);
                } else {
                    scr.command(DisableMouseCapture);
                }

                if mouse_on {
                    scr.clear_next();
                }
                dirty = true;
            }

            let budget = if app.streaming() {
                Duration::from_millis(33)
            } else {
                frame_budget
            };
            match scr.check() {
                Some(tty_out::Health::Stalled) => log::error(&format!(
                    "terminal output stalled: nothing written for {} s (the terminal is not reading); frames wait",
                    tty_out::STALL.as_secs()
                )),
                Some(tty_out::Health::Recovered(d)) => {
                    log::info(&format!(
                        "terminal output resumed after {:.1} s; redrawing in full",
                        d.as_secs_f32()
                    ));
                    dirty = true;
                }
                None => {}
            }

            if dirty && last_draw.elapsed() >= budget && scr.ready() {
                let drawn = scr.draw(
                    |f| ui::draw(f, &mut app),
                    |b| {
                        if demo::active() {
                            demo::capture(b);
                        }
                    },
                );
                match drawn {
                    Ok(()) => {
                        last_draw = Instant::now();
                        dirty = false;
                    }
                    Err(e) if tty_out::transient(&e) => last_draw = Instant::now(),
                    Err(e) => break Err(e.into()),
                }
            }
        } else {
            dirty = false;
        }
    };

    app.shutdown();
    if app.exit_clean {
        supervisor::mark_clean();
    }
    if let Some(t) = &ctl_token {
        control::cleanup(t);
    }
    if let Some(ref r) = restore {
        if !r() {
            TTY_STUCK.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
    result
}

static FORCE_ONBOARDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static TTY_STUCK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
