// Markdown の先頭の frontmatter（---〜---）の分割。純粋関数。

/** frontmatter を本文と分ける。ないときは meta が null、中身がないときは "" */
export function splitFrontMatter(text: string): { meta: string | null; body: string } {
  const m = /^---[ \t]*\r?\n(?:([\s\S]*?)\r?\n)??---[ \t]*(?:\r?\n|$)/.exec(text);
  return m ? { meta: m[1] ?? "", body: text.slice(m[0].length) } : { meta: null, body: text };
}

export interface FrontMatterRow {
  key: string;
  value: string;
}

/**
 * 最上位の「キー: 値」に分ける。値の型は解釈せず、書かれている文字を読みやすく並べるだけ
 * （外側の引用符・字下げ・複数行の記号を外す）。入れ子や一覧は書かれたまま。分けられない書き方なら null。
 */
export function frontMatterRows(meta: string): FrontMatterRow[] | null {
  const raw: { key: string; first: string; rest: string[] }[] = [];
  for (const line of meta.split(/\r?\n/)) {
    const cur = raw[raw.length - 1];
    if (line.trim() === "") {
      cur?.rest.push("");
    } else if (/^[ \t]/.test(line) || /^-(\s|$)/.test(line)) {
      if (!cur) return null;
      cur.rest.push(line);
    } else if (!line.startsWith("#")) {
      const m = /^("[^"]+"|'[^']+'|[^\s"'\-[\]{}][^:]*?)\s*:(?:[ \t]+(.*))?$/.exec(line);
      if (!m) return null;
      raw.push({ key: unquote(m[1]), first: (m[2] ?? "").trim(), rest: [] });
    }
  }
  return raw.map((r) => ({ key: r.key, value: valueOf(r.first, r.rest) }));
}

function valueOf(first: string, rest: string[]): string {
  const lines = dedent(rest);
  const block = /^([|>])[+\-\d]{0,2}(?:\s+#.*)?$/.exec(first);
  if (block) return block[1] === "|" ? lines.join("\n") : fold(lines);
  if (first === "") return lines.join("\n");
  return unquote(fold([first, ...lines]));
}

/** 前後の空行と、共通の字下げを外す */
function dedent(lines: string[]): string[] {
  const body = lines.join("\n").replace(/^\n+|\n+$/g, "");
  if (body === "") return [];
  const out = body.split("\n");
  const indent = Math.min(...out.filter((l) => l !== "").map((l) => /^[ \t]*/.exec(l)![0].length));
  return out.map((l) => l.slice(indent));
}

/** 続きの行を1行にまとめる（空行は改行） */
function fold(lines: string[]): string {
  return lines
    .join("\n")
    .split(/\n{2,}/)
    .map((p) => p.split("\n").map((l) => l.trim()).join(" "))
    .join("\n");
}

function unquote(v: string): string {
  if (/^'[\s\S]*'$/.test(v) && v.length > 1) return v.slice(1, -1).replace(/''/g, "'");
  if (!/^"[\s\S]*"$/.test(v) || v.length < 2) return v;
  try {
    return JSON.parse(v);
  } catch {
    return v;
  }
}
