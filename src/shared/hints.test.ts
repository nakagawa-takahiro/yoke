import { describe, expect, it } from "vitest";
import { cycleIndex, dropWrappers, hintChar, hintHow, hintLabels, hintStep, HINT_CHARS } from "./hints";

describe("hintLabels", () => {
  it("26個までは1文字、ホームポジションから", () => {
    expect(hintLabels(0)).toEqual([]);
    expect(hintLabels(3)).toEqual(["a", "s", "d"]);
    expect(hintLabels(26)).toHaveLength(26);
    expect(new Set(hintLabels(26)).size).toBe(26);
  });

  it("27個以上はすべて2文字で、重複せず、ほかの記号の先頭にならない", () => {
    const ls = hintLabels(100);
    expect(ls.every((l) => l.length === 2)).toBe(true);
    expect(new Set(ls).size).toBe(100);
    expect(ls[0]).toBe("aa");
    expect(ls[1]).toBe("as");
    expect(ls[26]).toBe("sa");
    for (const a of ls) for (const b of ls) if (a !== b) expect(b.startsWith(a)).toBe(false);
  });

  it("677個以上は3文字", () => {
    const ls = hintLabels(HINT_CHARS.length ** 2 + 1);
    expect(ls.every((l) => l.length === 3)).toBe(true);
  });
});

describe("hintStep", () => {
  const ls = ["aa", "as", "sa"];
  it("1文字目で絞り、2文字目で決まる", () => {
    expect(hintStep(ls, "", "a")).toEqual({ type: "narrow", typed: "a" });
    expect(hintStep(ls, "a", "s")).toEqual({ type: "hit", index: 1 });
    expect(hintStep(ls, "", "s")).toEqual({ type: "narrow", typed: "s" });
  });
  it("合わない文字は none（打った分はそのまま）", () => {
    expect(hintStep(ls, "", "z")).toEqual({ type: "none" });
    expect(hintStep(ls, "s", "s")).toEqual({ type: "none" });
  });
  it("1文字の記号はすぐ決まる", () => {
    expect(hintStep(["a", "s"], "", "s")).toEqual({ type: "hit", index: 1 });
  });
});

describe("hintChar", () => {
  it("英字はそのまま小文字に", () => {
    expect(hintChar({ key: "a", code: "KeyA" })).toBe("a");
    expect(hintChar({ key: "S", code: "KeyS" })).toBe("s");
  });
  it("⌥で記号になった・かな配列などはキーの位置から", () => {
    expect(hintChar({ key: "å", code: "KeyA" })).toBe("a");
    expect(hintChar({ key: "ち", code: "KeyA" })).toBe("a");
  });
  it("英字でないキーは null", () => {
    expect(hintChar({ key: "1", code: "Digit1" })).toBeNull();
    expect(hintChar({ key: "Enter", code: "Enter" })).toBeNull();
  });
});

describe("hintHow", () => {
  it("⇧は⌘クリック、⌥は右クリックのメニュー", () => {
    expect(hintHow({ shiftKey: false, altKey: false })).toBe("click");
    expect(hintHow({ shiftKey: true, altKey: false })).toBe("new");
    expect(hintHow({ shiftKey: false, altKey: true })).toBe("menu");
  });
});

describe("cycleIndex", () => {
  it("端で反対側へ回る", () => {
    expect(cycleIndex(3, 2, 1)).toBe(0);
    expect(cycleIndex(3, 0, -1)).toBe(2);
    expect(cycleIndex(3, 1, 1)).toBe(2);
  });
  it("今の位置が分からなければ、次は先頭・前は末尾", () => {
    expect(cycleIndex(3, -1, 1)).toBe(0);
    expect(cycleIndex(3, -1, -1)).toBe(2);
  });
  it("空なら -1", () => {
    expect(cycleIndex(0, 0, 1)).toBe(-1);
  });
});

describe("dropWrappers", () => {
  const box = (width: number, height: number) => ({ left: 0, top: 0, width, height });
  it("ほぼ同じ大きさの中身があれば外側を除く", () => {
    expect(dropWrappers([box(100, 20), box(98, 20)], [[], [0]])).toEqual([1]);
  });
  it("中身が小さい（行の中のボタン）なら両方残す", () => {
    expect(dropWrappers([box(300, 24), box(24, 24)], [[], [0]])).toEqual([0, 1]);
  });
});
