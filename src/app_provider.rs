use serde_json::{json, Value};

use crate::app::App;
use crate::providers::{self, PROVIDERS};

impl App {
    pub fn conversation_carry(&self) -> Option<String> {
        use crate::app_assistant::Who;
        let last: Vec<String> = self
            .assistant
            .log
            .iter()
            .rev()
            .filter(|e| matches!(e.who, Who::User | Who::Reply))
            .take(8)
            .map(|e| {
                let who = if e.who == Who::User { "user" } else { "you" };
                format!("{who}: {}", e.text.chars().take(240).collect::<String>())
            })
            .collect();
        (!last.is_empty()).then(|| last.into_iter().rev().collect::<Vec<_>>().join(" / "))
    }

    pub fn switch_assistant(
        &mut self,
        provider: Option<&str>,
        account: Option<&Value>,
        model: Option<&str>,
    ) -> Result<String, String> {
        let cur = self.cfg.assistant.provider.clone();
        let p = match provider {
            Some(id) => {
                let id = id.trim().to_lowercase();
                PROVIDERS
                    .iter()
                    .find(|p| p.id == id || p.name.to_lowercase() == id)
                    .ok_or_else(|| {
                        format!(
                            "providers: {}",
                            PROVIDERS
                                .iter()
                                .map(|p| p.id)
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    })?
            }
            None => providers::by_id(&cur),
        };

        let eff_h = providers::effective_harness(p);
        let is_best_arg = |v: &Value| {
            v.as_str().is_some_and(|s| {
                let s = s.trim();
                s.eq_ignore_ascii_case("best") || s.eq_ignore_ascii_case("auto")
            })
        };

        if p.id == cur && model.is_none_or(|m| m.trim().is_empty()) {
            if let (Some(h), Some(a)) = (eff_h, account.filter(|a| !a.is_null())) {
                if is_best_arg(a) {
                    let _ = crate::settings::write(
                        &crate::config::Config::path(),
                        &crate::settings::Key::Global("assistant.account"),
                        Some(toml_edit::value("best")),
                    );
                    self.cfg.assistant.account = "best".into();
                    if !self.assistant.busy {
                        self.assistant.brain = None;
                    }
                    let chosen = self
                        .assistant_account_for(p)
                        .map(|i| self.cfg.accounts[i].display().to_string())
                        .unwrap_or_else(|| "the account with the most quota left".into());
                    return Ok(format!(
                        "Assistant set to automatic account selection ({chosen})."
                    ));
                }
                let i = self.account_arg(a)?;
                if self.cfg.accounts[i].harness() != h {
                    return Err(format!(
                        "{} is not a {} account",
                        self.cfg.accounts[i].display(),
                        p.name
                    ));
                }
                if self.brain_account() == Some(i) {
                    let name = self.cfg.accounts[i].name.clone();
                    let _ = crate::settings::write(
                        &crate::config::Config::path(),
                        &crate::settings::Key::Global("assistant.account"),
                        Some(toml_edit::value(name.clone())),
                    );
                    self.cfg.assistant.account = name;
                    return Ok(format!("Pinned to {}.", self.cfg.accounts[i].display()));
                }
                if self.assistant.busy {
                    self.assistant.account_after = Some(Some(i));
                    return Ok(format!(
                        "Moving to {} after this answer; our conversation continues there.",
                        self.cfg.accounts[i].display()
                    ));
                }
                return Ok(self.move_assistant(i, "You asked"));
            }
        }
        let write = |key: &'static str, v: &str| {
            let _ = crate::settings::write(
                &crate::config::Config::path(),
                &crate::settings::Key::Global(key),
                Some(toml_edit::value(v)),
            );
        };
        if p.id != cur {
            write("assistant.provider", p.id);
            self.cfg.assistant.provider = p.id.to_string();
            if account.is_none_or(Value::is_null)
                && !self.cfg.assistant.account.eq_ignore_ascii_case("best")
            {
                let old_want = self.cfg.assistant.account.trim();
                let fits_new = eff_h.is_some_and(|h| {
                    self.cfg
                        .accounts
                        .iter()
                        .any(|ac| (ac.name == old_want || ac.display() == old_want) && ac.harness() == h)
                });
                if !fits_new {
                    write("assistant.account", "best");
                    self.cfg.assistant.account = "best".into();
                }
            }
        }
        if let Some(a) = account.filter(|a| !a.is_null()) {
            if is_best_arg(a) {
                write("assistant.account", "best");
                self.cfg.assistant.account = "best".into();
            } else {
                let h = eff_h
                    .ok_or_else(|| format!("{} uses its own login, not an account", p.name))?;
                let i = self.account_arg(a)?;
                if self.cfg.accounts[i].harness() != h {
                    return Err(format!(
                        "{} is not a {} account",
                        self.cfg.accounts[i].display(),
                        p.name
                    ));
                }
                let name = self.cfg.accounts[i].name.clone();
                write("assistant.account", &name);
                self.cfg.assistant.account = name;
            }
        }
        if let Some(m) = model.filter(|m| !m.trim().is_empty()) {
            let m = p
                .models
                .iter()
                .find(|(id, label, _)| {
                    id.eq_ignore_ascii_case(m)
                        || label.to_lowercase().starts_with(&m.to_lowercase())
                })
                .map(|(id, _, _)| id.to_string())
                .unwrap_or_else(|| m.to_string());
            if p.id == "claude" {
                write("assistant.model", &m);
                self.cfg.assistant.model = m;
            } else {
                let mkey: &'static str = match p.id {
                    "grok" => "assistant.models.grok",
                    "antigravity" => "assistant.models.antigravity",
                    "cursor" => "assistant.models.cursor",
                    "codex" => "assistant.models.codex",
                    "opencode" => "assistant.models.opencode",
                    _ => "assistant.models.other",
                };
                let _ = crate::settings::write(
                    &crate::config::Config::path(),
                    &crate::settings::Key::Global(mkey),
                    Some(toml_edit::value(m.clone())),
                );
                self.cfg.assistant.models.insert(p.id.to_string(), m);
            }
        }
        self.config_mtime = crate::app::config_mtime();
        let had_remote = self.assistant.remote.clone();
        if had_remote.is_some() {
            self.remote_lost("the assistant switched");
        }

        if let Some(c) = self.conversation_carry() {
            self.assistant.carry = Some(c);
        }
        if !self.assistant.busy {
            self.assistant.brain = None;
        }
        self.assistant.account_after = None;
        let model = providers::model_for(p, &self.cfg.assistant);
        let picked_acct = self.assistant_account_for(p);
        let whom = if let Some(a) = picked_acct {
            self.cfg.accounts[a].display().to_string()
        } else if p.own_home.is_some() {
            format!("its own {} login", p.name)
        } else {
            "no logged in account".into()
        };
        crate::log::info(&format!(
            "assistant: switched to {} ({whom}, {model})",
            p.name
        ));
        let mut say = format!("Switched to {} ({whom}, {model}).", p.name);
        if had_remote.is_some() {
            say.push_str(if p.caps.remote_control && self.cfg.assistant.remote_control {
                " Remote Control ended with the switch; it is kept on, so it turns back on by itself (with a new link)."
            } else if p.caps.remote_control {
                " Remote Control ended with the switch; say turn on remote control to start it again."
            } else if self.cfg.assistant.remote_control {
                " Remote Control ended with the switch; Grok has none, so Keep Remote Control on rests until you switch back to Claude."
            } else {
                " Remote Control ended with the switch (it works only on Claude)."
            });
        }
        if picked_acct.is_none() {
            if let Some(home) = p.own_home {
                if !crate::harness::grok::logged_in(&home()) {
                    say.push_str(&format!(
                        " Its {} login is missing: say log in the assistant's {}.",
                        p.name, p.name
                    ));
                }
            }
        }
        Ok(say)
    }

    pub fn provider_state_line(&self) -> String {
        let p = providers::by_id(&self.cfg.assistant.provider);
        let model = providers::model_for(p, &self.cfg.assistant);
        let on = if let Some(a) = self.assistant_account_for(p) {
            format!("a{}{}", a + 1, self.self_left_words())
        } else if p.own_home.is_some() {
            if providers::grok::logged_in() {
                "its own login".to_string()
            } else {
                "its own login, NOT signed in (assistant_login)".to_string()
            }
        } else {
            "no logged in account".into()
        };
        format!(
            "you run on: {} ({on}, {model}); switch_assistant changes provider ({}), account or model\n",
            p.name,
            PROVIDERS.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")
        )
    }

    pub fn providers_json(&self) -> Value {
        json!(PROVIDERS
            .iter()
            .map(|p| {
                let mut accounts: Vec<Value> = match providers::effective_harness(p) {
                    Some(h) => (0..self.cfg.accounts.len())
                        .filter(|&a| self.cfg.accounts[a].harness() == h)
                        .map(|a| {
                            let tok = h == crate::harness::Harness::Claude
                                && crate::acct_tokens::env_for(&self.cfg.accounts[a].name).is_some();
                            json!({
                                "account": a + 1,
                                "name": self.cfg.accounts[a].name,
                                "label": self.cfg.accounts[a].display(),
                                "logged_in": self.accounts[a].login.logged_in() || tok,
                                "left_pct": self.accounts[a].effective_left().map(|l| l.round() as i64),
                            })
                        })
                        .collect(),
                    None => vec![],
                };
                if accounts.is_empty() && p.own_home.is_some() {
                    accounts.push(json!({
                        "label": format!("{}'s own login", p.name),
                        "logged_in": p.own_home.map(|h| crate::harness::grok::logged_in(&h())).unwrap_or(false),
                    }));
                }
                json!({
                    "provider": p.id,
                    "name": p.name,
                    "active": self.cfg.assistant.provider == p.id,
                    "models": p.models.iter().map(|(id, l, d)| json!({"id": id, "label": l, "about": d})).collect::<Vec<_>>(),
                    "model": providers::model_for(p, &self.cfg.assistant),
                    "accounts": accounts,
                    "persistent_process": p.caps.persistent,
                    "streams": p.caps.partial,
                    "efforts": p.caps.efforts,
                })
            })
            .collect::<Vec<_>>())
    }

    pub fn provider_refused(&mut self, why: &str) {
        let p = providers::by_id(&self.cfg.assistant.provider);
        if p.id == "claude" {
            return;
        }
        crate::log::info(&format!(
            "assistant: {} refused ({why}); back to Claude",
            p.name
        ));
        let _ = self.switch_assistant(Some("claude"), None, None);
        let msg = format!(
            "The assistant's {} login was refused ({}). Switched back to Claude; say log in the assistant's {} to try again.",
            p.name,
            crate::sessions::snippet(why, 80),
            p.name
        );
        self.assistant_note(msg.clone());
        self.flash(msg);
    }

    pub fn assistant_grok_login(&mut self) -> Result<String, String> {
        let home = providers::grok::home();
        std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
        let bin = crate::harness::Harness::Grok.bin(self.cfg.grok_bin.as_deref());
        self.admin_record("login started for the assistant's Grok");
        self.start_cmd_login(bin, vec!["login".into()], home, "the assistant's Grok");
        Ok("Starting the assistant's Grok login; sign in in your browser.".into())
    }
}

pub type Part = (String, u8);

pub fn reset_word(t: chrono::DateTime<chrono::Utc>) -> String {
    t.with_timezone(&chrono::Local)
        .format("%a %H:%M")
        .to_string()
}

pub fn bucket_parts(b: &[providers::Bucket]) -> Vec<Part> {
    let mut v: Vec<Part> = vec![];
    for (i, k) in b.iter().enumerate() {
        if i > 0 {
            v.push((" · ".into(), 0));
        }
        let tone = match (k.binding, k.left_pct < providers::LOW_PCT) {
            (true, true) => 2,
            (true, false) => 1,
            _ => 0,
        };
        v.push((providers::bucket_text(k), tone));
    }
    v
}

impl App {
    pub fn account_buckets(&self, a: usize) -> Option<Vec<providers::Bucket>> {
        let h = self.cfg.accounts.get(a)?.harness();
        let u = self.accounts.get(a)?.usage.as_ref()?;
        if h == crate::harness::Harness::Antigravity {
            return Some(providers::buckets_of(u, crate::antigravity::QUOTA_KEYS));
        }
        let p = providers::for_harness(h)?;
        Some((p.usage)(u))
    }

    pub fn own_buckets(&self, p: &providers::Provider) -> Option<Vec<providers::Bucket>> {
        let u = self.own_usage.get(p.id)?.as_ref().ok()?;
        Some((p.usage)(u))
    }

    pub fn assistant_buckets(&self) -> Option<Vec<providers::Bucket>> {
        let p = providers::by_id(&self.cfg.assistant.provider);
        if let Some(a) = self
            .assistant
            .brain
            .as_ref()
            .and_then(|b| b.account)
            .or_else(|| self.assistant_account_for(p))
        {
            return self.account_buckets(a);
        }
        p.own_home.and_then(|_| self.own_buckets(p))
    }

    pub fn account_unusable(&self, a: usize, p: &providers::Provider) -> Option<String> {
        let c = &self.cfg.accounts[a];
        if providers::effective_harness(p) != Some(c.harness()) {
            let h = c.harness().name();
            let mut n = h.chars();
            let name = n
                .next()
                .map(|f| f.to_uppercase().collect::<String>() + n.as_str())
                .unwrap_or_default();
            return Some(format!("{name} account"));
        }
        if !self.accounts[a].login.logged_in() {
            return Some("logged out".into());
        }
        let b = self.account_buckets(a)?;
        let k = providers::binding(&b)?;
        if k.left_pct < 2.0 {
            return Some(match k.resets_at {
                Some(t) => format!("out of usage until {}", reset_word(t)),
                None => "out of usage".into(),
            });
        }
        None
    }

    pub fn maybe_fetch_own_usage(&mut self) {
        let p = providers::by_id(&self.cfg.assistant.provider);
        let Some(home) = p.own_home else {
            return;
        };
        let every = std::time::Duration::from_secs(self.cfg.refresh_secs.max(60));
        if cfg!(test)
            || self.own_usage_at.is_some_and(|t| t.elapsed() < every)
            || !crate::harness::grok::logged_in(&home())
        {
            return;
        }
        self.own_usage_at = Some(std::time::Instant::now());
        let tx = self.tx.clone();
        let id = p.id;
        std::thread::spawn(move || {
            let r = crate::harness::grok::fetch_usage(&home()).map_err(|e| e.short());
            let _ = tx.send(crate::app::AppEvent::OwnUsage(id, Box::new(r)));
        });
    }
}
