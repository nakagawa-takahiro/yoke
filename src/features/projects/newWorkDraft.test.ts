import { describe, expect, it } from "vitest";
import { autoBranchName, planProblem, slugFromBranch, titleFromObjective } from "./newWorkDraft";

describe("slugFromBranch", () => {
  it("ブランチ名の / や大文字を、作業フォルダ名に使える形へ直す", () => {
    expect(slugFromBranch("fix/login-session")).toBe("fix-login-session");
    expect(slugFromBranch("Feature/ABC_123")).toBe("feature-abc_123");
    expect(slugFromBranch("  feat//search  ")).toBe("feat-search");
  });
  it("先頭は英数字にし、末尾の記号は落とす", () => {
    expect(slugFromBranch("-x/")).toBe("x");
    expect(slugFromBranch(".hidden.")).toBe("hidden");
  });
  it("日本語だけのブランチ名は空になる（名前の入力を求める）", () => {
    expect(slugFromBranch("ログイン修正")).toBe("");
  });
  it("長すぎる名前は60文字で切る", () => {
    expect(slugFromBranch("a".repeat(80)).length).toBe(60);
  });
});

describe("planProblem", () => {
  it("作れる計画・既存の作業フォルダを共有する計画は止めない", () => {
    expect(planProblem({ planId: "pl1", problems: [], repos: [{ problem: null }] })).toBeNull();
    expect(planProblem({ planId: null, sharedUnit: { id: "u1" }, problems: [], repos: [{ mode: "shared", problem: null }] })).toBeNull();
    expect(planProblem(null)).toBeNull();
  });
  it("全体の問題、リポジトリの問題の順に1件目を返す", () => {
    expect(planProblem({ planId: null, problems: ["…/x は既にあります"], repos: [{ problem: "b" }] })).toBe("…/x は既にあります");
    expect(planProblem({ planId: null, problems: [], repos: [{ problem: null }, { problem: "fix/a は …で開いています" }] })).toBe("fix/a は …で開いています");
  });
  it("計画IDも共有先もなければ止める", () => {
    expect(planProblem({ planId: null, problems: [], repos: [] })).toBe("作業フォルダを計画できませんでした");
  });
});

describe("titleFromObjective", () => {
  it("最初の空でない行を使い、Markdown の行頭記号を除く", () => {
    expect(titleFromObjective("\n\n## ログインの不具合を直す\n詳細…")).toBe("ログインの不具合を直す");
    expect(titleFromObjective("- READMEを整える")).toBe("READMEを整える");
    expect(titleFromObjective("1. 型エラーを直す")).toBe("型エラーを直す");
  });
  it("空なら空、長ければ60文字で切る（絵文字・日本語を途中で割らない）", () => {
    expect(titleFromObjective("  \n ")).toBe("");
    const long = "あ".repeat(70);
    expect(Array.from(titleFromObjective(long)).length).toBe(60);
  });
});

describe("autoBranchName", () => {
  const now = new Date(2026, 10, 28, 9, 5);
  it("タスク名の英数字から yoke/<名前> を作る", () => {
    expect(autoBranchName("Fix login session", new Set(), now)).toBe("yoke/fix-login-session");
    expect(autoBranchName("READMEを整える", new Set(), now)).toBe("yoke/readme");
  });
  it("英数字がなければ日時で名前を付ける", () => {
    expect(autoBranchName("ログインの不具合を直す", new Set(), now)).toBe("yoke/work-1128-0905");
  });
  it("既にある名前（手元・origin）とぶつかれば番号を付ける", () => {
    expect(autoBranchName("readme", new Set(["yoke/readme"]), now)).toBe("yoke/readme-2");
    expect(autoBranchName("readme", new Set(["origin/yoke/readme", "yoke/readme-2"]), now)).toBe("yoke/readme-3");
  });
});
