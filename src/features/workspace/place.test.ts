import { beforeAll, describe, expect, it } from "vitest";
import { setLang } from "../../shared/i18n";
import { placeName, placeOf, placeTip, shownBranches } from "./place";

beforeAll(() => setLang("ja"));

const row = {
  runId: "r1",
  projectId: "p1",
  projectName: "api",
  unitSlug: "login-fix",
  branch: "feat/b",
  branchRecorded: "yoke/a",
  cwd: "~/work/login-fix",
};

describe("place", () => {
  it("セッションの行から場所を作る。空の値は null", () => {
    expect(placeOf(row)).toEqual(row);
    expect(placeOf({ ...row, unitSlug: undefined, branch: "", branchRecorded: null, cwd: undefined })).toMatchObject({ unitSlug: null, branch: null, branchRecorded: null, cwd: null });
  });
  it("名前はプロジェクトと作業フォルダ", () => {
    expect(placeName(placeOf(row))).toBe("api / login-fix");
    expect(placeName({ projectName: "api", unitSlug: null })).toBe("api");
  });
  it("表示中のセッションのブランチを run ごとにまとめる", () => {
    expect(shownBranches([row, { ...row, runId: "r2", branch: "main", branchRecorded: undefined }])).toEqual({
      r1: { branch: "feat/b", branchRecorded: "yoke/a" },
      r2: { branch: "main", branchRecorded: null },
    });
  });
  it("ホバーには場所・ブランチ・作成時のブランチ（違うときだけ）", () => {
    expect(placeTip(placeOf(row))).toBe("~/work/login-fix\nブランチ: feat/b\n作成時: yoke/a");
    expect(placeTip(placeOf({ ...row, branchRecorded: null, cwd: null }))).toBe("api / login-fix\nブランチ: feat/b");
  });
});
