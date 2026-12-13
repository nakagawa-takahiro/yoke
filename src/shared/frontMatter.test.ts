import { describe, expect, it } from "vitest";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { frontMatterRows, splitFrontMatter } from "./frontMatter";
import { MarkdownFile } from "./ui";

const rows = (meta: string) => frontMatterRows(meta)?.map((r) => [r.key, r.value]);

describe("frontmatter", () => {
  it("本文と分ける", () => {
    expect(splitFrontMatter("---\nname: x\n---\n# a\n")).toEqual({ meta: "name: x", body: "# a\n" });
    expect(splitFrontMatter("---\r\nname: x\r\n---\r\n# a")).toEqual({ meta: "name: x", body: "# a" });
    expect(splitFrontMatter("---\nname: x\n---")).toEqual({ meta: "name: x", body: "" });
    expect(splitFrontMatter("# a\n---\n")).toEqual({ meta: null, body: "# a\n---\n" });
    expect(splitFrontMatter("---\nname: x\n")).toEqual({ meta: null, body: "---\nname: x\n" });
  });
  it("中身のない frontmatter は、本文の後ろの区切り線まで取り込まない", () => {
    expect(splitFrontMatter("---\n---\n# a\n\n---\n")).toEqual({ meta: "", body: "# a\n\n---\n" });
  });
  it("キーと値に分ける", () => {
    expect(rows("name: review\ndescription: 差分を見る: 指摘まで\nurl: https://e.com/a\nempty:\n# メモ\nallowed-tools: [Read, Grep]")).toEqual([
      ["name", "review"],
      ["description", "差分を見る: 指摘まで"],
      ["url", "https://e.com/a"],
      ["empty", ""],
      ["allowed-tools", "[Read, Grep]"],
    ]);
  });
  it("引用符を外す。外せないものはそのまま", () => {
    expect(rows(`a: "x \\"y\\""\nb: 'it''s'\n"c d": 1\ne: "x" と "y"`)).toEqual([
      ["a", 'x "y"'],
      ["b", "it's"],
      ["c d", "1"],
      ["e", '"x" と "y"'],
    ]);
  });
  it("複数行・一覧・入れ子", () => {
    expect(rows("a: >-\n  one\n  two\n\n  three\nb: |\n  x\n    y\nc:\n  - 1\n  - 2\nd:\n- 1\ne:\n  type: user\nf: one\n  two")).toEqual([
      ["a", "one two\nthree"],
      ["b", "x\n  y"],
      ["c", "- 1\n- 2"],
      ["d", "- 1"],
      ["e", "type: user"],
      ["f", "one two"],
    ]);
  });
  it("分けられない書き方は null", () => {
    expect(frontMatterRows("ただの文")).toBeNull();
    expect(frontMatterRows("  a: 1")).toBeNull();
    expect(frontMatterRows("a: [1,\n]")).toBeNull();
  });
});

describe("MarkdownFile", () => {
  const html = (text: string) => renderToStaticMarkup(createElement(MarkdownFile, { text }));
  it("frontmatter を表にして本文の前に出す", () => {
    const out = html("---\nname: x\nnote:\n---\n# a\n");
    expect(out).toContain('<th scope="row">name</th><td>x</td>');
    expect(out).toContain("<h1>a</h1>");
    expect(out).not.toContain("<hr/>");
  });
  it("値のHTMLは文字として出す", () => {
    expect(html("---\nname: <b>x</b>\n---\n")).toContain("<td>&lt;b&gt;x&lt;/b&gt;</td>");
  });
  it("分けられなければ原文、中身がなければ何も出さない", () => {
    expect(html("---\nただの文\n---\n")).toContain('<pre class="frontmatter" aria-label="frontmatter">ただの文</pre>');
    expect(html("---\n# メモ\n---\n")).toContain("# メモ</pre>");
    expect(html("---\n---\n本文")).toBe('<div class="md"><p>本文</p></div>');
  });
  it("frontmatter がなければ Markdown と同じ", () => {
    expect(html("# a\n")).toBe('<div class="md"><h1>a</h1></div>');
  });
});
