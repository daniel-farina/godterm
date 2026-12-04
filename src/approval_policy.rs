use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RiskLevel {
    Safe,
    Caution,
    Risky,
}

impl RiskLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            RiskLevel::Safe => "safe",
            RiskLevel::Caution => "caution",
            RiskLevel::Risky => "risky",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ProjectPolicy {
    /// Canonical or tilde-prefixed folder path, or "*" for global fallback.
    pub path_prefix: String,
    /// When true, prompts classified as Safe are automatically approved for matching tabs.
    pub auto_approve_safe: bool,
    /// Additional case-insensitive substrings treated as Safe (unless matched by a deny/risky rule).
    pub allow_patterns: Vec<String>,
    /// Additional case-insensitive substrings always escalated to Risky (beats allow_patterns).
    pub deny_patterns: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ApprovalPolicies {
    pub projects: Vec<ProjectPolicy>,
}

const BUILTIN_RISKY: &[(&str, &str)] = &[
    ("rm -rf", "destructive recursive delete"),
    ("rm -fr", "destructive recursive delete"),
    ("git push", "pushes commits to remote"),
    ("--force", "force flag on command"),
    ("reset --hard", "discards uncommitted git changes"),
    ("clean -fd", "deletes untracked files"),
    ("drop table", "drops database table"),
    ("drop database", "drops database"),
    ("truncate ", "truncates database table"),
    ("sudo ", "elevated privileges"),
    ("chmod 777", "world-writable permissions"),
    ("curl | sh", "pipes remote script to shell"),
    ("curl|sh", "pipes remote script to shell"),
    ("wget | sh", "pipes remote script to shell"),
    ("deploy", "deployment operation"),
    ("production", "targets production"),
    ("publish", "publishes package or release"),
    ("kill -9", "force-kills process"),
    ("pkill", "kills processes"),
    ("shutdown", "system shutdown"),
    ("reboot", "system reboot"),
    ("remote_control", "enables remote control"),
    ("privacy off", "turns privacy mode off"),
    ("logout", "logs out account"),
    ("delete", "deletes resource"),
];

const BUILTIN_SAFE: &[(&str, &str)] = &[
    ("cargo test", "read-only test run"),
    ("cargo check", "compiler check"),
    ("cargo clippy", "linter check"),
    ("npm test", "test run"),
    ("pnpm test", "test run"),
    ("yarn test", "test run"),
    ("pytest", "test run"),
    ("vitest", "test run"),
    ("jest", "test run"),
    ("go test", "test run"),
    ("git status", "read-only git status"),
    ("git diff", "read-only git diff"),
    ("git log", "read-only git log"),
    ("git branch", "read-only git branch"),
    ("node --check", "JS syntax check"),
    ("tsc --noemit", "TypeScript type check"),
    ("eslint", "linter check"),
    ("ruff", "linter check"),
    ("rg ", "read-only search"),
    ("grep ", "read-only search"),
    ("ls ", "directory listing"),
    ("cat ", "read file"),
    ("head ", "read file"),
    ("tail ", "read file"),
    ("read file", "read file"),
    ("read_file", "read file"),
    ("list dir", "directory listing"),
];

fn normalize_prefix(p: &str) -> String {
    let trimmed = p.trim().trim_end_matches('/');
    if trimmed == "*" || trimmed.is_empty() {
        return "*".into();
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return crate::config::home_dir()
            .join(rest)
            .to_string_lossy()
            .trim_end_matches('/')
            .to_string();
    }
    trimmed.to_string()
}

impl ApprovalPolicies {
    pub fn file_path() -> PathBuf {
        crate::config::app_home().join("approval-policies.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::file_path())
    }

    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    #[allow(dead_code)]
    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&Self::file_path())
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        crate::config::write_private(path, body)
    }

    /// Picks the most specific policy whose `path_prefix` matches `cwd` (longest prefix wins, `*` fallback).
    pub fn policy_for(&self, cwd: Option<&Path>) -> Option<&ProjectPolicy> {
        let cwd_str = cwd.map(|p| p.to_string_lossy().trim_end_matches('/').to_string());
        let mut best: Option<(usize, &ProjectPolicy)> = None;
        for pol in &self.projects {
            let norm = normalize_prefix(&pol.path_prefix);
            let matched_len = if norm == "*" {
                Some(0)
            } else if let Some(ref c) = cwd_str {
                if c == &norm || c.starts_with(&format!("{norm}/")) {
                    Some(norm.len())
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(len) = matched_len {
                if best.map_or(true, |(blen, _)| len >= blen) {
                    best = Some((len, pol));
                }
            }
        }
        best.map(|(_, p)| p)
    }

    pub fn classify(&self, cwd: Option<&Path>, text: &str) -> (RiskLevel, String) {
        let lower = text.to_lowercase();
        let pol = self.policy_for(cwd);

        // 1. Custom deny patterns ALWAYS win.
        if let Some(p) = pol {
            for pat in &p.deny_patterns {
                let needle = pat.trim().to_lowercase();
                if !needle.is_empty() && lower.contains(&needle) {
                    return (RiskLevel::Risky, format!("blocked by project rule: {pat}"));
                }
            }
        }

        // 2. Built-in risky patterns ALWAYS beat allow rules.
        for (needle, reason) in BUILTIN_RISKY {
            if lower.contains(needle) {
                return (RiskLevel::Risky, (*reason).into());
            }
        }

        // 3. Custom project allow patterns.
        if let Some(p) = pol {
            for pat in &p.allow_patterns {
                let needle = pat.trim().to_lowercase();
                if !needle.is_empty() && lower.contains(&needle) {
                    return (RiskLevel::Safe, format!("allowed by project rule: {pat}"));
                }
            }
        }

        // 4. Built-in safe read-only / test / lint patterns.
        for (needle, reason) in BUILTIN_SAFE {
            if lower.contains(needle) {
                return (RiskLevel::Safe, (*reason).into());
            }
        }

        (RiskLevel::Caution, "standard action".into())
    }

    pub fn should_auto_approve(
        &self,
        cwd: Option<&Path>,
        text: &str,
        global_auto_safe: bool,
    ) -> bool {
        let (level, _) = self.classify(cwd, text);
        if level != RiskLevel::Safe {
            return false;
        }
        if let Some(pol) = self.policy_for(cwd) {
            return pol.auto_approve_safe || global_auto_safe;
        }
        global_auto_safe
    }
}

impl crate::app::App {
    pub fn auto_approve_safe_tick(&mut self) {
        let mut waiting = Vec::new();
        for (s, t) in self.all_tabs() {
            let tab = &self.panes[s].tabs[t];
            if tab.activity == crate::pane::Activity::Permission {
                let q = self
                    .request_of(s, t)
                    .map(|r| {
                        if r.question.is_empty() {
                            r.summary()
                        } else {
                            format!("{} ({})", r.summary(), r.question)
                        }
                    })
                    .unwrap_or_default();
                if !q.is_empty() {
                    waiting.push((s, t, tab.uid, tab.cwd.clone(), tab.name(), q));
                }
            }
        }
        if waiting.is_empty() {
            return;
        }
        let policies = ApprovalPolicies::load();
        let global_safe = self.cfg.tabs.auto_approve_safe;
        if !global_safe && !policies.projects.iter().any(|p| p.auto_approve_safe) {
            return;
        }
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};
        use std::time::{Duration, Instant};
        static RECENT: OnceLock<Mutex<HashMap<u64, (String, Instant)>>> = OnceLock::new();
        let mut map = RECENT
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        for (s, t, uid, cwd, name, q) in waiting {
            if !policies.should_auto_approve(Some(&cwd), &q, global_safe) {
                continue;
            }
            if let Some((prev_q, at)) = map.get(&uid) {
                if prev_q == &q && at.elapsed() < Duration::from_secs(15) {
                    continue;
                }
            }
            map.insert(uid, (q.clone(), Instant::now()));
            let _ = self.answer_tab(s, t, crate::prompt::Choice::Approve);
            crate::log::info(&format!(
                "approval_policy: auto-approved safe prompt on t{uid} ({name}): {q}"
            ));
            self.flash(format!("Auto-approved safe prompt in {name}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_builtin_risky_safe_and_caution() {
        let pols = ApprovalPolicies::default();
        assert_eq!(
            pols.classify(None, "Run `cargo test --lib`").0,
            RiskLevel::Safe
        );
        assert_eq!(pols.classify(None, "Run `git status`").0, RiskLevel::Safe);
        assert_eq!(
            pols.classify(None, "Run `rm -rf ./dist`").0,
            RiskLevel::Risky
        );
        assert_eq!(
            pols.classify(None, "Run `git push --force origin main`").0,
            RiskLevel::Risky
        );
        assert_eq!(
            pols.classify(None, "Edit src/main.rs").0,
            RiskLevel::Caution
        );
    }

    #[test]
    fn deny_beats_allow_and_builtin_risky_cannot_be_overridden() {
        let pols = ApprovalPolicies {
            projects: vec![ProjectPolicy {
                path_prefix: "/work/app".into(),
                auto_approve_safe: true,
                allow_patterns: vec!["make build".into(), "git push".into()],
                deny_patterns: vec!["make build prod".into()],
            }],
        };
        let cwd = Some(Path::new("/work/app/sub"));
        assert_eq!(pols.classify(cwd, "Run `make build`").0, RiskLevel::Safe);
        assert_eq!(
            pols.classify(cwd, "Run `make build prod`").0,
            RiskLevel::Risky
        );
        assert_eq!(
            pols.classify(cwd, "Run `git push origin main`").0,
            RiskLevel::Risky
        );
    }

    #[test]
    fn longest_matching_project_prefix_wins_and_roundtrips() {
        let pols = ApprovalPolicies {
            projects: vec![
                ProjectPolicy {
                    path_prefix: "*".into(),
                    auto_approve_safe: false,
                    allow_patterns: vec![],
                    deny_patterns: vec![],
                },
                ProjectPolicy {
                    path_prefix: "/work/safe-repo".into(),
                    auto_approve_safe: true,
                    allow_patterns: vec!["just check".into()],
                    deny_patterns: vec![],
                },
            ],
        };
        assert!(pols.should_auto_approve(
            Some(Path::new("/work/safe-repo/api")),
            "Run `just check`",
            false
        ));
        assert!(!pols.should_auto_approve(
            Some(Path::new("/work/other")),
            "Run `cargo test`",
            false
        ));
        assert!(pols.should_auto_approve(Some(Path::new("/work/other")), "Run `cargo test`", true));
        assert!(!pols.should_auto_approve(
            Some(Path::new("/work/safe-repo")),
            "Run `rm -rf /tmp/x`",
            true
        ));

        let tmp = std::env::temp_dir().join(format!("gt-pol-{}.json", std::process::id()));
        pols.save_to(&tmp).unwrap();
        let loaded = ApprovalPolicies::load_from(&tmp);
        assert_eq!(loaded, pols);
        let _ = std::fs::remove_file(&tmp);
    }
}
