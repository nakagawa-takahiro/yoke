//! 期間境界。UTCで保存し、設定タイムゾーンで日境界を計算する（夏時間も24時間固定で扱わない）。

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

pub const DEFAULT_TIMEZONE: &str = "Asia/Tokyo";

pub fn parse_tz(name: &str) -> Option<Tz> {
    name.parse::<Tz>().ok()
}

/// ローカル日付の開始時刻（UTC）。00:00が存在しない（夏時間の欠落）場合は最初に存在する時刻。
pub fn local_day_start(tz: Tz, day: NaiveDate) -> DateTime<Utc> {
    let mut ndt = NaiveDateTime::new(day, NaiveTime::MIN);
    for _ in 0..48 {
        if let Some(dt) = tz.from_local_datetime(&ndt).earliest() {
            return dt.with_timezone(&Utc);
        }
        ndt += Duration::minutes(30);
    }
    // 到達しない想定。安全側でUTC 00:00を返す。
    Utc.from_utc_datetime(&NaiveDateTime::new(day, NaiveTime::MIN))
}

/// ローカル日付の[開始, 翌日開始)をUTCで返す。
pub fn local_day_bounds(tz: Tz, day: NaiveDate) -> (DateTime<Utc>, DateTime<Utc>) {
    let next = day.succ_opt().expect("date overflow");
    (local_day_start(tz, day), local_day_start(tz, next))
}

pub fn local_day_of(tz: Tz, t: DateTime<Utc>) -> NaiveDate {
    t.with_timezone(&tz).date_naive()
}

/// 期間指定（ローカル日付の両端を含む）をUTCの半開区間へ変換する。
pub fn range_bounds(
    tz: Tz,
    from: NaiveDate,
    to_inclusive: NaiveDate,
) -> (DateTime<Utc>, DateTime<Utc>) {
    let (start, _) = local_day_bounds(tz, from);
    let (_, end) = local_day_bounds(tz, to_inclusive);
    (start, end)
}

/// 観測期間が日境界をまたぐか（細分できない観測の注記に使う）。
pub fn spans_day_boundary(tz: Tz, start: DateTime<Utc>, end: DateTime<Utc>) -> bool {
    if end <= start {
        return false;
    }
    // endは半開区間の終端。ちょうど0:00で終わる観測は前日に収まる。
    let last = end - Duration::nanoseconds(1);
    local_day_of(tz, start) != local_day_of(tz, last)
}

pub fn days_in_range(from: NaiveDate, to_inclusive: NaiveDate) -> Vec<NaiveDate> {
    let mut out = vec![];
    let mut d = from;
    while d <= to_inclusive && out.len() < 3660 {
        out.push(d);
        d = d.succ_opt().unwrap();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn tokyo_day_is_15z_to_15z() {
        let tz = parse_tz("Asia/Tokyo").unwrap();
        let (s, e) = local_day_bounds(tz, d("2026-11-25"));
        assert_eq!(s.to_rfc3339(), "2026-11-24T15:00:00+00:00");
        assert_eq!(e.to_rfc3339(), "2026-11-25T15:00:00+00:00");
        let t = DateTime::parse_from_rfc3339("2026-11-24T23:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(local_day_of(tz, t), d("2026-11-25"));
    }

    #[test]
    fn dst_days_are_23_and_25_hours() {
        let tz = parse_tz("America/New_York").unwrap();
        let (s, e) = local_day_bounds(tz, d("2026-03-08"));
        assert_eq!((e - s).num_hours(), 23);
        let (s, e) = local_day_bounds(tz, d("2026-11-01"));
        assert_eq!((e - s).num_hours(), 25);
        let (s, e) = local_day_bounds(tz, d("2026-11-02"));
        assert_eq!((e - s).num_hours(), 24);
    }

    #[test]
    fn midnight_gap_uses_first_valid_instant() {
        // America/Santiago: 2026-09-06 00:00 は夏時間開始で存在しない
        let tz = parse_tz("America/Santiago").unwrap();
        let (s, e) = local_day_bounds(tz, d("2026-09-06"));
        assert!(e > s);
        assert_eq!(s.with_timezone(&tz).date_naive(), d("2026-09-06"));
        assert_eq!((e - s).num_hours(), 23);
    }

    #[test]
    fn boundary_span_detection() {
        let tz = parse_tz("Asia/Tokyo").unwrap();
        let a = DateTime::parse_from_rfc3339("2026-11-24T14:59:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let b = DateTime::parse_from_rfc3339("2026-11-24T15:00:30Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(spans_day_boundary(tz, a, b));
        let c = DateTime::parse_from_rfc3339("2026-11-24T15:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        assert!(!spans_day_boundary(tz, a, c));
    }
}
