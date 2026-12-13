import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

export const diagramConfig = {
  startOnLoad: false, securityLevel: "strict", theme: "neutral", deterministicIds: true,
  fontFamily: "Arial, Hiragino Sans, Noto Sans CJK JP, sans-serif",
  flowchart: { htmlLabels: false },
};

export function diagramSources(root) {
  const dir = join(root, "docs/diagrams");
  return readdirSync(dir).filter((name) => name.endsWith(".mmd")).sort().map((name) => ({
    name: name.slice(0, -4), source: readFileSync(join(dir, name), "utf8"),
  }));
}

export function diagramHash(source, version) {
  return createHash("sha256").update(JSON.stringify({ format: 2, source, version, config: diagramConfig })).digest("hex");
}
