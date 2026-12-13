import { describe, expect, it } from "vitest";
import { branchCandidates, buildUnitRequest, emptyUnitDraft, normalizeSlug, setRepoChoice, toggleRepo } from "./unitDraft";

describe("テーマ作成の入力", () => {
  it("選んだ順にリポジトリを並べ、空のブランチは共通のブランチに任せる", () => {
    let d = emptyUnitDraft("E2Eテストのレビュー");
    d = toggleRepo(d, "careercloud/careercloud-unittest", true);
    d = toggleRepo(d, "careercloud/careercloudproductionmaster", true);
    d = setRepoChoice(d, "careercloud/careercloud-unittest", { branch: " feature/x ", detached: true });
    d = { ...d, slug: " e2e ", issues: "CC-1、CC-2 , ,CC-1" };
    const r = buildUnitRequest(d);
    expect(r.slug).toBe("e2e");
    expect(r.goal).toBe("E2Eテストのレビュー");
    expect(r.branch).toBeNull();
    expect(r.repos).toEqual([
      { repo: "careercloud/careercloud-unittest", branch: "feature/x", detached: true },
      { repo: "careercloud/careercloudproductionmaster", branch: null, detached: false },
    ]);
    expect(r.issues).toEqual(["CC-1", "CC-2", "CC-1"]);
  });

  it("選択を外すと順序からも消え、再選択では末尾に入る", () => {
    let d = emptyUnitDraft();
    d = toggleRepo(d, "a", true);
    d = toggleRepo(d, "b", true);
    d = setRepoChoice(d, "a", { branch: "x" });
    d = toggleRepo(d, "a", false);
    expect(d.order).toEqual(["b"]);
    expect(setRepoChoice(d, "a", { branch: "y" })).toBe(d);
    d = toggleRepo(d, "a", true);
    expect(d.order).toEqual(["b", "a"]);
    expect(d.repos.a.branch).toBe(""); // 外したときの指定は残さない
  });

  it("テーマの名前の入力補助", () => {
    expect(normalizeSlug("AI Scout/Strategy")).toBe("ai-scout-strategy");
    expect(normalizeSlug("-x日本語y")).toBe("xy");
    expect(normalizeSlug("a".repeat(80))).toHaveLength(64);
  });

  it("ブランチの候補は手元を先に、originだけのものはorigin/を外して重複させない", () => {
    expect(branchCandidates(["main", "feature/x"], ["origin/main", "origin/feature/y", "origin/HEAD"])).toEqual(["main", "feature/x", "feature/y"]);
  });
});
