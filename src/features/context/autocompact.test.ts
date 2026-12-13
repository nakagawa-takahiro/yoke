import { describe, expect, it } from "vitest";
import { autocompactChoices, autocompactLabel } from "./autocompact";

describe("autocompact", () => {
  it("labels zero as the CLI default", () => {
    expect(autocompactLabel(0)).toMatch(/CLI/);
    expect(autocompactLabel(null)).toMatch(/CLI/);
    expect(autocompactLabel(200_000)).toContain("200.0k");
  });
  it("keeps a custom value among the choices", () => {
    expect(autocompactChoices(null)).toEqual([100_000, 150_000, 200_000, 300_000, 500_000]);
    expect(autocompactChoices(250_000)).toEqual([100_000, 150_000, 200_000, 250_000, 300_000, 500_000]);
  });
});
