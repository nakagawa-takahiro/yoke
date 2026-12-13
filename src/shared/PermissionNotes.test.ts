import { describe, expect, it } from "vitest";
import { splitIssues } from "./PermissionNotes";

describe("splitIssues", () => {
  it("権限の注意とそれ以外を分け、errorは除く", () => {
    const r = splitIssues([
      { severity: "warning", message: "a", category: "permission" },
      { severity: "info", message: "b", category: "permission" },
      { severity: "warning", message: "c" },
      { severity: "error", message: "d" },
    ]);
    expect(r.permission.map((n) => n.message)).toEqual(["a", "b"]);
    expect(r.others.map((n) => n.message)).toEqual(["c"]);
  });
  it("未取得は空", () => expect(splitIssues(undefined)).toEqual({ permission: [], others: [] }));
});
