import { describe, expect, it } from "vitest";
import { literalOptionKey } from "./optionKey";

const ev = (p: Partial<Parameters<typeof literalOptionKey>[0]>) => ({ type: "keydown", code: "IntlYen", key: "\\", altKey: true, ctrlKey: false, metaKey: false, shiftKey: false, ...p });

describe("⌥ をメタキーにしたとき", () => {
  it("JISキーボードの ⌥¥ は、配列の文字（\\）のまま送る", () => {
    expect(literalOptionKey(ev({}), true)).toBe("\\");
    expect(literalOptionKey(ev({ key: "¥" }), true)).toBe("¥");
  });
  it("オフのとき・ほかのキー・ほかの修飾キーには手を出さない", () => {
    expect(literalOptionKey(ev({}), false)).toBeNull();
    expect(literalOptionKey(ev({ code: "KeyF", key: "ƒ" }), true)).toBeNull();
    expect(literalOptionKey(ev({ code: "Backslash" }), true)).toBeNull();
    expect(literalOptionKey(ev({ altKey: false, key: "¥" }), true)).toBeNull();
    expect(literalOptionKey(ev({ ctrlKey: true }), true)).toBeNull();
    expect(literalOptionKey(ev({ metaKey: true }), true)).toBeNull();
    expect(literalOptionKey(ev({ shiftKey: true, key: "|" }), true)).toBeNull();
    expect(literalOptionKey(ev({ key: "Dead" }), true)).toBeNull();
    expect(literalOptionKey(ev({ type: "keypress" }), true)).toBeNull();
  });
});
