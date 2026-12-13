// Markdownへのコメント（DEC-129）の純粋な処理：引用の整え方、送る文の組み立て、表示の中で引用を探し直す。
// 引用・ラベルはモデルやファイル由来の信頼しない文字なので、1行に整えて括弧を崩さないようにしてから送る。
import { tr } from "../../shared/i18n";

/** reply：チャットの返答 / plan：計画の確認カード / file：ファイル表示の .md */
export type CommentKind = "reply" | "plan" | "file";

export interface CommentSource {
  kind: CommentKind;
  /** 同じ文書を指す鍵（返答の項目ID・確認のID・ファイルの場所）。表示の要素の data-cmt-key と同じ */
  key: string;
  /** 見出しに出す名前（返答は時刻、計画はファイル名、ファイルはパス） */
  label: string;
}

export interface MdComment {
  id: string;
  source: CommentSource;
  /** 選んだ文字（表示された文字を1行に整えたもの。省略しない。送るときに縮める） */
  quote: string;
  /** Markdownの原文の行（1始まり）。分からなければ null */
  lines: [number, number] | null;
  note: string;
}

/** 送る文の引用の長さの上限（文字）。長いものは前後を残して途中を省く */
export const QUOTE_MAX = 160;

const CONTROL = /[\u0000-\u001f\u007f\u0085\u2028\u2029]/g;

/** 改行・制御文字・連続する空白を1つの空白にする */
export function normalizeQuote(s: string): string {
  return s.replace(CONTROL, " ").replace(/\s+/g, " ").trim();
}

/** 長い引用は前後を残して途中を「…」にする（どこか分かるように、両端を残す） */
export function clipQuote(s: string, max = QUOTE_MAX): string {
  const chars = Array.from(s);
  if (chars.length <= max) return s;
  const half = Math.floor((max - 1) / 2);
  return `${chars.slice(0, half).join("").trimEnd()} … ${chars.slice(chars.length - half).join("").trimStart()}`;
}

/** 引用符で囲む。中の同じ引用符は別の記号に替えて、引用の終わりを偽れないようにする */
function quoted(s: string): string {
  return tr(`「${s.replace(/「/g, "『").replace(/」/g, "』")}」`, `"${s.replace(/"/g, "'")}"`);
}

export function linesLabel(lines: [number, number]): string {
  const [a, b] = lines;
  return a === b ? tr(`${a}行目`, `line ${a}`) : tr(`${a}〜${b}行目`, `lines ${a}–${b}`);
}

function cleanLabel(s: string): string {
  return s.replace(CONTROL, "").trim();
}

function heading(src: CommentSource): string {
  const label = cleanLabel(src.label);
  switch (src.kind) {
    case "reply":
      return label ? tr(`あなたの返答（${label}）`, `Your reply (${label})`) : tr("あなたの返答", "Your reply");
    case "plan":
      return label ? tr(`計画（${label}）`, `The plan (${label})`) : tr("計画", "The plan");
    case "file":
      return label || tr("ファイル", "File");
  }
}

/** コメント1件の行。返答の行番号はエージェントに意味がないので出さない */
function itemText(n: number, c: MdComment): string {
  const where = c.source.kind !== "reply" && c.lines ? tr(linesLabel(c.lines), `${linesLabel(c.lines)} `) : "";
  const note = c.note
    .trim()
    .split(/\r\n|\r|\n/)
    .join("\n     ");
  return `${n}. ${where}${quoted(clipQuote(normalizeQuote(c.quote)))}\n   → ${note}`;
}

/**
 * 送る文：コメントの一覧（文書ごとに見出し、文書の中は行の順）＋入力欄の本文。コメントがなければ本文のまま。
 * 例：次の箇所にコメントしました。／■ 計画（plan.md）／1. 12〜14行目「…」／   → ここは分けたい／（本文）
 */
export function buildCommentMessage(comments: MdComment[], body: string): string {
  if (comments.length === 0) return body;
  const groups: { source: CommentSource; items: MdComment[] }[] = [];
  for (const c of comments) {
    const g = groups.find((x) => x.source.key === c.source.key && x.source.kind === c.source.kind);
    if (g) g.items.push(c);
    else groups.push({ source: c.source, items: [c] });
  }
  let n = 0;
  const parts = groups.map((g) => {
    // 文書の中は上から順に（行が分からないものは付けた順のまま後ろへ）
    const items = [...g.items].sort((a, b) => (a.lines?.[0] ?? Infinity) - (b.lines?.[0] ?? Infinity));
    return [`■ ${heading(g.source)}`, ...items.map((c) => itemText(++n, c))].join("\n");
  });
  const rest = body.trim();
  return [tr("次の箇所にコメントしました。", "I left comments on these parts."), ...parts, ...(rest ? [rest] : [])].join("\n\n");
}

/**
 * 表示の文字（text）の中で引用の位置を探す。空白・改行は無視して比べる
 * （選択の文字には段落の境目に改行が入り、要素の文字には入らないため）。[開始, 終了) の組を返す。
 */
export function findQuoteAll(text: string, quote: string, limit = 20): [number, number][] {
  const q = quote.replace(/\s+/g, "");
  if (!q) return [];
  let compact = "";
  const map: number[] = [];
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (/\s/.test(ch)) continue;
    compact += ch;
    map.push(i);
  }
  const out: [number, number][] = [];
  let from = 0;
  while (out.length < limit) {
    const at = compact.indexOf(q, from);
    if (at < 0) break;
    out.push([map[at], map[at + q.length - 1] + 1]);
    from = at + 1;
  }
  return out;
}

/** 候補が複数あるとき、付けたときの行に重なるものを選ぶ（なければ最初） */
export function pickNear<T>(cands: T[], linesOf: (c: T) => [number, number] | null, want: [number, number] | null): T | null {
  if (cands.length === 0) return null;
  if (want) {
    const hit = cands.find((c) => {
      const l = linesOf(c);
      return l !== null && l[0] <= want[1] && want[0] <= l[1];
    });
    if (hit) return hit;
  }
  return cands[0];
}

export function newCommentId(): string {
  return `c${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}`;
}
