use std::time::{Duration, Instant};

use crate::app::App;
use crate::glowline::{Client, Desired, Phase, Pill, PillAction, TabIn, Tracker};
use crate::pane::{Activity, PaneState};

/// Background agent footer markers (`<- 2 agents`) that have had no PTY activity
/// for longer than this are treated as stale rather than actively working.
const BG_FRESH_WINDOW: Duration = Duration::from_secs(180);

#[derive(Default)]
pub struct GlowlineRt {
    client: Option<Client>,
    tracker: Tracker,
    last: Option<Desired>,
    last_tick: Option<Instant>,
    epoch: Option<Instant>,
}

pub fn phase_of(
    state: &PaneState,
    activity: Activity,
    suspended: bool,
    bg_wait: bool,
    asked: bool,
) -> Phase {
    if asked {
        return Phase::Needs;
    }
    if suspended {
        return Phase::Rest;
    }
    match state {
        PaneState::Failed(_) => Phase::Failed,
        PaneState::Exited(Some(code)) if *code != 0 => Phase::Failed,
        PaneState::Running => match activity {
            Activity::Permission => Phase::Needs,
            Activity::Working => Phase::Working,
            Activity::Ready | Activity::Idle if bg_wait => Phase::Working,
            _ => Phase::Rest,
        },
        _ => Phase::Rest,
    }
}

impl App {
    pub(crate) fn glowline_tabs(&self) -> Vec<TabIn> {
        let web_base = self.web.as_ref().map(|w| (w.hub.port, w.hub.token.clone()));
        let mut out = vec![];
        for (s, slot) in self.panes.iter().enumerate() {
            let labels = crate::slot::tab_labels(slot);
            let harness = slot
                .account
                .map(|a| self.cfg.accounts[a].harness())
                .unwrap_or(crate::harness::Harness::Claude);
            for (i, tab) in slot.tabs.iter().enumerate() {
                let asked = self.tab_jobs.asks.iter().any(|a| a.uid == tab.uid);
                let bg_fresh = tab.bg_wait && tab.last_activity().elapsed() < BG_FRESH_WINDOW;
                let phase = phase_of(&tab.state, tab.activity, tab.suspended, bg_fresh, asked);
                let tid = format!("t{}", tab.uid);
                let has_mac_app = cfg!(target_os = "macos")
                    && (crate::install::app_path().is_dir()
                        || std::path::Path::new("/Applications/GodTerm.app").is_dir());
                let open = if has_mac_app {
                    Some(format!("godterm://tab/{tid}"))
                } else {
                    web_base
                        .as_ref()
                        .map(|(port, tok)| format!("http://127.0.0.1:{port}/?t={tok}&tab={tid}"))
                };
                let open_action = |act_url: &dyn Fn(&str) -> String, open: &Option<String>| {
                    if has_mac_app {
                        Some(PillAction {
                            title: "Open tab".into(),
                            open: None,
                            post: Some(act_url("open")),
                        })
                    } else {
                        open.as_ref().map(|u| PillAction {
                            title: "Open tab".into(),
                            open: Some(u.clone()),
                            post: None,
                        })
                    }
                };
                let detail = if phase == Phase::Needs {
                    self.request_of(s, i)
                        .map(|r| r.summary())
                        .or_else(|| Some("Waiting for your approval".into()))
                } else if phase == Phase::Working {
                    let tpath = self.transcript_path(s, i).or_else(|| {
                        let a = slot.account?;
                        let sid = tab.session_id.as_deref()?;
                        let cdir = self.cfg.accounts[a].config_dir();
                        crate::handoff::source_transcript(harness, &cdir, &tab.cwd, sid)
                    });
                    tpath
                        .as_deref()
                        .and_then(|p| crate::handoff::cached_preview(harness, p))
                } else {
                    None
                };
                let mut actions = vec![];
                if let Some((port, tok)) = &web_base {
                    let act_url = |op: &str| {
                        format!(
                            "http://127.0.0.1:{port}/api/glowline/act?t={tok}&tab={tid}&op={op}"
                        )
                    };
                    match phase {
                        Phase::Needs => {
                            actions.push(PillAction {
                                title: "Approve".into(),
                                open: None,
                                post: Some(act_url("approve")),
                            });
                            actions.push(PillAction {
                                title: "Deny".into(),
                                open: None,
                                post: Some(act_url("deny")),
                            });
                            if let Some(act) = open_action(&act_url, &open) {
                                actions.push(act);
                            }
                        }
                        Phase::Working => {
                            if let Some(act) = open_action(&act_url, &open) {
                                actions.push(act);
                            }
                            actions.push(PillAction {
                                title: "Interrupt (Esc)".into(),
                                open: None,
                                post: Some(act_url("interrupt")),
                            });
                        }
                        _ => {
                            if let Some(act) = open_action(&act_url, &open) {
                                actions.push(act);
                            }
                        }
                    }
                }
                out.push(TabIn {
                    uid: tab.uid,
                    name: labels.get(i).cloned().unwrap_or_else(|| tab.name()),
                    phase,
                    harness: harness.name().into(),
                    open,
                    detail,
                    actions,
                });
            }
        }
        out
    }

    fn glowline_voice_pill(&self) -> Option<Pill> {
        if !self.cfg.glowline.voice_pill {
            return None;
        }
        let speaking = self.voice.engine.as_ref().is_some_and(|v| v.speaking());
        let (text, kind, icon) = if speaking {
            ("Speaking", "info", "speaker.wave.2.fill")
        } else {
            match &self.voice.status {
                crate::voice::VoiceStatus::Listening => ("Listening", "working", "waveform"),
                crate::voice::VoiceStatus::Transcribing => ("Transcribing", "working", "waveform"),
                _ if self.voice.open_mic && !self.voice.muted => ("Mic live", "info", "mic.fill"),
                _ => return None,
            }
        };
        let has_mac_app = cfg!(target_os = "macos")
            && (crate::install::app_path().is_dir()
                || std::path::Path::new("/Applications/GodTerm.app").is_dir());
        let open = if has_mac_app {
            Some("godterm://open".into())
        } else {
            self.web
                .as_ref()
                .map(|w| format!("http://127.0.0.1:{}/?t={}", w.hub.port, w.hub.token))
        };
        Some(Pill {
            id: "voice".into(),
            kind,
            text: text.into(),
            zone: "right",
            ttl: 0,
            label: Some("GodTerm Voice".into()),
            icon: Some(icon.into()),
            open,
            detail: Some(format!("GodTerm voice: {text}")),
            ephemeral: true,
            actions: vec![],
        })
    }

    pub(crate) fn glowline_tick(&mut self) {
        if !self.cfg.glowline.enabled {
            if self.glowline.client.is_some() {
                self.glowline_stop();
            }
            return;
        }
        if self
            .glowline
            .last_tick
            .is_some_and(|t| t.elapsed() < Duration::from_millis(250))
        {
            return;
        }
        let now = Instant::now();
        self.glowline.last_tick = Some(now);
        if self.glowline.client.is_none() {
            let Some(path) = crate::glowline::default_socket() else {
                return;
            };
            self.glowline.client = Some(Client::start(path));
        }
        let tabs = self.glowline_tabs();
        let epoch = *self.glowline.epoch.get_or_insert(now);
        let ms = now.duration_since(epoch).as_millis() as u64;
        let mut want = self.glowline.tracker.observe(&tabs, ms);
        if let Some(vp) = self.glowline_voice_pill() {
            want.pills.push(vp);
        }
        if self.glowline.last.as_ref() != Some(&want) {
            if let Some(c) = &self.glowline.client {
                c.send(want.clone());
            }
            self.glowline.last = Some(want);
        }
    }

    pub(crate) fn glowline_stop(&mut self) {
        if let Some(c) = self.glowline.client.take() {
            c.shutdown();
        }
        self.glowline = GlowlineRt::default();
    }
}
