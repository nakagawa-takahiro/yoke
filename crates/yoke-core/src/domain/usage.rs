//! Usageカウンタ系列の集計規則（docs/04, docs/06）。純粋関数のみ。
//!
//! - counter_delta: dedup後にそのまま加算。
//! - counter_cumulative: 同じ系列・epoch内で前回値との差分のみ加算。古い観測は無視、減少は不連続として保留。
//! - bucket_snapshot: 期間キーの最新値で置換。受信ごとに足さない。

use super::types::{Coverage, Metric, UsageMode};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use yoke_i18n::tr;

/// 系列の識別子。scope・metric・model・source・epoch・native dimensionsを含める。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SeriesKey {
    pub scope_kind: String,
    pub scope_id: String,
    pub metric: String,
    pub model: Option<String>,
    pub source_key: String,
    pub epoch: String,
    pub dimensions: BTreeMap<String, String>,
}

impl SeriesKey {
    pub fn canonical(&self) -> String {
        let dims = serde_json::to_string(&self.dimensions).unwrap_or_default();
        [
            self.scope_kind.as_str(),
            self.scope_id.as_str(),
            self.metric.as_str(),
            self.model.as_deref().unwrap_or("\u{0}"),
            self.source_key.as_str(),
            self.epoch.as_str(),
            dims.as_str(),
        ]
        .join("\u{1f}")
    }
}

/// 系列の現在状態（usage_seriesの行に対応）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeriesState {
    pub last_sequence: Option<i64>,
    pub last_observed_at: Option<DateTime<Utc>>,
    pub last_cumulative: Option<f64>,
    pub total: f64,
    /// 同一epoch内で値が減少したときの保留値。リセットと断定しない。
    pub held_discontinuity: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UsageDecision {
    /// 合計と日別投影へ加算する差分。
    Apply { delta: f64 },
    /// 部分計測の初回値。基準値として記録し加算しない（接続後のみ集計）。
    Baseline { value: f64 },
    /// 順不同で届いた古い観測。値を変えない。
    IgnoreStale,
    /// 同一epoch内の減少。不連続として保留し加算しない。
    HoldDiscontinuity { value: f64 },
    /// bucketの置換。previousがあればその値を置き換える（加算しない）。
    ReplaceBucket { previous: Option<f64>, value: f64 },
    /// 既存bucketより古いsnapshot。
    IgnoreOlderBucket,
}

/// 観測の順序。sequenceが両方あれば比較、なければ観測時刻で比較する。
fn is_newer(state: &SeriesState, sequence: Option<i64>, observed_at: DateTime<Utc>) -> bool {
    match (state.last_sequence, sequence) {
        (Some(last), Some(seq)) => seq > last,
        _ => match state.last_observed_at {
            Some(last) => observed_at > last,
            None => true,
        },
    }
}

pub struct Observation {
    pub mode: UsageMode,
    pub value: f64,
    pub sequence: Option<i64>,
    pub observed_at: DateTime<Utc>,
    pub coverage: Coverage,
    /// bucket_snapshotの場合、同じ期間キーの既存値と観測時刻。
    pub existing_bucket: Option<(f64, DateTime<Utc>)>,
}

impl Observation {
    pub fn new(
        mode: UsageMode,
        value: f64,
        sequence: Option<i64>,
        observed_at: DateTime<Utc>,
        coverage: Coverage,
    ) -> Self {
        Self {
            mode,
            value,
            sequence,
            observed_at,
            coverage,
            existing_bucket: None,
        }
    }
}

/// 再送除外（source_key, dedup_key）を通過した観測に対する判定。
pub fn decide(state: &SeriesState, obs: &Observation) -> UsageDecision {
    match obs.mode {
        UsageMode::CounterDelta => UsageDecision::Apply { delta: obs.value },
        UsageMode::CounterCumulative => {
            match state.last_cumulative {
                None => {
                    // 初回値。run開始から完全に計測している系列だけ値を取り込む。
                    if state.last_sequence.is_none() && state.last_observed_at.is_none() {
                        match obs.coverage {
                            Coverage::CompleteForRun => UsageDecision::Apply { delta: obs.value },
                            _ => UsageDecision::Baseline { value: obs.value },
                        }
                    } else {
                        UsageDecision::Baseline { value: obs.value }
                    }
                }
                Some(last) => {
                    if !is_newer(state, obs.sequence, obs.observed_at) {
                        return UsageDecision::IgnoreStale;
                    }
                    if obs.value >= last {
                        UsageDecision::Apply {
                            delta: obs.value - last,
                        }
                    } else {
                        UsageDecision::HoldDiscontinuity { value: obs.value }
                    }
                }
            }
        }
        UsageMode::BucketSnapshot => match obs.existing_bucket {
            Some((_, prev_at)) if obs.observed_at < prev_at => UsageDecision::IgnoreOlderBucket,
            Some((prev, _)) => UsageDecision::ReplaceBucket {
                previous: Some(prev),
                value: obs.value,
            },
            None => UsageDecision::ReplaceBucket {
                previous: None,
                value: obs.value,
            },
        },
    }
}

/// 判定を系列状態へ適用する。
pub fn apply(state: &mut SeriesState, obs: &Observation, decision: &UsageDecision) {
    match decision {
        UsageDecision::Apply { delta } => {
            state.total += delta;
            if obs.mode == UsageMode::CounterCumulative {
                state.last_cumulative = Some(obs.value);
                state.held_discontinuity = None;
            }
            bump(state, obs);
        }
        UsageDecision::Baseline { value } => {
            state.last_cumulative = Some(*value);
            bump(state, obs);
        }
        UsageDecision::HoldDiscontinuity { value } => {
            // 前回値を維持し、保留値と順序だけ更新する。
            state.held_discontinuity = Some(*value);
            bump(state, obs);
        }
        UsageDecision::ReplaceBucket { .. } => bump(state, obs),
        UsageDecision::IgnoreStale | UsageDecision::IgnoreOlderBucket => {}
    }
}

fn bump(state: &mut SeriesState, obs: &Observation) {
    if let Some(seq) = obs.sequence {
        state.last_sequence = Some(state.last_sequence.map_or(seq, |l| l.max(seq)));
    }
    state.last_observed_at = Some(
        state
            .last_observed_at
            .map_or(obs.observed_at, |l| l.max(obs.observed_at)),
    );
}

/// 同じ範囲で観測されたカテゴリ別トークン（未観測はNone）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenCategories {
    pub total: Option<f64>,
    pub input_total: Option<f64>,
    pub input_uncached: Option<f64>,
    pub output_total: Option<f64>,
    pub cache_read: Option<f64>,
    pub cache_write: Option<f64>,
    pub reasoning: Option<f64>,
}

impl TokenCategories {
    pub fn add(&mut self, metric: Metric, value: f64) {
        let slot = match metric {
            Metric::TokensTotal => &mut self.total,
            Metric::TokensInputTotal => &mut self.input_total,
            Metric::TokensInputUncached => &mut self.input_uncached,
            Metric::TokensOutputTotal => &mut self.output_total,
            Metric::TokensCacheRead => &mut self.cache_read,
            Metric::TokensCacheWrite => &mut self.cache_write,
            Metric::TokensReasoning => &mut self.reasoning,
            Metric::CostEstimatedUsd => return,
        };
        *slot = Some(slot.unwrap_or(0.0) + value);
    }

    /// 観測した値だけを足す（両方とも未観測ならNoneのまま）
    fn merge(&mut self, o: &TokenCategories) {
        let add = |a: &mut Option<f64>, b: Option<f64>| {
            if let Some(v) = b {
                *a = Some(a.unwrap_or(0.0) + v);
            }
        };
        add(&mut self.total, o.total);
        add(&mut self.input_total, o.input_total);
        add(&mut self.input_uncached, o.input_uncached);
        add(&mut self.output_total, o.output_total);
        add(&mut self.cache_read, o.cache_read);
        add(&mut self.cache_write, o.cache_write);
        add(&mut self.reasoning, o.reasoning);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DerivedTokens {
    pub input_total: Option<f64>,
    pub input_total_derived: bool,
    pub output_total: Option<f64>,
    pub total: Option<f64>,
    pub total_derived: bool,
    /// カテゴリが欠けて総数を出せない場合true（部分計測）。
    pub partial: bool,
    pub notes: Vec<String>,
}

/// 入力全体・総数を、意味を保ったまま導出する。
/// cache_read/cache_write/reasoningは内訳であり、無条件に総数へ足さない。
pub fn derive_totals(c: &TokenCategories) -> DerivedTokens {
    let mut notes = vec![];
    let (input_total, input_derived) =
        match (c.input_total, c.input_uncached, c.cache_read, c.cache_write) {
            (Some(v), _, _, _) => (Some(v), false),
            (None, Some(u), Some(r), Some(w)) => (Some(u + r + w), true),
            (None, Some(_), _, _) => {
                notes.push(
                    tr!(
                        "キャッシュ読取/書込のいずれかが未観測のため入力全体を導出できません",
                        "Total input can't be derived because cache read or write wasn't observed"
                    )
                    .into(),
                );
                (None, false)
            }
            _ => (None, false),
        };
    let (total, total_derived) = match (c.total, input_total, c.output_total) {
        (Some(t), _, _) => (Some(t), false),
        (None, Some(i), Some(o)) => (Some(i + o), true),
        _ => (None, false),
    };
    let any_category = c.input_uncached.is_some()
        || c.input_total.is_some()
        || c.output_total.is_some()
        || c.cache_read.is_some()
        || c.cache_write.is_some();
    let partial = total.is_none() && any_category;
    if partial {
        notes.push(
            tr!(
                "部分計測: 総数を出せないためカテゴリ別に表示します",
                "Partial measurement: shown by category because a total isn't available"
            )
            .into(),
        );
    }
    DerivedTokens {
        input_total,
        input_total_derived: input_derived,
        output_total: c.output_total,
        total,
        total_derived,
        partial,
        notes,
    }
}

/// 複数のrunを合わせた総数を導出する。カテゴリの値は parts の和。
/// 入力全体（または総数）を報告するrunと、内訳だけを報告するrunが混ざるときは、足し合わせた値から導出すると
/// 「一部のrunの入力＋全runの出力」になるため、runごとに導出してから足す。出せないrunが1つでもあれば総数は出さない。
pub fn derive_sum(parts: &[TokenCategories]) -> (TokenCategories, DerivedTokens) {
    let mut sum = TokenCategories::default();
    for p in parts {
        sum.merge(p);
    }
    let whole = |c: &TokenCategories| c.input_total.is_some() || c.total.is_some();
    let observed: Vec<&TokenCategories> = parts
        .iter()
        .filter(|c| **c != TokenCategories::default())
        .collect();
    if observed.iter().all(|c| whole(c)) || !observed.iter().any(|c| whole(c)) {
        let d = derive_totals(&sum);
        return (sum, d);
    }
    let each: Vec<DerivedTokens> = observed.iter().map(|c| derive_totals(c)).collect();
    let add = |f: fn(&DerivedTokens) -> Option<f64>| each.iter().map(f).sum::<Option<f64>>();
    let total = add(|d| d.total);
    let d = DerivedTokens {
        input_total: add(|d| d.input_total),
        input_total_derived: true,
        output_total: sum.output_total,
        total,
        total_derived: total.is_some(),
        partial: total.is_none(),
        notes: if total.is_none() {
            vec![
                tr!(
                    "部分計測: 総数を出せないためカテゴリ別に表示します",
                    "Partial measurement: shown by category because a total isn't available"
                )
                .into(),
            ]
        } else {
            vec![]
        },
    };
    (sum, d)
}

/// アプリが持つ版付き料金表の1行。単価はUSD / 100万トークン。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceEntry {
    pub id: String,
    pub table_version: String,
    pub provider: String,
    pub model: String,
    pub currency: String,
    pub effective_from: String,
    pub input_per_mtok: Option<f64>,
    pub output_per_mtok: Option<f64>,
    pub cache_read_per_mtok: Option<f64>,
    pub cache_write_per_mtok: Option<f64>,
    pub context_tier: Option<String>,
    pub conditions: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostEstimate {
    pub usd: f64,
    pub price_entry_id: String,
    pub table_version: String,
    pub model: String,
}

/// 料金表から推定費用を計算する。単価・条件が不明なら金額を出さない（None）。
/// context tier等の条件付き単価は、条件を判定できないためV1では対象外。
pub fn estimate_cost(
    c: &TokenCategories,
    model: &str,
    on_date: &str,
    table: &[PriceEntry],
) -> Option<CostEstimate> {
    let entry = table
        .iter()
        .filter(|e| e.model == model && e.currency == "USD" && e.effective_from.as_str() <= on_date)
        .filter(|e| e.context_tier.is_none() && e.conditions.is_none())
        .max_by(|a, b| a.effective_from.cmp(&b.effective_from))?;
    let part = |tokens: Option<f64>, price: Option<f64>| -> Option<f64> {
        match tokens {
            None => Some(0.0),
            Some(0.0) => Some(0.0),
            Some(t) => price.map(|p| t * p / 1_000_000.0),
        }
    };
    // 入力は「キャッシュを除く入力」が分かる場合のみ。input_totalしかない場合は内訳不明で計算しない。
    let uncached = match (c.input_uncached, c.input_total, c.cache_read, c.cache_write) {
        (Some(u), _, _, _) => Some(u),
        (None, Some(t), None, None) => Some(t),
        (None, None, _, _) => None,
        _ => return None,
    };
    let usd = part(uncached, entry.input_per_mtok)?
        + part(c.output_total, entry.output_per_mtok)?
        + part(c.cache_read, entry.cache_read_per_mtok)?
        + part(c.cache_write, entry.cache_write_per_mtok)?;
    Some(CostEstimate {
        usd,
        price_entry_id: entry.id.clone(),
        table_version: entry.table_version.clone(),
        model: model.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t(sec: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(1_790_000_000 + sec, 0).unwrap()
    }

    fn run(
        state: &mut SeriesState,
        mode: UsageMode,
        value: f64,
        seq: Option<i64>,
        at: i64,
        cov: Coverage,
    ) -> UsageDecision {
        let obs = Observation::new(mode, value, seq, t(at), cov);
        let d = decide(state, &obs);
        apply(state, &obs, &d);
        d
    }

    #[test]
    fn cumulative_1200_then_1500_totals_1500() {
        let mut s = SeriesState::default();
        run(
            &mut s,
            UsageMode::CounterCumulative,
            1200.0,
            Some(1),
            0,
            Coverage::CompleteForRun,
        );
        run(
            &mut s,
            UsageMode::CounterCumulative,
            1500.0,
            Some(2),
            1,
            Coverage::CompleteForRun,
        );
        assert_eq!(s.total, 1500.0);
    }

    #[test]
    fn late_out_of_order_cumulative_is_ignored() {
        let mut s = SeriesState::default();
        run(
            &mut s,
            UsageMode::CounterCumulative,
            1200.0,
            Some(1),
            0,
            Coverage::CompleteForRun,
        );
        run(
            &mut s,
            UsageMode::CounterCumulative,
            1500.0,
            Some(2),
            0,
            Coverage::CompleteForRun,
        );
        let d = run(
            &mut s,
            UsageMode::CounterCumulative,
            1000.0,
            Some(0),
            0,
            Coverage::CompleteForRun,
        );
        assert_eq!(d, UsageDecision::IgnoreStale);
        assert_eq!(s.total, 1500.0);
    }

    #[test]
    fn decrease_in_same_epoch_is_held_not_reset() {
        let mut s = SeriesState::default();
        run(
            &mut s,
            UsageMode::CounterCumulative,
            10.0,
            Some(1),
            0,
            Coverage::CompleteForRun,
        );
        run(
            &mut s,
            UsageMode::CounterCumulative,
            20.0,
            Some(2),
            1,
            Coverage::CompleteForRun,
        );
        let d = run(
            &mut s,
            UsageMode::CounterCumulative,
            15.0,
            Some(3),
            2,
            Coverage::CompleteForRun,
        );
        assert_eq!(d, UsageDecision::HoldDiscontinuity { value: 15.0 });
        assert_eq!(s.total, 20.0);
        assert_eq!(s.last_cumulative, Some(20.0));
        // その後20を超えたら前回値からの差分だけ加算
        run(
            &mut s,
            UsageMode::CounterCumulative,
            25.0,
            Some(4),
            3,
            Coverage::CompleteForRun,
        );
        assert_eq!(s.total, 25.0);
    }

    #[test]
    fn since_attach_first_value_is_baseline() {
        let mut s = SeriesState::default();
        let d = run(
            &mut s,
            UsageMode::CounterCumulative,
            5000.0,
            Some(1),
            0,
            Coverage::SinceAttach,
        );
        assert_eq!(d, UsageDecision::Baseline { value: 5000.0 });
        run(
            &mut s,
            UsageMode::CounterCumulative,
            5300.0,
            Some(2),
            1,
            Coverage::SinceAttach,
        );
        assert_eq!(s.total, 300.0);
    }

    #[test]
    fn new_epoch_is_separate_series_and_example_totals_1750() {
        // epoch-1: 1200→1500(+retry dropped by dedup)→late 1000 ignored; epoch-2: 250
        let mut e1 = SeriesState::default();
        run(
            &mut e1,
            UsageMode::CounterCumulative,
            1200.0,
            Some(1),
            0,
            Coverage::CompleteForRun,
        );
        run(
            &mut e1,
            UsageMode::CounterCumulative,
            1500.0,
            Some(2),
            0,
            Coverage::CompleteForRun,
        );
        run(
            &mut e1,
            UsageMode::CounterCumulative,
            1000.0,
            Some(0),
            0,
            Coverage::CompleteForRun,
        );
        let mut e2 = SeriesState::default();
        run(
            &mut e2,
            UsageMode::CounterCumulative,
            250.0,
            Some(1),
            0,
            Coverage::CompleteForRun,
        );
        assert_eq!(e1.total + e2.total, 1750.0);
    }

    #[test]
    fn delta_adds_and_bucket_replaces() {
        let mut s = SeriesState::default();
        run(
            &mut s,
            UsageMode::CounterDelta,
            10.0,
            None,
            0,
            Coverage::CompleteForRun,
        );
        run(
            &mut s,
            UsageMode::CounterDelta,
            5.0,
            None,
            1,
            Coverage::CompleteForRun,
        );
        assert_eq!(s.total, 15.0);

        let b = SeriesState::default();
        let mut obs = Observation::new(
            UsageMode::BucketSnapshot,
            10000.0,
            Some(1),
            t(10),
            Coverage::NativePeriod,
        );
        assert_eq!(
            decide(&b, &obs),
            UsageDecision::ReplaceBucket {
                previous: None,
                value: 10000.0
            }
        );
        obs.existing_bucket = Some((10000.0, t(10)));
        assert_eq!(
            decide(&b, &obs),
            UsageDecision::ReplaceBucket {
                previous: Some(10000.0),
                value: 10000.0
            }
        );
        let mut older = Observation::new(
            UsageMode::BucketSnapshot,
            9000.0,
            Some(1),
            t(5),
            Coverage::NativePeriod,
        );
        older.existing_bucket = Some((10000.0, t(10)));
        assert_eq!(decide(&b, &older), UsageDecision::IgnoreOlderBucket);
    }

    #[test]
    fn derive_does_not_double_count_cache_or_reasoning() {
        let c = TokenCategories {
            input_total: Some(1000.0),
            cache_read: Some(600.0),
            output_total: Some(200.0),
            reasoning: Some(50.0),
            ..Default::default()
        };
        let d = derive_totals(&c);
        assert_eq!(d.total, Some(1200.0));
        assert!(!d.input_total_derived);
    }

    #[test]
    fn claude_otel_style_input_is_derived_only_with_all_three() {
        let mut c = TokenCategories {
            input_uncached: Some(100.0),
            cache_read: Some(900.0),
            output_total: Some(50.0),
            ..Default::default()
        };
        let d = derive_totals(&c);
        assert_eq!(d.input_total, None);
        assert_eq!(d.total, None);
        assert!(d.partial);
        c.cache_write = Some(0.0);
        let d = derive_totals(&c);
        assert_eq!(d.input_total, Some(1000.0));
        assert!(d.input_total_derived);
        assert_eq!(d.total, Some(1050.0));
    }

    #[test]
    fn sum_of_mixed_runs_is_derived_per_run() {
        let whole = TokenCategories {
            input_total: Some(1750.0),
            output_total: Some(250.0),
            ..Default::default()
        };
        let split = TokenCategories {
            input_uncached: Some(100.0),
            cache_read: Some(900.0),
            cache_write: Some(0.0),
            output_total: Some(50.0),
            ..Default::default()
        };
        let (sum, d) = derive_sum(&[whole.clone(), split.clone()]);
        assert_eq!(sum.output_total, Some(300.0));
        assert_eq!(d.input_total, Some(2750.0));
        assert_eq!(d.total, Some(3050.0));
        // 総数を出せないrunが混ざれば出さない
        let partial = TokenCategories {
            output_total: Some(10.0),
            ..Default::default()
        };
        let (_, d) = derive_sum(&[whole, partial]);
        assert_eq!(d.total, None);
        assert!(d.partial);
        // 同じ形のrunだけなら、足した値から導出する
        let (sum, d) = derive_sum(&[split.clone(), split]);
        assert_eq!(d, derive_totals(&sum));
        assert_eq!(d.total, Some(2100.0));
        assert_eq!(derive_sum(&[]).1.total, None);
    }

    #[test]
    fn account_total_only_is_not_split() {
        let c = TokenCategories {
            total: Some(10000.0),
            ..Default::default()
        };
        let d = derive_totals(&c);
        assert_eq!(d.total, Some(10000.0));
        assert_eq!(d.input_total, None);
        assert_eq!(d.output_total, None);
    }

    #[test]
    fn pricing_requires_known_prices() {
        let table = vec![PriceEntry {
            id: "p1".into(),
            table_version: "local-1".into(),
            provider: "x".into(),
            model: "m".into(),
            currency: "USD".into(),
            effective_from: "2026-01-01".into(),
            input_per_mtok: Some(3.0),
            output_per_mtok: Some(15.0),
            cache_read_per_mtok: None,
            cache_write_per_mtok: None,
            context_tier: None,
            conditions: None,
        }];
        let c = TokenCategories {
            input_uncached: Some(1_000_000.0),
            output_total: Some(1_000_000.0),
            ..Default::default()
        };
        assert_eq!(
            estimate_cost(&c, "m", "2026-11-25", &table).unwrap().usd,
            18.0
        );
        let with_cache = TokenCategories {
            cache_read: Some(10.0),
            ..c.clone()
        };
        assert!(
            estimate_cost(&with_cache, "m", "2026-11-25", &table).is_none(),
            "unknown cache price must not produce cost"
        );
        assert!(estimate_cost(&c, "other", "2026-11-25", &table).is_none());
        assert!(estimate_cost(&c, "m", "2025-01-01", &table).is_none());
    }
}
