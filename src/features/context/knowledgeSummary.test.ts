import { describe, expect, it } from "vitest";
import { knowledgeSummary } from "./knowledgeSummary";
import { setLang } from "../../shared/i18n";

describe("knowledgeSummary", () => {
  it("groups by layer in order", () => {
    setLang("ja");
    expect(
      knowledgeSummary([
        { id: "a", title: "A", revision: 1, layer: "agent" },
        { id: "c", title: "C", revision: 2, layer: "common" },
        { id: "p", title: "P", revision: 3, layer: "project", delivery: "on_demand" },
      ]),
    ).toBe("共通: C r2 ／ プロジェクト: P r3（必要なとき） ／ エージェント: A r1");
    expect(knowledgeSummary([{ id: "x", title: "X", revision: 1 }])).toBe("エージェント: X r1");
  });
});
