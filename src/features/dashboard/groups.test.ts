import { describe, expect, it } from "vitest";
import { groupSessions, sessionGroup } from "./groups";

describe("セッションを状態でまとめる", () => {
  it("承認待ちが開いていれば、活動の値に関わらず対応待ち", () => {
    expect(sessionGroup({ processState: "running", activityState: "working", openApprovals: 1 })).toBe("attention");
  });
  it("稼働中で入力待ちなら対応待ち", () => {
    expect(sessionGroup({ processState: "running", activityState: "awaiting_input", openApprovals: 0 })).toBe("attention");
  });
  it("終わったプロセスの古い活動（承認待ち）では対応待ちにしない", () => {
    expect(sessionGroup({ processState: "exited", activityState: "awaiting_approval", openApprovals: 0 })).toBe("ended");
  });
  it("稼働中は状態不明でも稼働中", () => {
    expect(sessionGroup({ processState: "running", activityState: "unknown" })).toBe("live");
    expect(sessionGroup({ processState: "starting", activityState: null })).toBe("live");
  });
  it("失敗・切断は終了側", () => {
    expect(sessionGroup({ processState: "failed" })).toBe("ended");
    expect(sessionGroup({ processState: "lost" })).toBe("ended");
  });
  it("空のグループは出さず、対応待ち→稼働中→終了の順。グループ内の並びは保つ", () => {
    const rows = [
      { id: "a", processState: "exited" },
      { id: "b", processState: "running", activityState: "working" },
      { id: "c", processState: "running", openApprovals: 2 },
      { id: "d", processState: "running", activityState: "unknown" },
    ];
    const g = groupSessions(rows);
    expect(g.map((x) => x.group)).toEqual(["attention", "live", "ended"]);
    expect(g[1].rows.map((r) => r.id)).toEqual(["b", "d"]);
    expect(groupSessions([{ processState: "exited" }]).map((x) => x.group)).toEqual(["ended"]);
  });
});
