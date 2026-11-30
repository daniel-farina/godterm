use std::time::{Duration, Instant};

use crate::app::App;
use crate::glowline::{Client, Desired, Phase, TabIn, Tracker};
use crate::pane::{Activity, PaneState};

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
        let mut out = vec![];
        for slot in &self.panes {
            let labels = crate::slot::tab_labels(slot);
            for (i, tab) in slot.tabs.iter().enumerate() {
                let asked = self.tab_jobs.asks.iter().any(|a| a.uid == tab.uid);
                out.push(TabIn {
                    uid: tab.uid,
                    name: labels.get(i).cloned().unwrap_or_else(|| tab.name()),
                    phase: phase_of(&tab.state, tab.activity, tab.suspended, tab.bg_wait, asked),
                });
            }
        }
        out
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
        let want = self.glowline.tracker.observe(&tabs, ms);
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
