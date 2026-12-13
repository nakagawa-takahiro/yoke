import { describe, expect, it } from "vitest";
import { accelerator, hotkeyAction, hotkeyLabel } from "./hotkey";

const key = (code: string, mods: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>> = {}) => ({ code, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...mods });

describe("どこからでも yoke を呼ぶキー", () => {
  it("修飾キーの順を揃えて保存の形にする。修飾キーだけのときは待つ", () => {
    expect(accelerator(key("KeyY", { metaKey: true, ctrlKey: true, shiftKey: true, altKey: true }))).toBe("Ctrl+Alt+Shift+Cmd+KeyY");
    expect(accelerator(key("Space", { altKey: true }))).toBe("Alt+Space");
    expect(accelerator(key("F13"))).toBe("F13");
    for (const c of ["AltLeft", "MetaRight", "ShiftLeft", "ControlLeft", "CapsLock", ""]) expect(accelerator(key(c, { altKey: true }))).toBeNull();
  });
  it("表示", () => {
    expect(hotkeyLabel("")).toBe("");
    expect(hotkeyLabel("Alt+Space")).toBe("⌥Space");
    expect(hotkeyLabel("Ctrl+Alt+Shift+Cmd+KeyY")).toBe("⌃⌥⇧⌘Y");
    expect(hotkeyLabel("Alt+Digit1")).toBe("⌥1");
    expect(hotkeyLabel("Alt+Backquote")).toBe("⌥`");
    expect(hotkeyLabel("F13")).toBe("F13");
  });
});

describe("押したときの行き先", () => {
  it("対応待ちがなければ、表示と非表示を切り替える", () => {
    expect(hotkeyAction([], "a", false)).toBe("stay");
    expect(hotkeyAction([], "a", true)).toBe("hide");
    expect(hotkeyAction([], null, true)).toBe("hide");
  });
  it("対応待ちがあれば移る。押すたびに次へ", () => {
    expect(hotkeyAction(["a", "b"], null, false)).toEqual({ go: "a" });
    expect(hotkeyAction(["a", "b"], "x", true)).toEqual({ go: "a" });
    expect(hotkeyAction(["a", "b"], "a", true)).toEqual({ go: "b" });
    expect(hotkeyAction(["a", "b"], "b", true)).toEqual({ go: "a" });
  });
  it("見ているものしか待っていないとき：呼び出しでは見せ、前面なら隠す", () => {
    expect(hotkeyAction(["a"], "a", false)).toBe("stay");
    expect(hotkeyAction(["a"], "a", true)).toBe("hide");
    expect(hotkeyAction(["a", "b"], "b", false)).toBe("stay");
  });
});
