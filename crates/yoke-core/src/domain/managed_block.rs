//! 既存ファイル内のmanaged block（`<!-- yoke:begin id -->`〜`<!-- yoke:end id -->`）だけを更新する。
//! ブロック外の内容・改行コード・末尾改行は保持する。マーカーの欠落/重複/入れ子は保存を止める。

use yoke_i18n::{tr, trf};

#[derive(Debug, PartialEq)]
pub enum BlockError {
    MissingEnd(String),
    MissingBegin(String),
    Duplicate(String),
    Nested(String),
    InvalidId,
}

impl std::error::Error for BlockError {}

impl std::fmt::Display for BlockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&match self {
            Self::MissingEnd(m) => {
                trf!("マーカー {m} の終了がありません", "Marker {m} has no end")
            }
            Self::MissingBegin(m) => {
                trf!("マーカー {m} の開始がありません", "Marker {m} has no start")
            }
            Self::Duplicate(m) => trf!("マーカー {m} が重複しています", "Marker {m} is duplicated"),
            Self::Nested(m) => trf!(
                "マーカーが入れ子になっています（{m}）",
                "Markers are nested ({m})"
            ),
            Self::InvalidId => tr!(
                "IDに使えない文字が含まれています",
                "The ID has invalid characters"
            )
            .to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub id: String,
    /// 開始マーカー行の先頭バイト位置
    pub begin_line_start: usize,
    /// 開始マーカー行の直後（改行の後）
    pub content_start: usize,
    /// 終了マーカー行の先頭
    pub content_end: usize,
    /// 終了マーカー行の末尾（改行を含む）
    pub end_line_end: usize,
}

const BEGIN: &str = "<!-- yoke:begin ";
const END: &str = "<!-- yoke:end ";
const CLOSE: &str = " -->";

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

fn marker_id<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    let t = line.trim();
    t.strip_prefix(prefix)?.strip_suffix(CLOSE).map(str::trim)
}

/// 行の(開始位置, 改行を含む終端位置, 改行を除いた内容)
fn lines_with_offsets(text: &str) -> Vec<(usize, usize, &str)> {
    let mut out = vec![];
    let mut start = 0;
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            let raw = &text[start..i];
            let content = raw.strip_suffix('\r').unwrap_or(raw);
            out.push((start, i + 1, content));
            start = i + 1;
        }
    }
    if start < text.len() {
        let raw = &text[start..];
        out.push((start, text.len(), raw.strip_suffix('\r').unwrap_or(raw)));
    }
    out
}

pub fn find_blocks(text: &str) -> Result<Vec<Block>, BlockError> {
    let mut blocks: Vec<Block> = vec![];
    let mut open: Option<(String, usize, usize)> = None;
    for (start, end, line) in lines_with_offsets(text) {
        if let Some(id) = marker_id(line, BEGIN) {
            if let Some((oid, _, _)) = &open {
                return Err(BlockError::Nested(format!("{oid} / {id}")));
            }
            if blocks.iter().any(|b| b.id == id) {
                return Err(BlockError::Duplicate(id.to_string()));
            }
            open = Some((id.to_string(), start, end));
        } else if let Some(id) = marker_id(line, END) {
            match open.take() {
                Some((oid, bstart, cstart)) if oid == id => blocks.push(Block {
                    id: oid,
                    begin_line_start: bstart,
                    content_start: cstart,
                    content_end: start,
                    end_line_end: end,
                }),
                Some((oid, _, _)) => return Err(BlockError::MissingEnd(oid)),
                None => return Err(BlockError::MissingBegin(id.to_string())),
            }
        }
    }
    if let Some((oid, _, _)) = open {
        return Err(BlockError::MissingEnd(oid));
    }
    Ok(blocks)
}

/// ファイルの主な改行コード。
pub fn detect_newline(text: &str) -> &'static str {
    let crlf = text.matches("\r\n").count();
    let lf = text.matches('\n').count() - crlf;
    if crlf > lf { "\r\n" } else { "\n" }
}

fn normalize_body(body: &str, nl: &str) -> String {
    let unified = body.replace("\r\n", "\n");
    let trimmed = unified.trim_end_matches('\n');
    let mut out = trimmed.replace('\n', nl);
    if !out.is_empty() {
        out.push_str(nl);
    }
    out
}

/// ブロックを作成または置換した新しい全文を返す。
pub fn upsert_block(original: &str, id: &str, body: &str) -> Result<String, BlockError> {
    if !valid_id(id) {
        return Err(BlockError::InvalidId);
    }
    let blocks = find_blocks(original)?;
    let nl = if original.is_empty() {
        "\n"
    } else {
        detect_newline(original)
    };
    let content = normalize_body(body, nl);
    if let Some(b) = blocks.iter().find(|b| b.id == id) {
        let mut out = String::with_capacity(original.len() + content.len());
        out.push_str(&original[..b.content_start]);
        out.push_str(&content);
        out.push_str(&original[b.content_end..]);
        return Ok(out);
    }
    let mut out = original.to_string();
    if !out.is_empty() {
        if !out.ends_with('\n') {
            out.push_str(nl);
        }
        if !out.ends_with(&format!("{nl}{nl}")) && out.trim() != "" {
            out.push_str(nl);
        }
    }
    out.push_str(&format!("{BEGIN}{id}{CLOSE}{nl}"));
    out.push_str(&content);
    out.push_str(&format!("{END}{id}{CLOSE}{nl}"));
    Ok(out)
}

/// ブロックを（マーカーごと）取り除く。ブロック外は変更しない。
pub fn remove_block(original: &str, id: &str) -> Result<String, BlockError> {
    let blocks = find_blocks(original)?;
    let Some(b) = blocks.iter().find(|b| b.id == id) else {
        return Ok(original.to_string());
    };
    let mut out = String::with_capacity(original.len());
    out.push_str(&original[..b.begin_line_start]);
    out.push_str(&original[b.end_line_end..]);
    Ok(out)
}

pub fn block_content<'a>(text: &'a str, id: &str) -> Result<Option<&'a str>, BlockError> {
    Ok(find_blocks(text)?
        .into_iter()
        .find(|b| b.id == id)
        .map(|b| &text[b.content_start..b.content_end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_follow_the_language() {
        let e = BlockError::MissingEnd("a".into());
        assert_eq!(e.to_string(), "マーカー a の終了がありません");
        yoke_i18n::with_lang(yoke_i18n::Lang::En, || {
            assert_eq!(e.to_string(), "Marker a has no end");
        });
    }

    #[test]
    fn insert_preserves_existing_content_and_crlf() {
        let orig = "# Rules\r\n\r\nkeep me\r\n";
        let out = upsert_block(orig, "k1", "line a\nline b").unwrap();
        assert!(out.starts_with(orig));
        assert!(
            out.contains("<!-- yoke:begin k1 -->\r\nline a\r\nline b\r\n<!-- yoke:end k1 -->\r\n")
        );
        assert!(
            !out.replace("\r\n", "").contains('\n'),
            "LF must not be mixed in: {out:?}"
        );
    }

    #[test]
    fn replace_only_touches_block() {
        let orig = "top\n<!-- yoke:begin k1 -->\nold\n<!-- yoke:end k1 -->\nbottom without newline";
        let out = upsert_block(orig, "k1", "new").unwrap();
        assert_eq!(
            out,
            "top\n<!-- yoke:begin k1 -->\nnew\n<!-- yoke:end k1 -->\nbottom without newline"
        );
        let removed = remove_block(&out, "k1").unwrap();
        assert_eq!(removed, "top\nbottom without newline");
    }

    #[test]
    fn broken_markers_stop_the_save() {
        assert_eq!(
            upsert_block("<!-- yoke:begin a -->\nx\n", "a", "y"),
            Err(BlockError::MissingEnd("a".into()))
        );
        assert_eq!(
            upsert_block("x\n<!-- yoke:end a -->\n", "a", "y"),
            Err(BlockError::MissingBegin("a".into()))
        );
        let dup = "<!-- yoke:begin a -->\n<!-- yoke:end a -->\n<!-- yoke:begin a -->\n<!-- yoke:end a -->\n";
        assert_eq!(
            upsert_block(dup, "a", "y"),
            Err(BlockError::Duplicate("a".into()))
        );
        let nested = "<!-- yoke:begin a -->\n<!-- yoke:begin b -->\n<!-- yoke:end b -->\n<!-- yoke:end a -->\n";
        assert!(matches!(
            upsert_block(nested, "a", "y"),
            Err(BlockError::Nested(_))
        ));
        assert_eq!(upsert_block("", "bad id", "y"), Err(BlockError::InvalidId));
    }

    #[test]
    fn empty_file_gets_block() {
        let out = upsert_block("", "k", "hello").unwrap();
        assert_eq!(out, "<!-- yoke:begin k -->\nhello\n<!-- yoke:end k -->\n");
        assert_eq!(block_content(&out, "k").unwrap(), Some("hello\n"));
    }
}
