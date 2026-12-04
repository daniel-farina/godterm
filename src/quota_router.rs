use std::collections::{HashMap, VecDeque};

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::app::App;
use crate::harness::Harness;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct QuotaForecast {
    pub left_pct: f64,
    pub burn_rate_pct_hr: f64,
    pub eta_minutes: Option<u64>,
    pub headroom_score: f64,
    pub status: &'static str,
}

/// Estimates burn rate (%/hr) from recent timestamped 5h quota samples (`left_pct` decreasing),
/// ignoring quota window resets where `left_pct` jumps upward by >= 5%.
pub fn estimate_burn_rate_pct_hr(hist: &VecDeque<(DateTime<Utc>, f64)>) -> f64 {
    if hist.len() < 2 {
        return 0.0;
    }
    // Walk backwards from the most recent sample, stopping at a quota reset or >2h window.
    let latest_ts = hist.back().unwrap().0;
    let mut seg_start = hist.len() - 1;
    for i in (0..hist.len() - 1).rev() {
        let (t0, v0) = hist[i];
        let (_t1, v1) = hist[i + 1];
        if (latest_ts - t0).num_seconds() > 7200 {
            break;
        }
        // If usage jumped UP significantly, a 5h window reset happened — start after the reset.
        if v1 - v0 >= 5.0 {
            break;
        }
        seg_start = i;
    }
    let (t_first, v_first) = hist[seg_start];
    let (t_last, v_last) = *hist.back().unwrap();
    let dt_secs = (t_last - t_first).num_seconds();
    if dt_secs < 60 {
        return 0.0;
    }
    let drop = (v_first - v_last).max(0.0);
    if drop <= 0.1 {
        return 0.0;
    }
    (drop / (dt_secs as f64 / 3600.0)).min(200.0)
}

pub fn forecast_account(
    left_pct: Option<f64>,
    hist: &VecDeque<(DateTime<Utc>, f64)>,
    active_tabs: usize,
) -> QuotaForecast {
    let left = left_pct.unwrap_or(50.0).clamp(0.0, 100.0);
    let burn = estimate_burn_rate_pct_hr(hist);
    let eta_minutes = if left <= 0.5 {
        Some(0)
    } else if burn >= 1.0 {
        let mins = ((left / burn) * 60.0).round() as u64;
        Some(mins.min(600))
    } else {
        None
    };
    // Score combines remaining quota, penalizes high burn rate (projected 30m drain) and active tab concurrency.
    let projected_30m_drain = (burn * 0.5).min(left);
    let load_penalty = (active_tabs as f64 * 2.5).min(15.0);
    let headroom_score = (left - projected_30m_drain * 0.65 - load_penalty).clamp(0.0, 100.0);
    let status = if left < 2.0 {
        "exhausted"
    } else if left < 15.0 || eta_minutes.is_some_and(|m| m <= 25) {
        "low"
    } else if burn >= 20.0 || eta_minutes.is_some_and(|m| m <= 60) {
        "burning_fast"
    } else {
        "healthy"
    };
    QuotaForecast {
        left_pct: (left * 10.0).round() / 10.0,
        burn_rate_pct_hr: (burn * 10.0).round() / 10.0,
        eta_minutes,
        headroom_score: (headroom_score * 10.0).round() / 10.0,
        status,
    }
}

impl App {
    pub fn account_forecast(&self, account: usize) -> QuotaForecast {
        let active_tabs = self
            .panes
            .iter()
            .filter(|p| p.account == Some(account))
            .map(|p| p.tabs.len())
            .sum();
        let left = self
            .accounts
            .get(account)
            .and_then(|st| st.effective_left().or_else(|| st.five_hour_left()));
        let hist = self.accounts.get(account).map(|st| &st.usage_hist);
        match hist {
            Some(h) => forecast_account(left, h, active_tabs),
            None => forecast_account(left, &VecDeque::new(), active_tabs),
        }
    }

    /// Returns a map of `Harness -> best account index` among currently available accounts.
    pub fn recommended_accounts_by_harness(&self) -> HashMap<Harness, usize> {
        let mut best: HashMap<Harness, (usize, f64)> = HashMap::new();
        for (a, cfg) in self.cfg.accounts.iter().enumerate() {
            let st = &self.accounts[a];
            let available = st.login.can_start()
                && !matches!(st.usage_err, Some(crate::usage::UsageError::Unauthorized))
                && st.effective_left().is_none_or(|e| e >= 2.0);
            if !available {
                continue;
            }
            let fc = self.account_forecast(a);
            let h = cfg.harness();
            if best
                .get(&h)
                .map_or(true, |&(_, bscore)| fc.headroom_score > bscore)
            {
                best.insert(h, (a, fc.headroom_score));
            }
        }
        best.into_iter().map(|(h, (a, _))| (h, a)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    #[test]
    fn estimates_steady_burn_rate_and_eta() {
        let now = Utc::now();
        let mut hist = VecDeque::new();
        // Dropped 20% over 30 minutes => 40%/hr; at 40% left => ~60 min ETA.
        hist.push_back((now - Duration::minutes(30), 60.0));
        hist.push_back((now - Duration::minutes(15), 50.0));
        hist.push_back((now, 40.0));

        let fc = forecast_account(Some(40.0), &hist, 1);
        assert!((fc.burn_rate_pct_hr - 40.0).abs() < 0.5, "{fc:?}");
        assert_eq!(fc.eta_minutes, Some(60));
        assert_eq!(fc.status, "burning_fast");
    }

    #[test]
    fn ignores_quota_window_reset_jump() {
        let now = Utc::now();
        let mut hist = VecDeque::new();
        hist.push_back((now - Duration::minutes(40), 12.0));
        // Window reset up to 100%
        hist.push_back((now - Duration::minutes(20), 100.0));
        hist.push_back((now, 95.0));

        let burn = estimate_burn_rate_pct_hr(&hist);
        // Only the post-reset segment (5% over 20m = 15%/hr) should count.
        assert!((burn - 15.0).abs() < 0.5, "burn={burn}");
    }

    #[test]
    fn calm_account_scores_higher_headroom_than_fast_draining_account() {
        let now = Utc::now();
        let mut calm = VecDeque::new();
        calm.push_back((now - Duration::minutes(30), 70.0));
        calm.push_back((now, 70.0));

        let mut hot = VecDeque::new();
        hot.push_back((now - Duration::minutes(30), 99.0));
        hot.push_back((now, 75.0)); // 48%/hr burn

        let fc_calm = forecast_account(Some(70.0), &calm, 1);
        let fc_hot = forecast_account(Some(75.0), &hot, 4);
        assert!(
            fc_calm.headroom_score > fc_hot.headroom_score,
            "calm={fc_calm:?} hot={fc_hot:?}"
        );
    }
}
