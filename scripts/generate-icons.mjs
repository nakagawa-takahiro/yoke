// 編集用SVGから、既存のデスクトップ向けアイコン一式を再生成する。
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const iconDir = join(root, "src-tauri", "icons");
const output = mkdtempSync(join(tmpdir(), "yoke-icons-"));

try {
  execFileSync(process.execPath, [
    join(root, "node_modules", "@tauri-apps", "cli", "tauri.js"),
    "icon", join(root, "design", "app-icon.svg"), "--output", output,
  ], { cwd: root, stdio: "inherit" });

  // Tauriが生成するモバイル用の画像は取り込まない。
  const icons = readdirSync(iconDir).filter((name) => /\.(png|icns|ico)$/.test(name));
  for (const name of icons) copyFileSync(join(output, name), join(iconDir, name));
  console.log(`Updated ${icons.length} desktop icons from design/app-icon.svg`);
} finally {
  rmSync(output, { recursive: true, force: true });
}
