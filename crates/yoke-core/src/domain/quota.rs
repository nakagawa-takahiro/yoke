//! アカウント利用枠のstale判定と閾値通知（同じwindowで各閾値1回）。

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

pub const DEFAULT_THRESHOLDS: &[u8] = &[80, 95];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaSnapshot {
    pub account_id: String,
    pub window_id: String,
    pub used_percentage: Option<f64>,
    pub window_duration_mins: Option<i64>,
    pub resets_at: Option<DateTime<Utc>>,
    pub observed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuotaFreshness {
    Fresh,
    /// 取得から時間が経った、またはreset時刻を過ぎた値。閾値判定に使わない。
    Stale,
}

pub fn freshness(s: &QuotaSnapshot, now: DateTime<Utc>, max_age: Duration) -> QuotaFreshness {
    if now - s.observed_at > max_age {
        return QuotaFreshness::Stale;
    }
    if let Some(r) = s.resets_at
        && r <= now
    {
        return QuotaFreshness::Stale;
    }
    QuotaFreshness::Fresh
}

/// 通知済み状態。window_keyが変わったら（reset/新window）通知状態をリセットする。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThresholdState {
    pub window_key: String,
    pub notified: Vec<u8>,
}

pub fn window_key(s: &QuotaSnapshot) -> String {
    match s.resets_at {
        // reset時刻は数秒揺れることがあるため分単位に丸める
        Some(r) => format!("{}@{}", s.window_id, r.timestamp() / 60),
        None => format!("{}@unknown", s.window_id),
    }
}

/// 新たに通知すべき閾値と更新後の状態を返す。
pub fn thresholds_to_notify(
    prev: Option<&ThresholdState>,
    s: &QuotaSnapshot,
    now: DateTime<Utc>,
    max_age: Duration,
    thresholds: &[u8],
) -> (Vec<u8>, ThresholdState) {
    let key = window_key(s);
    let mut state = match prev {
        Some(p) if p.window_key == key => p.clone(),
        _ => ThresholdState {
            window_key: key,
            notified: vec![],
        },
    };
    if freshness(s, now, max_age) == QuotaFreshness::Stale {
        return (vec![], state);
    }
    let Some(used) = s.used_percentage else {
        return (vec![], state);
    };
    let mut out = vec![];
    for t in thresholds {
        if used >= *t as f64 && !state.notified.contains(t) {
            state.notified.push(*t);
            out.push(*t);
        }
    }
    // 複数閾値を同時に超えたら最も高いものだけ通知する
    if out.len() > 1 {
        out = vec![*out.iter().max().unwrap()];
    }
    (out, state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn snap(used: f64, reset_min: i64, observed_min: i64) -> QuotaSnapshot {
        let base = Utc.with_ymd_and_hms(2026, 11, 25, 0, 0, 0).unwrap();
        QuotaSnapshot {
            account_id: "a".into(),
            window_id: "five_hour".into(),
            used_percentage: Some(used),
            window_duration_mins: Some(300),
            resets_at: Some(base + Duration::minutes(reset_min)),
            observed_at: base + Duration::minutes(observed_min),
        }
    }
    fn now(min: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 25, 0, 0, 0).unwrap() + Duration::minutes(min)
    }

    #[test]
    fn notifies_each_threshold_once_per_window() {
        let age = Duration::minutes(15);
        let (n, st) =
            thresholds_to_notify(None, &snap(81.0, 300, 0), now(1), age, DEFAULT_THRESHOLDS);
        assert_eq!(n, vec![80]);
        let (n, st) = thresholds_to_notify(
            Some(&st),
            &snap(85.0, 300, 2),
            now(3),
            age,
            DEFAULT_THRESHOLDS,
        );
        assert!(n.is_empty());
        let (n, st) = thresholds_to_notify(
            Some(&st),
            &snap(96.0, 300, 4),
            now(5),
            age,
            DEFAULT_THRESHOLDS,
        );
        assert_eq!(n, vec![95]);
        // 新しいwindow
        let (n, _) = thresholds_to_notify(
            Some(&st),
            &snap(82.0, 600, 310),
            now(311),
            age,
            DEFAULT_THRESHOLDS,
        );
        assert_eq!(n, vec![80]);
    }

    #[test]
    fn stale_values_do_not_trigger() {
        let age = Duration::minutes(15);
        let (n, _) =
            thresholds_to_notify(None, &snap(99.0, 300, 0), now(60), age, DEFAULT_THRESHOLDS);
        assert!(n.is_empty());
        assert_eq!(
            freshness(&snap(10.0, 30, 0), now(31), age),
            QuotaFreshness::Stale
        );
        assert_eq!(
            freshness(&snap(10.0, 300, 0), now(5), age),
            QuotaFreshness::Fresh
        );
    }

    #[test]
    fn jump_over_both_thresholds_notifies_highest_once() {
        let (n, st) = thresholds_to_notify(
            None,
            &snap(97.0, 300, 0),
            now(1),
            Duration::minutes(15),
            DEFAULT_THRESHOLDS,
        );
        assert_eq!(n, vec![95]);
        assert!(st.notified.contains(&80));
    }
}
