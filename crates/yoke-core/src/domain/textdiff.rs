//! 表示用の行差分（反映プレビュー・3者比較）。HTMLを生成しない。

use serde::{Deserialize, Serialize};
use similar::{ChangeTag, TextDiff};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    /// " " / "+" / "-"
    pub tag: String,
    pub text: String,
    pub old_no: Option<usize>,
    pub new_no: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineDiff {
    pub lines: Vec<DiffLine>,
    pub additions: usize,
    pub deletions: usize,
    pub truncated: bool,
}

pub fn line_diff(old: &str, new: &str, max_lines: usize) -> LineDiff {
    let diff = TextDiff::from_lines(old, new);
    let mut lines = vec![];
    let (mut add, mut del) = (0, 0);
    let mut truncated = false;
    for ch in diff.iter_all_changes() {
        let tag = match ch.tag() {
            ChangeTag::Equal => " ",
            ChangeTag::Insert => {
                add += 1;
                "+"
            }
            ChangeTag::Delete => {
                del += 1;
                "-"
            }
        };
        if lines.len() >= max_lines {
            truncated = true;
            continue;
        }
        lines.push(DiffLine {
            tag: tag.into(),
            text: ch.value().trim_end_matches(['\n', '\r']).to_string(),
            old_no: ch.old_index().map(|i| i + 1),
            new_no: ch.new_index().map(|i| i + 1),
        });
    }
    LineDiff {
        lines,
        additions: add,
        deletions: del,
        truncated,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn counts() {
        let d = super::line_diff("a\nb\n", "a\nc\nd\n", 100);
        assert_eq!((d.additions, d.deletions), (2, 1));
    }
}
