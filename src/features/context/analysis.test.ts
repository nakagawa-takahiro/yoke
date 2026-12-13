import { describe, expect, it } from "vitest";
import { addText, breakdownBar, fmtTick, cacheHitPct, chartTop, deltaTone, fmtDelta, nearestStep, stepChart, yTicks } from "./analysis";

describe("context analysis view", () => {
  it("stretches the chart up to the guide only when it is near", () => {
    // 153k の会話で目安 200k：目安まで広げて線を出す（あとどれだけ余裕があるかが見える）
    expect(chartTop(153_000, 200_000)).toEqual({ top: 216_000, guide: true });
    // 5k の会話で目安 200k：広げると平らになるので出さない
    expect(chartTop(5_000, 200_000)).toEqual({ top: 5_750, guide: false });
    expect(chartTop(150_000, 0).guide).toBe(false);
  });

  it("picks round ticks below the top", () => {
    expect(yTicks(216_000)).toEqual([100_000, 200_000]);
    expect(yTicks(5_750)).toEqual([2_000, 4_000]);
    expect(yTicks(0)).toEqual([]);
    expect([fmtTick(100_000), fmtTick(2_500), fmtTick(2_000_000)]).toEqual(["100k", "2.5k", "2.00M"]);
    expect(yTicks(216_000).every((t) => t < 216_000)).toBe(true);
  });

  it("breaks the line after a compaction and marks the boundary", () => {
    const steps = [
      { tokens: 10, afterCompact: false },
      { tokens: 90, afterCompact: false },
      { tokens: 20, afterCompact: true },
      { tokens: 30, afterCompact: false },
    ];
    const c = stepChart(steps, 30, 10, 100);
    expect(c.d).toBe("M0.0 9.0 L10.0 1.0 M20.0 8.0 L30.0 7.0");
    expect(c.compactX).toEqual([15]);
    expect(stepChart(steps.slice(0, 1), 30, 10, 100).d).toBe("");
  });

  it("maps the pointer to the nearest response", () => {
    expect(nearestStep(5, 0)).toBe(0);
    expect(nearestStep(5, 0.49)).toBe(2);
    expect(nearestStep(5, 1.4)).toBe(4);
    expect(nearestStep(0, 0.5)).toBeNull();
  });

  it("splits the bar by share", () => {
    const b = breakdownBar([
      { kind: "start", tokens: 30 },
      { kind: "toolResult", tokens: 70 },
    ]);
    expect(b.map((x) => x.ratio)).toEqual([0.3, 0.7]);
    expect(breakdownBar([])).toEqual([]);
  });

  it("shows cache hits, growth and additions", () => {
    expect(cacheHitPct({ read: 90, write: 5, uncached: 5, output: 1, steps: 1 })).toBe(90);
    expect(cacheHitPct({ read: 0, write: 0, uncached: 0, output: 0, steps: 0 })).toBeNull();
    expect(fmtDelta(12_300)).toBe("+12.3k");
    expect(fmtDelta(null)).toBe("—");
    expect([deltaTone(1_000), deltaTone(5_000), deltaTone(25_000), deltaTone(null)]).toEqual(["", "warn", "high", ""]);
    expect(addText({ kind: "toolResult", tool: "Bash", label: "cargo test", tokens: 1 })).toContain("cargo test");
    expect(addText({ kind: "cli", label: "スキルの一覧", tokens: 1 })).toBe("スキルの一覧");
  });
});
