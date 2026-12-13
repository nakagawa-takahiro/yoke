import { beforeEach, describe, expect, it } from "vitest";
import { sameFields, useDrafts } from "./drafts";

describe("下書きの保持", () => {
  beforeEach(() => useDrafts.setState({ drafts: {}, view: {} }));

  it("画面を離れても下書きと選択状態が残り、破棄で消える", () => {
    const st = useDrafts.getState();
    st.put("knowledge:k1", { value: { title: "A", body: "追記" }, baseRevision: 3, baseHash: "h3", label: "A", screen: "knowledge" });
    st.setView("knowledge.sel", "k1");
    // 画面の再マウント（別画面へ移動して戻る）はストアを作り直さない
    const again = useDrafts.getState();
    expect(again.drafts["knowledge:k1"].value.body).toBe("追記");
    expect(again.drafts["knowledge:k1"].baseHash).toBe("h3");
    expect(again.view["knowledge.sel"]).toBe("k1");
    again.drop("knowledge:k1");
    expect(useDrafts.getState().drafts["knowledge:k1"]).toBeUndefined();
  });

  it("同じ値の選択状態では更新しない（不要な再描画を起こさない）", () => {
    const st = useDrafts.getState();
    st.setView("skills.sel", "s1");
    const before = useDrafts.getState().view;
    st.setView("skills.sel", "s1");
    expect(useDrafts.getState().view).toBe(before);
  });

  it("フォームの比較はキーの順序に依存せず、配列・入れ子も値で比べる", () => {
    expect(sameFields({ a: 1, b: "x" }, { b: "x", a: 1 })).toBe(true);
    expect(sameFields({ ids: ["a", "b"] }, { ids: ["a", "b"] })).toBe(true);
    expect(sameFields({ ids: ["a", "b"] }, { ids: ["b", "a"] })).toBe(false);
    expect(sameFields({ cfg: { model: null, x: { y: 1 } } }, { cfg: { x: { y: 1 }, model: null } })).toBe(true);
    expect(sameFields({ body: "a" }, { body: "a ", })).toBe(false);
    expect(sameFields({ a: 1 }, null)).toBe(false);
  });
});
