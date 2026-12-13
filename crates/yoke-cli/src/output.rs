//! 人向けの表示（表・項目）。`--json` のときは使わない。

use serde_json::Value;
use yoke_i18n::tr;

/// 端末での表示幅（全角・絵文字は2として数える近似）。
fn width(s: &str) -> usize {
    s.chars()
        .map(|c| {
            let u = c as u32;
            if u < 0x1100 {
                1
            } else if (0x1100..=0x115F).contains(&u)
                || (0x2E80..=0xA4CF).contains(&u)
                || (0xAC00..=0xD7A3).contains(&u)
                || (0xF900..=0xFAFF).contains(&u)
                || (0xFE30..=0xFE4F).contains(&u)
                || (0xFF00..=0xFF60).contains(&u)
                || (0xFFE0..=0xFFE6).contains(&u)
                || (0x1F300..=0x1FAFF).contains(&u)
                || (0x20000..=0x3FFFD).contains(&u)
            {
                2
            } else {
                1
            }
        })
        .sum()
}

/// 1セルの上限まで切り詰める（改行は空白へ）。
fn cell(s: &str, max: usize) -> String {
    let s = s.replace(['\n', '\r', '\t'], " ");
    if width(&s) <= max {
        return s;
    }
    let mut out = String::new();
    let mut w = 0;
    for c in s.chars() {
        let cw = width(&c.to_string());
        if w + cw > max.saturating_sub(1) {
            break;
        }
        out.push(c);
        w += cw;
    }
    out.push('…');
    out
}

pub fn table(headers: &[&str], rows: Vec<Vec<String>>) {
    if rows.is_empty() {
        println!("{}", tr!("（なし）", "(None)"));
        return;
    }
    let rows: Vec<Vec<String>> = rows
        .into_iter()
        .map(|r| r.into_iter().map(|c| cell(&c, 48)).collect())
        .collect();
    let mut widths: Vec<usize> = headers.iter().map(|h| width(h)).collect();
    for r in &rows {
        for (i, c) in r.iter().enumerate() {
            widths[i] = widths[i].max(width(c));
        }
    }
    let line = |cells: Vec<&str>| {
        let parts: Vec<String> = cells
            .iter()
            .enumerate()
            .map(|(i, c)| format!("{c}{}", " ".repeat(widths[i] - width(c))))
            .collect();
        println!("{}", parts.join("  ").trim_end());
    };
    line(headers.to_vec());
    for r in &rows {
        line(r.iter().map(String::as_str).collect());
    }
}

/// JSONの値を表示用の文字列へ（null は「-」）。
pub fn s(v: &Value) -> String {
    match v {
        Value::Null => "-".into(),
        Value::String(x) if x.is_empty() => "-".into(),
        Value::String(x) => x.clone(),
        other => other.to_string(),
    }
}

/// 時刻（RFC 3339）を「YYYY-MM-DD HH:MM」へ（UTCのまま。厳密な値は --json で）。
pub fn time(v: &Value) -> String {
    match v.as_str() {
        Some(t) if t.len() >= 16 => t[..16].replace('T', " "),
        _ => s(v),
    }
}

pub fn kv(pairs: &[(&str, String)]) {
    let w = pairs.iter().map(|(k, _)| width(k)).max().unwrap_or(0);
    for (k, v) in pairs {
        println!("{k}{}  {v}", " ".repeat(w - width(k)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn width_counts_wide_characters_and_cells_are_truncated() {
        assert_eq!(width("abc"), 3);
        assert_eq!(width("日本"), 4);
        assert_eq!(width("🔍x"), 3);
        assert_eq!(cell("あいうえお", 6), "あい…");
        assert_eq!(cell("a\nb", 10), "a b");
    }

    #[test]
    fn time_and_null_formatting() {
        assert_eq!(
            time(&Value::from("2026-11-27T12:34:56.789Z")),
            "2026-11-27 12:34"
        );
        assert_eq!(s(&Value::Null), "-");
        assert_eq!(s(&Value::from(3)), "3");
    }
}
