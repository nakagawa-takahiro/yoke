import { describe, expect, it } from "vitest";
import { focusModeOf, fuzzyMatch, normalKey, splitByIndices } from "./keymap";

const el = (tagName: string, extra: Partial<{ type: string; isContentEditable: boolean; inTerminal: boolean }> = {}) => ({
  tagName,
  type: extra.type,
  isContentEditable: extra.isContentEditable,
  closest: (sel: string) => (sel === ".xterm" && extra.inTerminal ? {} : null),
});

describe("focusModeOf", () => {
  it("文字入力欄はINSERT、端末はTERMINAL、それ以外はNORMAL", () => {
    expect(focusModeOf(null)).toBe("NORMAL");
    expect(focusModeOf(el("DIV"))).toBe("NORMAL");
    expect(focusModeOf(el("BUTTON"))).toBe("NORMAL");
    expect(focusModeOf(el("INPUT", { type: "text" }))).toBe("INSERT");
    expect(focusModeOf(el("INPUT", { type: "search" }))).toBe("INSERT");
    expect(focusModeOf(el("TEXTAREA"))).toBe("INSERT");
    expect(focusModeOf(el("SELECT"))).toBe("INSERT");
    expect(focusModeOf(el("DIV", { isContentEditable: true }))).toBe("INSERT");
    // xtermの入力はtextareaだが端末として扱う（j/k等を横取りしない）
    expect(focusModeOf(el("TEXTAREA", { inTerminal: true }))).toBe("TERMINAL");
  });
  it("チェックボックスなど文字を入力しない欄はNORMAL（j/kで一覧を移動できる）", () => {
    expect(focusModeOf(el("INPUT", { type: "checkbox" }))).toBe("NORMAL");
    expect(focusModeOf(el("INPUT", { type: "radio" }))).toBe("NORMAL");
  });
});

describe("normalKey", () => {
  it("j/k・矢印で移動、G で末尾、gg で先頭", () => {
    expect(normalKey("j", null).action).toEqual({ type: "move", delta: 1 });
    expect(normalKey("ArrowUp", null).action).toEqual({ type: "move", delta: -1 });
    expect(normalKey("G", null).action).toEqual({ type: "edge", to: "last" });
    const g = normalKey("g", null);
    expect(g.action.type).toBe("pending");
    expect(g.pending).toBe("g");
    expect(normalKey("g", "g").action).toEqual({ type: "edge", to: "first" });
  });
  it("g に続くキーで画面へ移動し、知らないキーは何もしない", () => {
    expect(normalKey("d", "g").action).toEqual({ type: "go", screen: "dashboard" });
    expect(normalKey(",", "g").action).toEqual({ type: "go", screen: "settings" });
    const none = normalKey("x", "g");
    expect(none.action.type).toBe("none");
    expect(none.pending).toBeNull();
  });
  it("Enter/o/l で開く、/ で検索、: でコマンド、? でキー一覧", () => {
    for (const k of ["Enter", "o", "l"]) expect(normalKey(k, null).action.type).toBe("open");
    expect(normalKey("/", null).action.type).toBe("search");
    expect(normalKey(":", null).action.type).toBe("command");
    expect(normalKey("?", null).action.type).toBe("help");
    expect(normalKey("a", null).action.type).toBe("none");
  });
  it("f でヒント、g f はエージェントの画面のまま", () => {
    expect(normalKey("f", null).action.type).toBe("hints");
    expect(normalKey("f", "g").action).toEqual({ type: "go", screen: "profiles" });
  });
});

describe("fuzzyMatch", () => {
  it("空の検索はすべてに一致する", () => {
    expect(fuzzyMatch("", "ダッシュボード")).toEqual({ score: 0, indices: [] });
  });
  it("部分文字列と部分列（fzf風）に一致し、無関係な文字列には一致しない", () => {
    expect(fuzzyMatch("ログイン", "ログイン不具合の修正")?.indices).toEqual([0, 1, 2, 3]);
    expect(fuzzyMatch("lgn", "login-session")?.indices).toEqual([0, 2, 4]);
    expect(fuzzyMatch("xyz", "login-session")).toBeNull();
  });
  it("連続一致・語頭一致を散らばった一致より高く評価する", () => {
    const exact = fuzzyMatch("ses", "fix/login-session")!.score;
    const scattered = fuzzyMatch("ses", "settings-sync")!.score;
    expect(exact).toBeGreaterThan(scattered);
    const head = fuzzyMatch("split", "split-row")!.score;
    const mid = fuzzyMatch("split", "resplit")!.score;
    expect(head).toBeGreaterThan(mid);
  });
  it("空白区切りの語はすべて含まれる必要がある（順不同）", () => {
    expect(fuzzyMatch("修正 ログイン", "ログイン不具合の修正")).not.toBeNull();
    expect(fuzzyMatch("修正 検索", "ログイン不具合の修正")).toBeNull();
  });
  it("大文字小文字を区別しない", () => {
    expect(fuzzyMatch("CLAUDE", "Claude Code")).not.toBeNull();
  });
});

describe("splitByIndices", () => {
  it("一致した位置ごとにまとめて区切る", () => {
    expect(splitByIndices("abcd", [1, 2])).toEqual([
      { text: "a", hit: false },
      { text: "bc", hit: true },
      { text: "d", hit: false },
    ]);
  });
});
