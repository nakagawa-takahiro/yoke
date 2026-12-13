import { describe, expect, it } from "vitest";
import { editorLabel } from "./editorName";

describe("editorLabel", () => {
  it("見つかった実行ファイルの名前を使う", () => {
    expect(editorLabel({ available: true, path: "/opt/homebrew/bin/nvim", setting: "nvim" })).toBe("nvim");
    expect(editorLabel({ available: true, path: "~/bin/vim", setting: "/Users/a/bin/vim" })).toBe("vim");
  });
  it("見つからないときは設定値の名前、それもなければ「エディタ」", () => {
    expect(editorLabel({ available: false, setting: "/usr/local/bin/hx" })).toBe("hx");
    expect(editorLabel({ available: false, setting: "" })).toBe("エディタ");
    expect(editorLabel(null)).toBe("エディタ");
  });
});
