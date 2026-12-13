import { describe, expect, it } from "vitest";
import { buildPattern, countLabel, findAll, hasMatch, step } from "./match";

const plain = { caseSensitive: false, regex: false };

describe("検索の一致", () => {
  it("記号をそのまま探し、大文字小文字は指定したときだけ区別する", () => {
    const p = buildPattern("a.b(", plain)!;
    expect(findAll("A.b( axb( a.B(", p)).toEqual([
      [0, 4],
      [10, 14],
    ]);
    expect(findAll("A.b( a.b(", buildPattern("a.b(", { caseSensitive: true, regex: false })!)).toEqual([[5, 9]]);
  });
  it("日本語", () => {
    expect(findAll("検索して検索する", buildPattern("検索", plain)!)).toEqual([
      [0, 2],
      [4, 6],
    ]);
  });
  it("正規表現：行頭・行末は行ごと。書きかけは null、空の一致は数えない", () => {
    expect(findAll("foo1\nfoo2", buildPattern("^foo\\d$", { caseSensitive: false, regex: true })!)).toHaveLength(2);
    expect(buildPattern("(", { caseSensitive: false, regex: true })).toBeNull();
    expect(findAll("bbb", buildPattern("a*", { caseSensitive: false, regex: true })!)).toEqual([]);
    expect(buildPattern("", plain)).toBeNull();
  });
  it("上限で打ち切る", () => {
    expect(findAll("aaaa", buildPattern("a", plain)!, 2)).toHaveLength(2);
    expect(hasMatch("xa", buildPattern("A", plain)!)).toBe(true);
    expect(hasMatch(null, buildPattern("a", plain)!)).toBe(false);
  });
  it("次／前は端で折り返す", () => {
    expect(step(-1, 3, 1)).toBe(0);
    expect(step(-1, 3, -1)).toBe(2);
    expect(step(2, 3, 1)).toBe(0);
    expect(step(0, 3, -1)).toBe(2);
    expect(step(0, 0, 1)).toBe(-1);
  });
  it("件数の表示", () => {
    expect(countLabel(0, 3, false)).toBe("1/3");
    expect(countLabel(-1, 0, false)).toBe("–/0");
    expect(countLabel(4, 1000, true)).toBe("5/1000+");
  });
});
