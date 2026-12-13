import { describe, expect, it } from "vitest";
import { fromMarkdown } from "mdast-util-from-markdown";
import { groupSections } from "./mdFold";

const shape = (nodes: any[]): any[] => nodes.map((n) => (n.type === "foldSection" ? { fold: n.children[0].depth, kids: shape(n.children.slice(1)) } : n.type));

describe("見出しごとの節", () => {
  it("次の同じか上の階層の見出しまでを1つにまとめ、下の階層は入れ子にする", () => {
    const md = "前書き\n\n## 原因\n\n本文1\n\n### 詳しく\n\n本文2\n\n## 修正\n\n本文3\n\n# 大見出し\n\n本文4\n";
    expect(shape(groupSections(fromMarkdown(md).children as any))).toEqual([
      "paragraph",
      { fold: 2, kids: ["paragraph", { fold: 3, kids: ["paragraph"] }] },
      { fold: 2, kids: ["paragraph"] },
      { fold: 1, kids: ["paragraph"] },
    ]);
  });
  it("コードブロックの中の # は見出しにしない", () => {
    const md = "## 手順\n\n```sh\n# コメント\necho hi\n```\n\n終わり\n";
    expect(shape(groupSections(fromMarkdown(md).children as any))).toEqual([{ fold: 2, kids: ["code", "paragraph"] }]);
  });
  it("見出しがなければそのまま", () => {
    expect(shape(groupSections(fromMarkdown("a\n\nb\n").children as any))).toEqual(["paragraph", "paragraph"]);
  });
  it("節は details として描く", () => {
    const [sec] = groupSections(fromMarkdown("## a\n\nb\n").children as any);
    expect(sec.data).toEqual({ hName: "details", hProperties: { className: ["md-fold"], dataDepth: 2 } });
  });
});
