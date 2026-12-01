use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::{Duration, Instant};

use crate::app::App;
use crate::assistant::{Brain, BrainEvent};
use crate::pane::Activity;

const CUT_OFF_FRESH: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Who {
    User,
    Reply,
    Tool,
    Note,

    Preamble,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub who: Who,
    pub text: String,

    pub at: i64,
    pub tab: Option<(u64, String)>,
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

impl Entry {
    pub fn new(who: Who, text: impl Into<String>) -> Entry {
        Entry::at(who, text, now_ms())
    }

    pub fn at(who: Who, text: impl Into<String>, at: i64) -> Entry {
        Entry {
            who,
            text: text.into(),
            at,
            tab: None,
        }
    }

    pub fn tagged(mut self, tab: Option<(u64, String)>) -> Entry {
        self.tab = tab;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChatGeo {
    pub area: ratatui::layout::Rect,
    pub total: usize,
    pub view: usize,
}

impl ChatGeo {
    pub fn bar(&self) -> ratatui::layout::Rect {
        crate::scrollbar::bar_rect(self.area)
    }
    pub fn contains(&self, col: u16, row: u16) -> bool {
        crate::hits::contains(self.area, col, row)
    }

    pub fn top(&self, off: usize) -> usize {
        self.total.saturating_sub(self.view).saturating_sub(off)
    }
}

#[derive(Default)]
pub struct AssistantState {
    pub brain: Option<Brain>,
    pub log: Vec<Entry>,

    pub current: String,
    pub busy: bool,
    pub show: bool,

    pub focused: bool,
    pub input: String,

    pub caret: crate::input_edit::Caret,

    pub input_geo: std::cell::Cell<Option<crate::app_input::InputGeo>>,

    pub input_top: std::cell::Cell<usize>,

    pub input_drag: bool,

    pub chat_off: std::cell::Cell<usize>,

    pub chat_seen: std::cell::Cell<usize>,

    pub chat_geo: std::cell::Cell<Option<ChatGeo>>,

    pub bar_drag: Option<u16>,

    pub win: crate::app_panelwin::PanelWin,

    pub edge_drag: bool,

    pub main_geo: std::cell::Cell<(u16, u16)>,

    pub width_shown: Option<Instant>,

    got_delta: bool,

    pub follow_up: bool,
    pub last_cost: Option<f64>,
    pub started: Option<Instant>,

    pub turns_in_brain: u32,

    pub carry: Option<String>,

    pub heard_at: Option<Instant>,
    pub timing: Timing,

    pub last_timing: Option<String>,

    pub warm_tried: Option<Instant>,

    pub muted: bool,

    pub turn_spoken: bool,

    pub asked_at: Option<Instant>,

    block: String,
    tools_this_turn: u32,

    finals: Vec<String>,

    held: Vec<String>,

    pub conv: Option<crate::assistant_history::ConvLog>,

    pub history: Option<crate::assistant_history::HistoryUi>,

    pub trimmed_replies: usize,

    pub seen_replies: std::cell::Cell<usize>,

    pub resume_after: Option<String>,

    pub reset_after_turn: bool,

    pub last_user: String,

    pub stale: u32,

    pub cut_off: Option<Instant>,

    pub resume_note: Option<String>,

    pub direct_note: Option<String>,

    pub brainstorm_note: Option<String>,

    pub brain_fresh: bool,

    pub prompt_dirty: bool,

    pub turn_reads: u32,

    pub memory_count: Option<(Instant, usize)>,

    pub last_event: Option<Instant>,

    queued_after_cut: bool,

    pub ignored_turn: bool,

    pub account_after: Option<Option<usize>>,

    pub stale_ids: std::collections::HashMap<u64, String>,
    purged: bool,

    pub unsaid: Option<(Instant, String)>,

    pub spoken: Vec<String>,

    pub system_turn: bool,

    pub turn_tabs: Vec<u64>,

    pub web_client: Option<u64>,

    pub pending_web: Option<u64>,

    pub token_cap: Option<u32>,

    cap_retried: bool,

    pub(crate) last_turn: Option<(String, Option<String>, Option<String>)>,

    pub show_admin: bool,

    pub show_details: bool,

    pub input_hist: Vec<String>,
    pub hist_pos: Option<usize>,

    pub last_key_at: Option<Instant>,

    pub expanded: std::collections::HashSet<usize>,

    pub remote: Option<crate::app_remote::Remote>,
    pub remote_pending: Option<crate::app_remote::RemotePending>,

    pub sent: std::collections::VecDeque<String>,

    pub turn_remote: bool,

    pub remote_armed: Option<Instant>,

    pub remote_flow: Option<crate::app_remote::RemoteFlow>,

    pub remote_retry_at: Option<Instant>,

    pub remote_off_by_user: bool,

    pub remote_last_url: Option<String>,

    pub fresh_session: bool,

    pub resumed: Option<u64>,

    pub crash_checked: bool,

    pub eager_start: bool,

    pub work_seen: crate::app_workstatus::WorkSeen,

    pub report_held_logged: Option<Instant>,

    pub follow_ups: Vec<crate::app_followup::FollowUp>,
    pub follow_seq: u64,

    pub report_retry: Option<Instant>,

    pub selfswitch: crate::app_selfswitch::SelfSwitch,

    pub quiet: crate::app_quiet::QuietGate,

    pub events: crate::app_events::Inbox,

    pub pending_images: Vec<crate::assistant_images::Attachment>,

    pub images: Vec<crate::assistant_images::Attachment>,

    pub image_seq: u32,

    pub next_images: Vec<crate::assistant_images::Attachment>,

    pub images_pruned: bool,

    pub clipboard: Option<Box<dyn crate::assistant_images::Clipboard>>,

    pub bound: Option<crate::tab_conv::TabConv>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Timing {
    pub heard: Option<Instant>,
    pub asked: Option<Instant>,
    pub first_token: Option<Instant>,
    pub first_tool: Option<Instant>,
    pub first_audio: Option<Instant>,
    pub stt_ms: Option<u32>,
}

impl Timing {
    pub fn summary(&self, endpoint_ms: u32) -> String {
        let base = self.heard.or(self.asked);
        let ms =
            |t: Option<Instant>| -> Option<u128> { Some(t?.duration_since(base?).as_millis()) };
        let mut parts = vec![];
        if self.heard.is_some() {
            parts.push(format!("end of speech {endpoint_ms} ms"));
        }
        if let Some(s) = self.stt_ms {
            parts.push(format!("STT {s} ms"));
        }
        if let Some(m) = ms(self.asked) {
            parts.push(format!("sent +{m}"));
        }
        if let Some(m) = ms(self.first_tool) {
            parts.push(format!("first tool +{m}"));
        }
        if let Some(m) = ms(self.first_token) {
            parts.push(format!("first token +{m}"));
        }
        if let Some(m) = ms(self.first_audio) {
            parts.push(format!("first audio +{m} ms"));
        }
        parts.join(" · ")
    }
}

impl App {
    pub fn assistant_on(&self) -> bool {
        self.cfg.assistant.mode != "off"
    }

    pub fn assistant_account_for(&self, provider: &crate::providers::Provider) -> Option<usize> {
        let h = crate::providers::effective_harness(provider)?;
        let same = |a: usize| self.cfg.accounts[a].harness() == h;
        let usable = |a: usize| {
            let tok = h == crate::harness::Harness::Claude
                && crate::acct_tokens::env_for(&self.cfg.accounts[a].name).is_some();
            same(a) && (self.accounts[a].login.logged_in() || tok)
        };
        let best_usable = || {
            let best = self
                .accounts
                .iter()
                .enumerate()
                .filter(|(i, _)| usable(*i))
                .filter_map(|(i, st)| st.effective_left().map(|l| (i, l)))
                .filter(|(_, l)| *l >= 2.0)
                .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(i, _)| i);
            best.or_else(|| (0..self.cfg.accounts.len()).find(|&a| usable(a)))
        };

        let want = self.cfg.assistant.account.trim();
        if !want.is_empty()
            && !want.eq_ignore_ascii_case("best")
            && !want.eq_ignore_ascii_case("auto")
        {
            if let Some(pinned) = self
                .cfg
                .accounts
                .iter()
                .position(|a| a.name == want || a.display() == want)
                .filter(|&a| same(a))
            {
                if usable(pinned) {
                    return Some(pinned);
                }
                if let Some(live) = best_usable() {
                    return Some(live);
                }
                if provider.own_home.is_none() {
                    return Some(pinned);
                }
                return None;
            }
        }
        best_usable()
    }

    pub fn assistant_account(&self) -> Option<usize> {
        self.assistant_account_for(crate::providers::by_id(&self.cfg.assistant.provider))
    }

    pub fn assistant_note(&mut self, text: impl Into<String>) {
        self.note(text);
    }

    pub(crate) fn note(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.told_record("panel note", &text, crate::told::Channel::Panel, false);
        if let Some(c) = &self.assistant.conv {
            c.write("note", serde_json::json!({"text": text}));
        }
        self.assistant.log.push(Entry::new(Who::Note, text));
        self.trim_log();
    }

    fn trim_log(&mut self) {
        if self.assistant.log.len() > 200 {
            let cut = self.assistant.log.len() - 200;
            self.assistant.trimmed_replies += self.assistant.log[..cut]
                .iter()
                .filter(|e| e.who == Who::Reply)
                .count();
            self.assistant.log.drain(..cut);
        }
    }

    pub fn ensure_brain(&mut self) -> Result<(), String> {
        let mid = self.pending_confirms.iter().any(|p| p.answerable())
            || self.deliveries.iter().any(|d| !d.done());
        if self.assistant.turns_in_brain >= self.cfg.assistant.reset_after_turns.max(2)
            && !self.assistant.busy
            && !mid
        {
            let carry = match &self.assistant.conv {
                Some(c) => crate::assistant_history::carry_summary(
                    &crate::assistant_history::read(&c.path),
                ),
                None => {
                    let last: Vec<String> = self
                        .assistant
                        .log
                        .iter()
                        .rev()
                        .filter(|e| matches!(e.who, Who::User | Who::Reply))
                        .take(6)
                        .map(|e| e.text.chars().take(200).collect())
                        .collect();
                    last.into_iter().rev().collect::<Vec<_>>().join(" / ")
                }
            };
            self.assistant.carry = (!carry.is_empty()).then_some(carry);
            self.assistant.brain = None;
            self.assistant.turns_in_brain = 0;

            self.assistant.fresh_session = true;
        }
        let mut provider = crate::providers::by_id(&self.cfg.assistant.provider);
        let best = self.cfg.assistant.account.eq_ignore_ascii_case("best")
            || self.cfg.assistant.account.eq_ignore_ascii_case("auto")
            || self.cfg.assistant.account.trim().is_empty();
        let want = self.assistant_account_for(provider);
        let model = crate::providers::model_for(provider, &self.cfg.assistant);
        if let Some(b) = self.assistant.brain.as_mut() {
            if b.running()
                && b.provider == provider.id
                && b.model == model
                && ((provider.own_home.is_some() && want.is_none()) || best || b.account == want)
            {
                return Ok(());
            }
        }
        self.assistant.brain = None;
        self.remote_lost("the assistant restarted");
        let mut extra_env = vec![];
        let (account, home, label) = if let Some(a) = want {
            let h = crate::providers::effective_harness(provider);
            let token = (self.cfg.accounts[a].harness() == crate::harness::Harness::Claude
                && h == Some(crate::harness::Harness::Claude))
            .then(|| crate::acct_tokens::env_for(&self.cfg.accounts[a].name))
            .flatten();
            if !self.accounts[a].login.logged_in() && token.is_none() {
                if let Some((alt_p, alt_a)) = crate::providers::PROVIDERS.iter().find_map(|alt| {
                    self.assistant_account_for(alt)
                        .filter(|&i| self.accounts[i].login.logged_in())
                        .map(|i| (alt, i))
                }) {
                    let old_label = self.cfg.accounts[a].display().to_string();
                    provider = alt_p;
                    let dir = self.cfg.accounts[alt_a].config_dir();
                    let _ = crate::trust::seed_trust(&dir, &crate::assistant::dir());
                    let new_label = self.cfg.accounts[alt_a].display().to_string();
                    self.note(format!(
                        "{old_label} is signed out — running on {} ({new_label}).",
                        provider.name
                    ));
                    (Some(alt_a), dir, new_label)
                } else {
                    return Err(format!(
                        "{} is not logged in",
                        self.cfg.accounts[a].display()
                    ));
                }
            } else {
                let pinned_name = self.cfg.assistant.account.trim();
                if !best {
                    if let Some(dead) = self
                        .cfg
                        .accounts
                        .iter()
                        .position(|ac| ac.name == pinned_name || ac.display() == pinned_name)
                        .filter(|&d| d != a && Some(self.cfg.accounts[d].harness()) == h)
                    {
                        self.note(format!(
                            "{} is signed out — switched to {}.",
                            self.cfg.accounts[dead].display(),
                            self.cfg.accounts[a].display()
                        ));
                    }
                }
                if token.is_some() {
                    crate::log::info(&format!(
                        "assistant: {} runs with its long-lived token",
                        self.cfg.accounts[a].name
                    ));
                }
                extra_env.extend(token);
                let dir = self.cfg.accounts[a].config_dir();
                let _ = crate::trust::seed_trust(&dir, &crate::assistant::dir());
                (Some(a), dir, self.cfg.accounts[a].display().to_string())
            }
        } else if let Some(home) = provider.own_home {
            (None, home(), format!("{}'s own login", provider.name))
        } else if let Some((alt_p, alt_a)) = crate::providers::PROVIDERS.iter().find_map(|alt| {
            self.assistant_account_for(alt)
                .filter(|&i| self.accounts[i].login.logged_in())
                .map(|i| (alt, i))
        }) {
            let prev_name = provider.name;
            provider = alt_p;
            let dir = self.cfg.accounts[alt_a].config_dir();
            let _ = crate::trust::seed_trust(&dir, &crate::assistant::dir());
            let new_label = self.cfg.accounts[alt_a].display().to_string();
            self.note(format!(
                "No signed-in {prev_name} account — running on {} ({new_label}).",
                provider.name
            ));
            (Some(alt_a), dir, new_label)
        } else {
            return Err("no logged in account for the assistant".into());
        };
        let mut acfg = self.cfg.assistant.clone();
        if let Some(c) = self.assistant.token_cap {
            acfg.max_output_tokens = acfg.max_output_tokens.max(c);
        }
        let model = crate::providers::model_for(provider, &acfg);
        let session = self.session_plan(provider, account, &home);
        let resumed = session.as_ref().is_some_and(|s| s.resume);
        let ctx = crate::providers::StartCtx {
            session,
            bin: (provider.bin)(&self.cfg),
            home,
            cfg: &acfg,
            model: model.clone(),
            pass_env: &self.cfg.pass_env,
            events: self.tx.clone(),
            gen: crate::assistant::next_gen(),
            system_prompt: match &self.assistant.bound {
                Some(b) => crate::tab_conv::system_prompt(&b.name),
                None => format!(
                    "{}{}",
                    crate::assistant::system_prompt(&acfg.style),
                    crate::learned::prompt_section(&crate::learned::load())
                ),
            },
            extra_env,
        };
        let b = Brain::start(provider, account, ctx).map_err(|e| format!("{e:#}"))?;
        crate::log::info(&format!(
            "assistant: started {} on {label} ({model})",
            provider.name
        ));
        self.note(format!(
            "Assistant: {} on {label} ({model}){}.",
            provider.name,
            if account.is_some() {
                "; it spends this account's quota"
            } else {
                ""
            }
        ));
        self.assistant.resumed = None;
        if resumed {
            self.assistant.resumed = Some(b.gen);
            self.assistant.carry = None;
            self.assistant.brain_fresh = false;
            self.note("It continues its own session.");
        } else {
            self.assistant.brain_fresh = true;
        }
        self.assistant.turns_in_brain = 0;
        self.assistant.brain = Some(b);
        self.assistant.started = Some(Instant::now());
        Ok(())
    }

    pub fn state_preamble(&self) -> String {
        if let Some(b) = &self.assistant.bound {
            return self.tab_conv_context(b.uid);
        }
        const BUDGET: usize = 2400;
        let mut s = String::from("<state>\n");
        for a in 0..self.cfg.accounts.len() {
            let st = &self.accounts[a];
            let left = match st.five_hour_left() {
                Some(_) if st.five_hour_reset_passed() => "5h reset, refreshing".to_string(),
                Some(l) => format!("{l:.0}% 5h"),
                None => "?".into(),
            };
            let week = self
                .week_left(a)
                .map(|l| format!(" {l:.0}% wk"))
                .unwrap_or_default();
            let week = match st.binding() {
                Some((e, which, at)) if e < 2.0 => format!(
                    "{week} OUT ({which} limit, resets {})",
                    at.map(|t| t
                        .with_timezone(&chrono::Local)
                        .format("%a %H:%M")
                        .to_string())
                        .unwrap_or_else(|| "?".into())
                ),
                _ => week,
            };

            let stale = st
                .usage_good_at
                .filter(|t| chrono::Utc::now() - *t > chrono::Duration::minutes(10))
                .map(|t| format!(" (as of {} ago)", crate::usage::age(t, chrono::Utc::now())))
                .unwrap_or_default();
            s.push_str(&format!(
                "a{} {}: {}{left}{week}{stale}{}\n",
                a + 1,
                self.cfg.accounts[a].display(),
                if st.login.logged_in() {
                    ""
                } else {
                    "LOGGED OUT "
                },
                if self.brain_account() == Some(a) {
                    " (you)"
                } else {
                    ""
                }
            ));
        }
        let mut shown = 0;
        let total: usize = self.panes.iter().map(|p| p.tabs.len()).sum();
        'outer: for (si, slot) in self.panes.iter().enumerate() {
            for (ti, t) in slot.tabs.iter().enumerate() {
                let state = match t.activity {
                    Activity::Working => "working".to_string(),
                    Activity::Permission => format!(
                        "WAITING {}",
                        crate::sessions::snippet(
                            &self
                                .request_of(si, ti)
                                .map(|r| r.summary())
                                .unwrap_or_else(|| "approval".into()),
                            60
                        )
                    ),

                    Activity::Ready => match self.tab_background_work(si, ti) {
                        Some(w) => {
                            let a = self.tab_activity(si, ti);
                            let w = match a.subagents_line() {
                                Some(l) => {
                                    let mut parts = vec![l];
                                    if a.background_shells > 0 {
                                        parts.push(crate::control::plural(
                                            a.background_shells,
                                            "shell",
                                        ));
                                    }
                                    if a.background_tasks > 0 {
                                        parts.push(crate::control::plural(
                                            a.background_tasks,
                                            "task",
                                        ));
                                    }
                                    parts.join(", ")
                                }
                                None => w,
                            };
                            format!("WORKING in background ({w}), not idle")
                        }
                        None => "ready".into(),
                    },
                    Activity::Starting => "starting".into(),
                    Activity::Exited => "ended".into(),
                    Activity::Idle => {
                        if t.suspended {
                            "paused".into()
                        } else {
                            "off".into()
                        }
                    }
                };
                let focus = if si == self.focus && ti == slot.active {
                    " *"
                } else {
                    ""
                };
                let _ = si;
                let loops = self.loops_in(t.uid);
                let queued = self.queued_for(t.uid);

                let state = match self.tab_label(si, ti) {
                    Some(
                        l @ (crate::tab_labels::TabLabel::Finished
                        | crate::tab_labels::TabLabel::Confirm
                        | crate::tab_labels::TabLabel::Limit
                        | crate::tab_labels::TabLabel::Error),
                    ) => format!("{state} [{}]", l.word()),
                    _ => state,
                };

                let state = match (self.tab_model_label(si, ti), self.queued_model(t.uid)) {
                    (Some(m), Some(q)) => format!("{state} {m}, {} queued", q.label),
                    (None, Some(q)) => format!("{state} {} queued", q.label),
                    (Some(m), None) => format!("{state} {m}"),
                    (None, None) => state,
                };
                let line = format!(
                    "{} a{} tab{} \"{}\" {}: {state}{}{}{focus}{}\n",
                    crate::control::tab_id(t.uid),
                    slot.account.map(|a| a + 1).unwrap_or(0),
                    ti + 1,
                    crate::sessions::snippet(&t.name(), 24),
                    crate::sessions::snippet(&crate::config::tilde(&t.cwd), 32),
                    if loops > 0 {
                        format!(" {loops}loop")
                    } else {
                        String::new()
                    },
                    if queued > 0 {
                        format!(" {queued}queued")
                    } else {
                        String::new()
                    },
                    if self.last_target == Some(t.uid) {
                        " last"
                    } else {
                        ""
                    }
                );
                if s.len() + line.len() > BUDGET {
                    break 'outer;
                }
                s.push_str(&line);
                shown += 1;
            }
        }
        if shown < total {
            s.push_str(&format!("...{} more tabs (get_state)\n", total - shown));
        }

        s.push_str(&self.deliveries_state_lines());

        for p in &self.pending_confirms {
            if p.answerable() {
                s.push_str(&format!(
                    "PENDING {} token {}: \"{}\" asked {} s ago\n",
                    p.tool,
                    p.token,
                    p.summary,
                    p.age().as_secs()
                ));
            } else {
                s.push_str(&format!(
                    "expired question (a yes now does nothing; reissue_token {} asks it again): {} \"{}\"\n",
                    p.token, p.tool, p.summary
                ));
            }
        }
        s.push_str(&self.modes_line());
        s.push_str(&self.pending_answers_line());
        s.push_str(&self.events_line());
        s.push_str(&self.update_state_line());
        s.push_str(&self.admin_state_lines());
        s.push_str(&self.acct_state_lines());
        s.push_str(&self.grid_state_line());
        s.push_str(&self.provider_state_line());
        s.push_str(&self.speaker_state_line());
        s.push_str(&self.failover_state_line());
        s.push_str(&self.setup_state_line());
        s.push_str(&self.remote_state_line());
        s.push_str(&self.told_state_lines());

        s.push_str(&match self.pause_left() {
            Some(left) => format!("listening_paused: {left} s left\n"),
            None => "listening_paused: no (listening is active)\n".to_string(),
        });
        s.push_str(&self.web_turn_line());
        s.push_str("(t.. = tab id, a = account, tabN = position in the account, * focused, last = the tab you used last)\n</state>");
        s
    }

    pub fn remembered_tabs_now(&mut self, refs: &[crate::assistant_memory::TabRef]) -> String {
        self.assistant.stale_ids.clear();
        let mut lines = vec![];
        for r in refs {
            let Some(old) = r.tab.strip_prefix('t').and_then(|n| n.parse::<u64>().ok()) else {
                continue;
            };
            if r.session.is_none() && r.folder.is_none() {
                continue;
            }
            let what = match (&r.session, &r.folder) {
                (_, Some(f)) => f.clone(),
                (Some(s), None) => format!("session {}", crate::paths::head(s, 8)),
                _ => continue,
            };
            let folder = r.folder.as_ref().map(|f| crate::config::expand_tilde(f));
            let matches = |t: &crate::pane::Pane| {
                r.session.is_some() && t.session_id == r.session
                    || folder.as_ref().is_some_and(|f| *f == t.cwd)
            };
            let all = self.all_tabs();
            let now = all
                .iter()
                .find(|&&(s, t)| {
                    let p = &self.panes[s].tabs[t];
                    r.session.is_some() && p.session_id == r.session
                })
                .or_else(|| all.iter().find(|&&(s, t)| matches(&self.panes[s].tabs[t])))
                .copied();
            let same = self.find_tab(old).filter(|&(s, t)| {
                let p = &self.panes[s].tabs[t];
                match (&r.session, &p.session_id) {
                    (Some(a), Some(b)) => a == b,
                    _ => matches(p),
                }
            });
            if same.is_some() {
                continue;
            }
            let where_now = match now {
                Some((s, t)) => format!(
                    "{what} is {} on {}",
                    crate::control::tab_id(self.panes[s].tabs[t].uid),
                    self.describe_tab(s)
                ),
                None => format!("{what} is not open in a tab now"),
            };
            let other = self
                .find_tab(old)
                .map(|(s, t)| {
                    format!(
                        "{} is now \"{}\" on {}, a different tab; ",
                        r.tab,
                        crate::sessions::snippet(&self.panes[s].tabs[t].name(), 24),
                        self.describe_tab(s)
                    )
                })
                .unwrap_or_else(|| format!("{} is gone; ", r.tab));
            let line = format!("{other}{where_now}.");
            if self.find_tab(old).is_some() {
                self.assistant.stale_ids.insert(old, line.clone());
            }
            lines.push(line);
        }
        if lines.is_empty() {
            return String::new();
        }
        format!(
            "(Tab ids in that memory are from then and may name other tabs now: {} Use the ids in the state.)\n",
            lines.join(" ")
        )
    }

    pub fn brain_account(&self) -> Option<usize> {
        self.assistant
            .brain
            .as_ref()
            .and_then(|b| b.account)
            .or_else(|| self.assistant_account())
    }

    pub fn modes_line(&self) -> String {
        let voice = match self.voice_mode() {
            0 => "off",
            1 => "push to talk",
            2 => "wake word",
            _ => "open mic",
        };
        let mut parts = vec![
            chrono::Local::now().format("now %a %H:%M").to_string(),
            format!("voice {voice}"),
        ];
        if self.voice.muted {
            parts.push("mic MUTED (the user unmutes it)".into());
        }
        if let Some(d) = &self.direct.on {
            parts.push(format!(
                "DIRECT MODE with {} ({}): the user's speech goes straight to that tab, not to you",
                crate::control::tab_id(d.uid),
                d.name
            ));
        }
        if let Some(b) = self.brainstorm_state_words() {
            parts.push(b);
        }
        if let Some(u) = self.updates_state_words() {
            parts.push(u);
        }
        parts.push(if self.privacy() {
            "privacy ON (never say an email address)".into()
        } else if self.show_email_global() {
            "emails shown".into()
        } else {
            "emails hidden".into()
        });
        let focus = self
            .panes
            .get(self.focus)
            .and_then(|p| p.account)
            .map(|a| format!("a{}", a + 1))
            .unwrap_or_else(|| "?".into());
        parts.push(format!(
            "layout {}{}, focus {focus}",
            self.layout_name(),
            if self.zoom {
                ", ZOOMED"
            } else {
                ", not zoomed"
            }
        ));
        let hidden: Vec<String> = self
            .panes
            .iter()
            .filter(|p| p.hidden)
            .filter_map(|p| p.account.map(|a| format!("a{}", a + 1)))
            .collect();
        if !hidden.is_empty() {
            parts.push(format!("hidden panes {}", hidden.join(" ")));
        }
        if self.memory_saver_on() {
            parts.push("memory saver on".into());
        }
        if !self.pending_confirms.iter().any(|p| p.answerable()) {
            parts.push("no question waits for a yes".into());
        }
        if !self.deliveries.iter().any(|d| !d.done()) {
            parts.push("no prompt queued or sending".into());
        }
        format!("{}\n", parts.join(" · "))
    }

    pub fn ask_assistant(&mut self, text: &str) {
        self.ask_assistant_from(text, None);
    }

    pub fn ask_assistant_from(&mut self, text: &str, heard: Option<&str>) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        if heard.is_some() {
            self.quiet_user_spoke();
        } else {
            self.quiet_user_typed();
        }
        if self.assistant.bound.is_some() {
            self.tab_conv_ask(text, heard);
            return;
        }
        if (heard.is_none() && self.onboarding_typed(text))
            || self.self_switch_heard(text)
            || self.say_more(text)
            || self.cancel_follow_ups_said(text)
            || self.resend_said(text)
        {
            return;
        }
        self.start_turn(text, heard, None);
    }

    pub fn ask_assistant_system(&mut self, note: &str, msg: &str) {
        if self.assistant.bound.is_some() {
            return;
        }
        self.start_turn(msg, None, Some(note));
    }

    pub(crate) fn turn_web_client(&mut self, spoken: bool) -> Option<u64> {
        self.assistant
            .pending_web
            .take()
            .or_else(|| spoken.then(|| self.web_voice_client()).flatten())
    }

    pub(crate) fn start_turn(&mut self, text: &str, heard: Option<&str>, system: Option<&str>) {
        self.assistant.cap_retried = false;
        self.assistant.last_turn = Some((
            text.to_string(),
            heard.map(str::to_string),
            system.map(str::to_string),
        ));
        self.assistant.unsaid = None;
        self.assistant.system_turn = system.is_some();
        self.assistant.turn_tabs.clear();
        self.assistant.web_client = if system.is_none() {
            self.turn_web_client(heard.is_some())
        } else {
            None
        };

        if system.is_none() {
            self.assistant.turn_spoken = heard.is_some();
        }
        if system.is_none() {
            self.assistant.chat_off.set(0);
        }
        self.assistant.log.push(match system {
            Some(note) => Entry::new(Who::Note, note.to_string()),
            None => Entry::new(Who::User, text.to_string()),
        });
        let images = if system.is_none() {
            std::mem::take(&mut self.assistant.next_images)
        } else {
            vec![]
        };
        for a in &images {
            self.assistant
                .log
                .push(Entry::new(Who::Note, format!("\u{1F4CE} {}", a.label())));
        }

        self.assistant.last_user = if system.is_some() {
            String::new()
        } else {
            text.to_string()
        };
        self.assistant.ignored_turn = false;
        self.trim_log();

        self.refresh_brain_for_rules();
        self.assistant.turn_reads = 0;
        if let Err(e) = self.ensure_brain() {
            self.note(format!("Could not start: {e}"));
            self.flash(format!("Assistant: {e}"));
            return;
        }

        let memory = if std::mem::take(&mut self.assistant.brain_fresh)
            && self.cfg.assistant.memory_days > 0
            && self.assistant.bound.is_none()
        {
            crate::assistant_memory::block(self.cfg.assistant.memory_days).map(|b| {
                let refs = crate::assistant_memory::recent_tab_refs(self.cfg.assistant.memory_days);
                format!("{b}{}", self.remembered_tabs_now(&refs))
            })
        } else {
            None
        };
        self.assistant_turn += 1;
        self.assistant_calls = 0;
        self.assistant.last_event = Some(Instant::now());
        self.assistant.turns_in_brain += 1;
        self.assistant.timing = Timing {
            asked: Some(Instant::now()),
            heard: self.assistant.heard_at.take(),
            stt_ms: self.voice.cur_stats_stt(),
            ..Default::default()
        };
        self.assistant.current.clear();
        self.assistant.block.clear();
        self.assistant.finals.clear();
        self.assistant.held.clear();
        self.assistant.tools_this_turn = 0;
        self.assistant.muted = false;
        self.assistant.got_delta = false;
        self.assistant.busy = true;
        self.voice.action = Some("asking the assistant...".into());
        let (account, model) = self
            .assistant
            .brain
            .as_ref()
            .map(|b| {
                (
                    b.account
                        .map(|a| self.cfg.accounts[a].display().to_string())
                        .unwrap_or_else(|| format!("{}'s own login", b.provider)),
                    b.model.clone(),
                )
            })
            .unwrap_or_default();
        let conv = self
            .assistant
            .conv
            .get_or_insert_with(crate::assistant_history::ConvLog::new);
        match heard {
            _ if system.is_some() => conv.write("system", serde_json::json!({"text": text, "account": account, "model": model})),
            Some(h) => conv.write("user", serde_json::json!({"text": text, "via": "voice", "heard": h, "account": account, "model": model})),
            None => conv.write("user", serde_json::json!({"text": text, "via": "typed", "account": account, "model": model, "images": images.iter().map(|a| a.path.display().to_string()).collect::<Vec<_>>()})),
        }

        let mut earlier = memory.unwrap_or_default();
        if let Some(c) = self.assistant.carry.take() {
            earlier.push_str(&format!("(Earlier in this conversation: {c})\n"));
        }
        if let Some(n) = self.assistant.resume_note.take() {
            earlier.push_str(&format!("{n}\n"));
        }
        if let Some(n) = self.assistant.direct_note.take() {
            earlier.push_str(&format!("{n}\n"));
        }
        if let Some(n) = self.assistant.brainstorm_note.take() {
            earlier.push_str(&format!("{n}\n"));
        }
        if let Some(n) = self.onboarding_turn_note().filter(|_| system.is_none()) {
            earlier.push_str(&n);
        }
        if self.take_cut_off() {
            earlier.push_str("(The user talked over your previous answer and cut it off; nothing more of it runs. What they say now takes over: \"no, I meant...\" corrects that request.)\n");
        }
        self.assistant.queued_after_cut = self.assistant.stale > 0;

        let spoken = if heard.is_some() { "(spoken) " } else { "" };
        let (image_note, blocks) = self.turn_images(&images);
        let msg = format!(
            "{earlier}{spoken}{text}{image_note}\n\n{}",
            self.state_preamble()
        );
        self.assistant.turn_remote = false;
        self.assistant.sent.push_back(msg.clone());
        if self.assistant.sent.len() > 20 {
            self.assistant.sent.pop_front();
        }
        let sent = self
            .assistant
            .brain
            .as_mut()
            .map(|b| b.send_images(&msg, &blocks));
        match sent {
            Some(Err(e)) => {
                self.assistant.busy = false;
                self.assistant.brain = None;
                self.note(format!("Could not send: {e}"));
            }

            Some(Ok(_)) => self.told_turn_sent(),
            None => {}
        }
        if system.is_some() {
            crate::log::info(&format!(
                "assistant: system turn: {}",
                text.chars().take(300).collect::<String>()
            ));
        } else {
            crate::log::info(&format!("assistant: user: {text}"));
        }
    }

    pub(crate) fn reset_turn_state(&mut self) {
        self.assistant.brain = None;
        self.assistant.stale = 0;
        self.assistant.queued_after_cut = false;
        self.assistant.busy = false;
        self.assistant.muted = false;
        self.assistant.last_event = None;
        self.assistant.current.clear();
        self.assistant.block.clear();
        self.assistant.finals.clear();
        self.assistant.held.clear();
        self.assistant.system_turn = false;
        self.assistant.web_client = None;
        self.assistant.unsaid = None;
        if self
            .voice
            .action
            .as_deref()
            .is_some_and(|a| a.starts_with("asking"))
        {
            self.voice.action = None;
        }
    }

    pub fn reset_assistant(&mut self) {
        if self.assistant.bound.is_some() {
            self.tab_conv_reset();
            return;
        }
        self.assistant.brain = None;
        self.assistant.fresh_session = true;
        self.assistant.conv = None;
        self.assistant.carry = None;
        self.last_target = None;
        self.assistant.busy = false;
        self.assistant.current.clear();
        self.pending_confirms.clear();
        self.note("New conversation.");
        self.flash("Assistant: new conversation");
    }

    pub fn set_assistant_account_after_turn(&mut self, a: Option<usize>) {
        if self.assistant.busy {
            self.assistant.account_after = Some(a);
        } else {
            self.set_assistant_account(a);
        }
    }

    pub fn set_assistant_account(&mut self, a: Option<usize>) {
        let h = crate::providers::effective_harness(crate::providers::by_id(
            &self.cfg.assistant.provider,
        ));
        if let Some(i) = a.filter(|&i| {
            h == Some(self.cfg.accounts[i].harness()) && self.brain_account() != Some(i)
        }) {
            let msg = self.move_assistant(i, "You asked");
            crate::log::info(&format!("assistant: account set: {msg}"));
            return;
        }
        let name = a
            .map(|i| self.cfg.accounts[i].name.clone())
            .unwrap_or_else(|| "best".into());
        let _ = crate::settings::write(
            &crate::config::Config::path(),
            &crate::settings::Key::Global("assistant.account"),
            Some(toml_edit::value(name.clone())),
        );
        self.cfg.assistant.account = name;
        self.assistant.brain = None;
        let label = a
            .map(|i| self.cfg.accounts[i].display().to_string())
            .unwrap_or_else(|| "the account with the most left".into());
        self.note(format!("Now on {label}."));
        self.flash(format!("Assistant uses {label} from now on"));
    }

    pub fn reply_spoken(&self) -> bool {
        !self.cfg.voice.speaker_muted
            && ((self.assistant.turn_spoken
                && (!self.assistant.system_turn || self.voice_mode_now() != "off"))
                || self.cfg.assistant.speak_typed)
    }

    pub fn tts_on(&self) -> bool {
        self.voice.engine.as_ref().is_some_and(|v| v.tts) || self.cfg.voice.tts
    }

    pub fn speak_assistant(&mut self, text: &str) {
        if self.cfg.voice.speaker_muted {
            return;
        }
        self.assistant
            .timing
            .first_audio
            .get_or_insert_with(Instant::now);
        if let Some(v) = &self.voice.engine {
            if v.tts {
                v.say_queued(text);
                self.assistant.follow_up = true;
                return;
            }
        }

        if self.voice.preview.is_none() && self.cfg.voice.tts && !cfg!(test) {
            let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            self.voice.preview = Some(crate::voice::tts::Speaker::start(&self.cfg.voice, flag));
        }
        if let Some(p) = &self.voice.preview {
            p.enqueue(text);
        }
    }

    pub(crate) fn turn_tab_tag(&self) -> Option<(u64, String)> {
        if self.assistant.bound.is_some() {
            return None;
        }
        let [uid] = self.assistant.turn_tabs.as_slice() else {
            return None;
        };
        let (s, t) = self.find_tab(*uid)?;
        Some((*uid, self.panes[s].tabs[t].name()))
    }

    pub fn assistant_log_tool(
        &mut self,
        tool: &str,
        args: &serde_json::Value,
        v: &serde_json::Value,
    ) {
        if self.web_caller {
            return;
        }
        let status = if v.get("needs_confirmation").is_some() {
            "needs your yes".to_string()
        } else if v.get("_wait_uid").is_some() || v.get("_wait").is_some() {
            "opening".to_string()
        } else if v.get("ok") == Some(&serde_json::json!(true)) {
            "ok".to_string()
        } else {
            v.get("error")
                .and_then(|e| e.as_str())
                .unwrap_or("failed")
                .to_string()
        };

        if args.get("tab").is_some() || args.get("group").is_some() {
            if let Ok(ts) = self.tab_targets(args, true) {
                for (s, t) in ts {
                    let uid = self.panes[s].tabs[t].uid;
                    if !self.assistant.turn_tabs.contains(&uid) {
                        self.assistant.turn_tabs.push(uid);
                    }
                }
            }
        }
        self.assistant.log.push(Entry::new(
            Who::Tool,
            serde_json::json!({"tool": tool, "args": args, "status": status}).to_string(),
        ));
        self.trim_log();
        if let Some(c) = &self.assistant.conv {
            let r = v.to_string();
            let r: String = r.chars().take(800).collect();
            c.write(
                "tool",
                serde_json::json!({"name": tool, "args": args, "result": r}),
            );
        }
    }

    fn say_part(&mut self, t: &str) {
        if !self.assistant.muted
            && !self.assistant.ignored_turn
            && !self.assistant.turn_remote
            && self.reply_spoken()
            && !t.trim().is_empty()
        {
            self.assistant.spoken.push(t.trim().to_string());
            let n = self.assistant.spoken.len();
            if n > 20 {
                self.assistant.spoken.drain(..n - 20);
            }
            self.speak_assistant(t.trim());
        }
    }

    fn end_block(&mut self, tool_next: bool) {
        let b = std::mem::take(&mut self.assistant.block).trim().to_string();
        if tool_next {
            if !b.is_empty() {
                self.assistant.log.push(Entry::new(Who::Preamble, b));
            }
        } else if !b.is_empty() {
            self.assistant.held.push(b);
        }
        self.assistant.got_delta = false;
        self.refresh_current();
    }

    fn speak_reply(&mut self, reply: &str) -> String {
        let max = crate::app_talkback::TalkLevel::spoken_max(&self.cfg);

        let r = crate::md::reply(reply, max);
        if !r.narration.is_empty() {
            self.assistant
                .log
                .push(Entry::new(Who::Preamble, r.narration.join(" ")));
        }

        self.say_part(&r.say);
        if let Some(rest) = r.rest_say {
            self.assistant.unsaid = Some((Instant::now(), rest));
        }
        r.shown
    }

    fn say_more(&mut self, text: &str) -> bool {
        let Some((at, rest)) = self.assistant.unsaid.clone() else {
            return false;
        };
        if at.elapsed() > Duration::from_secs(180) {
            self.assistant.unsaid = None;
            return false;
        }
        let c = text
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace() || *c == '\'')
            .collect::<String>();
        let c = c.split_whitespace().collect::<Vec<_>>().join(" ");
        let more = [
            "more",
            "say more",
            "tell me more",
            "go on",
            "keep going",
            "continue",
            "the rest",
            "yes the rest",
            "read the rest",
            "say the rest",
            "details",
            "the details",
            "give me the details",
            "yes the details",
            "more please",
            "yes more",
        ];
        let yes = [
            "yes",
            "yeah",
            "yep",
            "sure",
            "yes please",
            "please",
            "ok",
            "okay",
        ];
        let offered_plainly = !self
            .assistant
            .log
            .iter()
            .rev()
            .find(|e| e.who == Who::Reply)
            .is_some_and(|e| {
                crate::assistant::spoken_part(
                    &e.text,
                    crate::app_talkback::TalkLevel::spoken_max(&self.cfg),
                )
                .0
                .contains('?')
            });

        let yes_ok = offered_plainly && self.pending_confirms.is_empty();
        if !(more.contains(&c.as_str()) || (yes_ok && yes.contains(&c.as_str()))) {
            return false;
        }
        self.assistant.unsaid = None;
        self.assistant
            .log
            .push(Entry::new(Who::User, text.to_string()));
        crate::log::info(&format!("assistant: said the rest ({} chars)", rest.len()));
        self.assistant.muted = false;
        self.say_part(&rest);
        self.assistant.follow_up = true;
        true
    }

    fn refresh_current(&mut self) {
        let mut parts: Vec<String> = self.assistant.held.clone();
        parts.extend(self.assistant.finals.iter().cloned());
        if !self.assistant.block.trim().is_empty() {
            parts.push(self.assistant.block.trim().to_string());
        }
        self.assistant.current = parts.join(" ");
    }

    pub fn assistant_barge_in(&mut self, speech_ms: u32, stop_ms: u32) {
        crate::log::info(&format!(
            "assistant: barge-in after {speech_ms} ms of speech; audio stopped in {stop_ms} ms"
        ));
        if let Some(p) = &self.voice.preview {
            p.stop();
        }
        self.voice.wake_until = Some(Instant::now() + Duration::from_secs(8));
        self.voice.action = Some("listening (you cut in)".into());
        self.assistant.muted = true;
        if self.assistant.busy && self.assistant.stale == 0 {
            if let Some(b) = self.assistant.brain.as_mut() {
                match b.interrupt() {
                    Ok(()) => crate::log::info("assistant: interrupt sent to the brain"),
                    Err(e) => crate::log::info(&format!("assistant: interrupt failed: {e}")),
                }
            }
            self.assistant.stale += 1;
            self.assistant.last_event = Some(Instant::now());
            self.assistant
                .log
                .push(Entry::new(Who::Note, "(cut off; listening)"));
        }
        self.assistant.cut_off = Some(Instant::now());
    }

    pub fn take_cut_off(&mut self) -> bool {
        self.assistant
            .cut_off
            .take()
            .is_some_and(|t| crate::clock::age(t) < CUT_OFF_FRESH)
    }

    pub fn on_brain(&mut self, ev: BrainEvent) {
        self.assistant.last_event = Some(Instant::now());
        match ev {
            BrainEvent::Control(id, r) => return self.on_remote_response(&id, r),
            BrainEvent::UserText(t) => return self.on_user_text(&t),
            BrainEvent::Bridge(s) => return self.on_bridge_state(&s),
            _ => {}
        }

        if self.assistant.stale > 0 && !matches!(ev, BrainEvent::Exited(_)) {
            if let BrainEvent::Done { text, .. } = &ev {
                self.assistant.stale -= 1;
                crate::log::info(&format!(
                    "assistant: cut off turn ended: {}",
                    text.chars().take(120).collect::<String>()
                ));
                if let Some(c) = &self.assistant.conv {
                    c.write(
                        "reply",
                        serde_json::json!({"text": text, "interrupted": true}),
                    );
                }
                if self.assistant.stale == 0 {
                    self.assistant.busy = std::mem::take(&mut self.assistant.queued_after_cut);
                    self.assistant.muted = false;
                }
            }
            return;
        }
        match ev {
            BrainEvent::Delta(t) => {
                self.assistant
                    .timing
                    .first_token
                    .get_or_insert_with(Instant::now);
                self.assistant.got_delta = true;
                self.assistant.block.push_str(&t);
                self.refresh_current();
            }
            BrainEvent::Text(t) => {
                if !self.assistant.got_delta {
                    self.assistant.block = t;
                }
                self.end_block(false);
            }
            BrainEvent::BlockStart(kind) => {
                if kind == "tool_use" && !self.assistant.block.trim().is_empty() {
                    self.end_block(true);
                }
            }
            BrainEvent::Tool(..) => {
                if !self.assistant.block.trim().is_empty() {
                    self.end_block(true);
                }

                for h in std::mem::take(&mut self.assistant.held) {
                    self.assistant.log.push(Entry::new(Who::Preamble, h));
                }
                self.assistant.tools_this_turn += 1;
                self.assistant
                    .timing
                    .first_tool
                    .get_or_insert_with(Instant::now);
            }
            BrainEvent::ToolResult(_) => {}
            BrainEvent::Done { text, cost, error } => {
                if error
                    && self.assistant.resumed.is_some()
                    && text.to_lowercase().contains("no conversation found")
                {
                    let was_busy = self.assistant.busy;
                    return self.resume_failed(&text, was_busy);
                }
                self.assistant.resumed = None;
                if !self.assistant.block.trim().is_empty() {
                    self.end_block(false);
                }

                for h in std::mem::take(&mut self.assistant.held) {
                    self.assistant.finals.push(h);
                }
                let reply = if self.assistant.finals.is_empty() {
                    text.trim().to_string()
                } else {
                    self.assistant.finals.join("\n")
                };
                self.assistant.finals.clear();
                self.assistant.current.clear();

                if error && self.self_switch_on_limit(&format!("{reply} {text}")) {
                    return;
                }

                if error && self.cfg.assistant.provider != "claude" {
                    let low = format!("{reply} {text}").to_lowercase();
                    if [
                        "401",
                        "403",
                        "unauthorized",
                        "not logged in",
                        "login",
                        "authentication",
                        "invalid_grant",
                        "revoked",
                    ]
                    .iter()
                    .any(|k| low.contains(k))
                    {
                        self.provider_refused(&if reply.is_empty() {
                            text.clone()
                        } else {
                            reply.clone()
                        });
                    }
                }
                let (reply, error) = if crate::assistant::token_cap_hit(&reply)
                    || (error && crate::assistant::token_cap_hit(&text))
                {
                    if self.retry_with_higher_cap() {
                        return;
                    }
                    (
                        "That answer came out longer than my reply limit allows, even after raising it. Try asking for a shorter part, or raise Longest reply in Settings > Assistant.".to_string(),
                        true,
                    )
                } else {
                    (reply, error)
                };
                if self.assistant.ignored_turn && self.assistant.system_turn {
                    crate::log::info("assistant: kept quiet about a turn of our own");
                } else if self.assistant.ignored_turn {
                    if let Some(u) = self
                        .assistant
                        .log
                        .iter_mut()
                        .rev()
                        .find(|e| e.who == Who::User)
                    {
                        u.who = Who::Preamble;
                        u.text = format!("(ignored) {}", u.text);
                    }
                    self.voice.ignored += 1;
                    self.voice.action = Some("(not for the assistant, ignored)".into());
                    crate::log::info(&format!("assistant: ignored: {}", self.assistant.last_user));
                } else if !reply.is_empty() {
                    let reply = self.speak_reply(&reply);

                    if self.assistant.system_turn && !self.tts_on() {
                        self.flash(format!(
                            "Assistant: {}",
                            crate::sessions::snippet(&crate::md::speech(&reply), 160)
                        ));
                    }
                    crate::log::info(&format!(
                        "assistant: reply: {}",
                        reply.chars().take(300).collect::<String>()
                    ));
                    self.voice.action = Some(format!(
                        "assistant: {}",
                        crate::sessions::snippet(&crate::md::speech(&reply), 80)
                    ));
                    let tab = if error { None } else { self.turn_tab_tag() };
                    self.assistant.log.push(
                        Entry::new(if error { Who::Note } else { Who::Reply }, reply.clone())
                            .tagged(tab),
                    );
                }
                self.assistant.busy = false;
                self.assistant.system_turn = false;
                self.assistant.turn_remote = false;
                self.assistant.asked_at = Some(Instant::now());
                self.assistant.last_cost = cost;
                let ep = self.cfg.assistant.endpoint_ms;
                let sum = self.assistant.timing.summary(ep);
                crate::log::info(&format!("assistant: timing: {sum}"));
                if let Some(c) = &self.assistant.conv {
                    let mut rec = serde_json::json!({"text": reply, "error": error, "cost_usd": cost, "timing": sum});
                    if let Some((uid, name)) = self
                        .assistant
                        .log
                        .last()
                        .and_then(|e| e.tab.clone())
                        .filter(|_| !error && !reply.is_empty())
                    {
                        rec["tab"] = serde_json::json!(uid);
                        rec["tab_name"] = serde_json::json!(name);
                    }
                    c.write("reply", rec);
                }
                self.assistant.last_timing = Some(sum);
                self.trim_log();
                if let Some(id) = self.assistant.resume_after.take() {
                    self.resume_conversation(&id);
                }
                if std::mem::take(&mut self.assistant.reset_after_turn) {
                    self.reset_assistant();
                }
                if let Some(a) = self.assistant.account_after.take() {
                    self.set_assistant_account(a);
                }
            }
            BrainEvent::Control(..) | BrainEvent::UserText(_) | BrainEvent::Bridge(_) => {}
            BrainEvent::Exited(tail) => {
                let was_busy = self.assistant.busy;
                let resume_failed = self.assistant.resumed.is_some();
                self.remote_lost("the assistant stopped");
                if self.assistant.brain.is_some() {
                    let why = tail
                        .lines()
                        .rev()
                        .find(|l| !l.trim().is_empty())
                        .unwrap_or("it stopped")
                        .to_string();
                    self.note(format!("The assistant stopped: {why}"));
                    crate::log::info(&format!("assistant: exited: {tail}"));
                }
                self.assistant.brain = None;
                self.assistant.busy = false;

                self.assistant.stale = 0;
                self.assistant.queued_after_cut = false;
                self.assistant.muted = false;
                if resume_failed {
                    let why = tail
                        .lines()
                        .rev()
                        .find(|l| !l.trim().is_empty())
                        .unwrap_or("it exited")
                        .to_string();
                    self.resume_failed(&why, was_busy);
                }
            }
        }
    }

    fn retry_with_higher_cap(&mut self) -> bool {
        let cur = self
            .assistant
            .token_cap
            .unwrap_or(0)
            .max(self.cfg.assistant.max_output_tokens.max(64));
        let new = (cur * 2).min(crate::assistant::MAX_OUTPUT_CAP);
        let Some((text, heard, system)) = self.assistant.last_turn.clone() else {
            return false;
        };
        if self.assistant.cap_retried || new <= cur {
            crate::log::info(&format!(
                "assistant: reply exceeded the {cur} token limit again; giving up"
            ));
            return false;
        }
        crate::log::info(&format!(
            "assistant: reply exceeded the {cur} token limit; retrying with {new}"
        ));
        self.assistant.token_cap = Some(new);
        self.assistant.brain = None;
        self.assistant.fresh_session = true;
        self.assistant.busy = false;
        self.assistant.log.push(Entry::new(
            Who::Preamble,
            format!("(that reply was too long for the {cur} token limit; trying again with {new})"),
        ));
        let n = self.assistant.log.len();
        self.start_turn(&text, heard.as_deref(), system.as_deref());

        if self.assistant.log.len() > n {
            self.assistant.log.remove(n);
        }
        self.assistant.cap_retried = true;
        true
    }

    pub fn reset_hung_turn(&mut self, why: &str) {
        crate::log::info(&format!("assistant: {why}"));
        self.assistant.brain = None;
        self.assistant.stale = 0;
        self.assistant.queued_after_cut = false;
        self.assistant.busy = false;
        self.assistant.muted = false;
        self.assistant.last_event = None;
        self.assistant.carry = None;
        if self
            .voice
            .action
            .as_deref()
            .is_some_and(|a| a.starts_with("asking"))
        {
            self.voice.action = None;
        }
        self.note(why.to_string());
        self.flash(format!("Assistant: {why}"));
    }

    pub fn assistant_deadlines(&mut self) {
        let Some(at) = self.assistant.last_event else {
            return;
        };
        let quiet = at.elapsed();
        if self.assistant.stale > 0 && quiet > Duration::from_secs(8) {
            self.reset_hung_turn(
                "the cut off request did not stop, so the assistant was restarted",
            );
        } else if self.assistant.busy
            && self.assistant.stale == 0
            && self.ctl_waits.is_empty()
            && quiet > Duration::from_secs(60)
        {
            self.reset_hung_turn(
                "the assistant did not answer in 60 s, so it was restarted; ask again",
            );
        }
    }

    pub fn prewarm_assistant(&mut self) {
        if !self.assistant_on() || !self.cfg.assistant.prewarm || cfg!(test) {
            return;
        }
        if self.assistant.brain.is_some()
            || self.assistant.bound.is_some()
            || self
                .assistant
                .warm_tried
                .is_some_and(|t| t.elapsed() < Duration::from_secs(60))
        {
            return;
        }
        self.assistant.warm_tried = Some(Instant::now());
        if self
            .assistant_account()
            .is_some_and(|a| self.accounts[a].login.logged_in())
        {
            if let Err(e) = self.ensure_brain() {
                crate::log::info(&format!("assistant: warm start failed: {e}"));
            }
        }
    }

    pub fn assistant_tick(&mut self) {
        self.assistant_deadlines();
        self.tab_conv_tick();
        self.follow_ups_tick();
        self.quiet_tick();
        self.crash_check();
        self.remote_tick();
        if self
            .assistant
            .memory_count
            .is_none_or(|(t, _)| t.elapsed() > Duration::from_secs(30))
        {
            let n = crate::assistant_memory::count(self.cfg.assistant.memory_days);
            self.assistant.memory_count = Some((Instant::now(), n));
        }
        if !self.assistant.purged {
            self.assistant.purged = true;
            if !cfg!(test) {
                let gone = crate::tab_history::purge(self.cfg.assistant.history_days);
                if gone > 0 {
                    crate::log::info(&format!(
                        "tab history: dropped {gone} record(s) older than {} days",
                        self.cfg.assistant.history_days
                    ));
                }
                let n = crate::assistant_history::purge(self.cfg.assistant.history_days);
                if n > 0 {
                    crate::log::info(&format!(
                        "assistant history: deleted {n} conversation(s) older than {} days",
                        self.cfg.assistant.history_days
                    ));
                }
            }
        }
        self.prewarm_assistant();
        if self.assistant.brain.is_some() {
            self.kick_index(false);
        }

        self.self_switch_tick();
    }

    pub fn toggle_assistant_panel(&mut self) {
        if self.assistant.show && self.assistant.win == crate::app_panelwin::PanelWin::Min {
            self.assistant.win = crate::app_panelwin::PanelWin::Normal;
            self.assistant.focused = true;
        } else if !self.assistant.show {
            self.assistant.show = true;
            self.assistant.focused = true;
        } else if !self.assistant.focused {
            self.assistant.focused = true;
        } else {
            self.assistant.show = false;
            self.assistant.focused = false;
            self.assistant.win = crate::app_panelwin::PanelWin::Normal;
        }
    }

    pub fn assistant_has_focus(&self) -> bool {
        self.assistant.show
            && self.assistant.focused
            && self.assistant.win != crate::app_panelwin::PanelWin::Min
    }

    pub fn on_assistant_key(&mut self, k: KeyEvent) -> bool {
        if self.assistant_has_focus()
            && self.assistant.history.is_none()
            && k.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(k.code, KeyCode::Char('v' | 'V'))
        {
            self.paste_clipboard_image(false);
            return true;
        }
        if !self.assistant_has_focus() {
            return false;
        }
        if self.assistant.history.is_some() {
            if k.modifiers.contains(KeyModifiers::CONTROL) {
                return false;
            }
            return self.on_history_key(k);
        }

        if k.modifiers.contains(KeyModifiers::CONTROL) {
            return self.input_ctrl_key(k);
        }
        if self.input_edit_key(k) {
            return true;
        }
        match k.code {
            KeyCode::Esc if self.panel_view() != crate::panel_views::PanelView::Conversation => {
                self.back_to_conversation()
            }

            KeyCode::Esc if self.brainstorm_on() => self.leave_brainstorm(),

            KeyCode::Esc if self.direct.on.is_some() && self.assistant.input.is_empty() => {
                self.end_direct("Esc in the panel", true)
            }
            KeyCode::Esc => self.assistant.focused = false,

            KeyCode::Enter
                if k.modifiers
                    .intersects(KeyModifiers::SHIFT | KeyModifiers::ALT)
                    || self.key_burst.unwrap_or_else(|| {
                        self.assistant
                            .last_key_at
                            .is_some_and(|t| t.elapsed() < Duration::from_millis(15))
                    }) =>
            {
                self.assistant.ed().insert("\n");
                self.assistant.last_key_at = Some(Instant::now());
            }
            KeyCode::Enter => self.send_assistant_input(),
            KeyCode::Tab => self.assistant.ed().insert("    "),
            KeyCode::Char(c) => {
                self.assistant.ed().insert(c.encode_utf8(&mut [0; 4]));
                self.assistant.last_key_at = Some(Instant::now());
                self.assistant.hist_pos = None;
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn input_history(&mut self, down: bool) {
        let n = self.assistant.input_hist.len();
        if !down {
            if n > 0 {
                let i = self
                    .assistant
                    .hist_pos
                    .map(|p| p.saturating_sub(1))
                    .unwrap_or(n - 1);
                self.assistant.hist_pos = Some(i);
                let t = self.assistant.input_hist[i].clone();
                self.assistant.set_input(t);
            }
            return;
        }
        match self.assistant.hist_pos {
            Some(p) if p + 1 < n => {
                self.assistant.hist_pos = Some(p + 1);
                let t = self.assistant.input_hist[p + 1].clone();
                self.assistant.set_input(t);
            }
            Some(_) => {
                self.assistant.hist_pos = None;
                self.assistant.set_input(String::new());
            }
            None => {}
        }
    }

    pub fn assistant_paste(&mut self, text: &str) {
        const PASTE_MAX: usize = 16_000;

        if text.trim().is_empty()
            && (self.paste_clipboard_image(!text.is_empty()) || text.is_empty())
        {
            return;
        }
        if self.paste_image_paths(text) {
            return;
        }
        let norm = text
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\t', "    ");
        let clean: String = norm
            .chars()
            .filter(|c| *c == '\n' || !c.is_control())
            .collect();

        let mut ed = self.assistant.ed();
        ed.delete_selection();
        let have = ed.text.chars().count();
        let room = PASTE_MAX.saturating_sub(have);
        let n = clean.chars().count();
        let take: String = clean.chars().take(room).collect();
        ed.insert(&take);
        drop(ed);
        self.assistant.hist_pos = None;
        if n > room {
            self.flash(format!(
                "Pasted the first {} KB of {} KB (the input holds {} KB)",
                room / 1000,
                n.div_ceil(1000),
                PASTE_MAX / 1000
            ));
        }
    }

    pub fn send_assistant_input(&mut self) {
        if self.brainstorm_on() {
            return self.finish_brainstorm(false, false);
        }
        let t = std::mem::take(&mut self.assistant.input);
        self.assistant.set_input(String::new());
        self.assistant.hist_pos = None;
        if t.trim().is_empty() {
            return;
        }
        if self.assistant.input_hist.last() != Some(&t) {
            self.assistant.input_hist.push(t.clone());
            if self.assistant.input_hist.len() > 50 {
                self.assistant.input_hist.remove(0);
            }
        }
        self.assistant.show_admin = false;
        self.assistant.next_images = self.take_input_images(&t);
        self.ask_assistant(&t);

        self.assistant.next_images.clear();
    }

    pub fn assistant_follow_up(&mut self, speaking: bool) {
        if self.assistant.follow_up && !speaking && !self.assistant.busy {
            self.assistant.follow_up = false;
            if self.voice.always_on {
                self.voice.wake_until =
                    Some(Instant::now() + Duration::from_secs(self.cfg.assistant.follow_up_s));
                self.voice.action = Some("listening for your reply".into());
            }
        }
    }
}
