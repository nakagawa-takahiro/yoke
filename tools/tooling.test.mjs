import test from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, existsSync, mkdtempSync, mkdirSync, readFileSync, rmSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { anchors, validateMarkdown } from "./check-markdown.mjs";
import { extractCommands } from "./lib/doc-model.mjs";
import { validateDecisions } from "./lib/decisions.mjs";
import { developmentEnv } from "../scripts/dev.mjs";
import { inspectPublicSource, isExcluded, isForbidden, sourceFiles } from "./lib/public-source.mjs";

test("Tauri arguments exclude injected state and preserve nested Option/Vec", () => {
  const source = `command!(example(state_id: String, files: Option<Vec<String>>) |core| core.call());
#[tauri::command(async)]
fn native(app: AppHandle, state: State<'_, AppState>, on_output: Channel<InvokeResponseBody>) -> Cmd {}
tauri::generate_handler![example, native]`;
  const commands = extractCommands(source);
  assert.deepEqual(commands[0].args.map((a) => [a.name, a.optional]), [["stateId", false], ["files", true]]);
  assert.deepEqual(commands[1].args.map((a) => a.name), ["onOutput"]);
  assert.throws(() => extractCommands(source.replace("example, native]", "missing]")), /no parsed signature/);
});

test("heading slugs include Japanese, inline code, and duplicate suffixes", () => {
  assert.deepEqual([...anchors("# ER図\n## `run_id` と保存\n## 重複\n## 重複\n")], ["er図", "run_id-と保存", "重複", "重複-1"]);
});

test("links check reference-style URLs, missing headings, paths, and source lines", () => {
  const root = mkdtempSync(join(tmpdir(), "yoke-markdown-test-"));
  try {
    writeFileSync(join(root, "README.md"), "# Page\n[ok][ref]\n[bad](other.md#missing)\n[escape](../outside.md)\n[line](source.rs#L90)\n\n[ref]: other.md#存在\n");
    writeFileSync(join(root, "other.md"), "# 存在\n");
    writeFileSync(join(root, "source.rs"), "fn main() {}\n");
    mkdirSync(join(root, ".private"));
    writeFileSync(join(root, ".private/ignored.md"), "[private](missing.md)");
    const result = validateMarkdown(root);
    assert.equal(result.links, 1);
    assert.equal(result.failures.length, 3);
    assert.ok(result.failures.some((s) => s.includes("heading does not exist")));
    assert.ok(result.failures.some((s) => s.includes("escapes the repository")));
    assert.ok(result.failures.some((s) => s.includes("source line does not exist")));
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test("decision records follow MADR, link amends both ways, and match the list (DEC-201)", () => {
  const root = mkdtempSync(join(tmpdir(), "yoke-decisions-test-"));
  const record = (id, meta, headings = ["Context and Problem Statement", "Decision Outcome"]) =>
    `---\n${meta}\n---\n\n# ${id}：題名\n\n${headings.map((h) => `## ${h}\n\n本文\n`).join("\n")}`;
  try {
    mkdirSync(join(root, "docs/adr"), { recursive: true });
    const row = (id, date) => `| [${id}](adr/${id}.md) | 題名 | ${date} |`;
    writeFileSync(join(root, "docs/13-decisions-and-open-questions.md"), [row("DEC-1", "2026-12-01"), row("DEC-2", "2026-12-03")].join("\n") + "\n");
    writeFileSync(join(root, "docs/adr/DEC-1.md"), record("DEC-1", "status: accepted\ndate: 2026-12-01\namended-by: [DEC-2]"));
    writeFileSync(join(root, "docs/adr/DEC-2.md"), record("DEC-2", "status: accepted\ndate: 2026-12-02\namends: [DEC-1]"));
    assert.deepEqual(validateDecisions(root).failures, ["docs/13: DEC-2 の日付 2026-12-03 がファイル（2026-12-02）と違う"]);
    writeFileSync(join(root, "docs/adr/DEC-1.md"), record("DEC-1", "status: adopted\ndate: 2026-12-01", ["Decision Outcome", "Context and Problem Statement", "背景"]));
    writeFileSync(join(root, "docs/adr/DEC-3.md"), record("DEC-3", "status: superseded by DEC-9\ndate: 2026-12-03"));
    const failures = validateDecisions(root).failures.join("\n");
    assert.match(failures, /DEC-1: status が不正/);
    assert.match(failures, /DEC-1: 見出しの順が違う/);
    assert.match(failures, /DEC-1: MADR にない見出し: ## 背景/);
    assert.match(failures, /DEC-1: amended-by に DEC-2 を足す/);
    assert.match(failures, /DEC-3: superseded by の DEC-9 がない/);
    assert.match(failures, /docs\/13: DEC-3 の行がない/);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test("development data is isolated and a relative override is rejected", () => {
  assert.equal(developmentEnv("/checkout", {}).YOKE_DATA_DIR, "/checkout/.dev-data");
  assert.equal(developmentEnv("/checkout", { YOKE_DATA_DIR: "/custom/data" }).YOKE_DATA_DIR, "/custom/data");
  assert.throws(() => developmentEnv("/checkout", { YOKE_DATA_DIR: "relative" }), /absolute path/);
});

test("public snapshots reject private exports and credentials without copying private caches", () => {
  const root = mkdtempSync(join(tmpdir(), "yoke-public-test-"));
  try {
    mkdirSync(join(root, ".private"));
    writeFileSync(join(root, ".private/secret.md"), "private");
    mkdirSync(join(root, "tools/__pycache__"), { recursive: true });
    writeFileSync(join(root, "tools/__pycache__/test.pyc"), "cache");
    writeFileSync(join(root, "README.md"), "example credential: " + "sk-" + "a".repeat(32));
    assert.deepEqual(sourceFiles(root), ["README.md"]);
    assert.ok(inspectPublicSource(root).some((s) => s.includes("possible credential")));
    assert.ok(inspectPublicSource(root).some((s) => s.includes("required public documentation")));
    assert.ok(isForbidden("docs/reports/session-logs/raw.jsonl"));
    assert.ok(isForbidden(".env"));
    assert.ok(isForbidden("config/.env.production"));
    assert.ok(isExcluded("tools/__pycache__/cache.pyc"));
    assert.ok(!isForbidden("examples/events.jsonl"));
    writeFileSync(join(root, "settings"), "token=" + "ghp_" + "b".repeat(36));
    assert.ok(inspectPublicSource(root).some((s) => s.startsWith("settings: possible credential")));
    symlinkSync(join(root, "missing-target"), join(root, "dangling-link"));
    assert.ok(sourceFiles(root).includes("dangling-link"));
    assert.ok(inspectPublicSource(root).some((s) => s.includes("non-regular source file")));
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test("public export archives contain exactly the manifest files and preserve executables", () => {
  const root = mkdtempSync(join(tmpdir(), "yoke-export-test-"));
  const tools = dirname(fileURLToPath(import.meta.url));
  try {
    mkdirSync(join(root, "tools/lib"), { recursive: true });
    copyFileSync(join(tools, "export-public.mjs"), join(root, "tools/export-public.mjs"));
    copyFileSync(join(tools, "lib/public-source.mjs"), join(root, "tools/lib/public-source.mjs"));
    for (const file of ["LICENSE", "README.md", "README.en.md", "CONTRIBUTING.md", "SECURITY.md", "THIRD_PARTY_NOTICES.md"]) writeFileSync(join(root, file), "# Example\n");
    const script = join(root, "example.sh");
    writeFileSync(script, "#!/bin/sh\nexit 0\n");
    chmodSync(script, 0o755);
    if (process.platform === "darwin") execFileSync("xattr", ["-w", "com.yoke.export-test", "private metadata", script]);
    mkdirSync(join(root, ".private"));
    writeFileSync(join(root, ".private/private.txt"), "private\n");
    execFileSync(process.execPath, [join(root, "tools/export-public.mjs")], { cwd: root });
    const destination = join(root, ".public/yoke");
    const archive = destination + ".tar.gz";
    const manifest = JSON.parse(readFileSync(destination + ".source-manifest.json", "utf8"));
    // macOS tar can hide AppleDouble metadata while listing. Read the physical
    // members with Python's independent standard-library reader instead.
    const members = JSON.parse(execFileSync("python3", ["-c",
      "import json,sys,tarfile; t=tarfile.open(sys.argv[1]); print(json.dumps([{'path':m.name.removeprefix('./'),'mode':m.mode} for m in t.getmembers()]))", archive], { encoding: "utf8" }));
    const names = members.map((row) => row.path).sort();
    assert.deepEqual(names, manifest.files.map((row) => row.path).sort());
    assert.equal(manifest.historyIncluded, false);
    assert.ok(!existsSync(join(destination, ".git")));
    assert.ok(!names.some((name) => name.startsWith(".private/")));
    assert.equal(statSync(join(destination, "example.sh")).mode & 0o777, 0o755);
    assert.equal(members.find((row) => row.path === "example.sh").mode, 0o755);
    assert.equal(createHash("sha256").update(readFileSync(archive)).digest("hex"), manifest.archiveSha256);
  } finally { rmSync(root, { recursive: true, force: true }); }
});
