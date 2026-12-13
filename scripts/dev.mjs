// 開発起動はチェックアウト専用の保存先を使う。配布アプリの保存先には接続しない。
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

export function developmentEnv(base, env = process.env) {
  const configured = env.YOKE_DATA_DIR;
  if (configured && !isAbsolute(configured)) throw new Error("YOKE_DATA_DIR must be an absolute path / 絶対パスを指定してください");
  return { ...env, YOKE_DATA_DIR: configured || join(base, ".dev-data") };
}

export async function runDevelopment(args = process.argv.slice(2)) {
  const env = developmentEnv(root);
  if (args.includes("--print-data-dir")) {
    console.log(env.YOKE_DATA_DIR);
    return;
  }
  mkdirSync(env.YOKE_DATA_DIR, { recursive: true, mode: 0o700 });
  console.log(`Development data / 開発用データ: ${env.YOKE_DATA_DIR}`);
  const cli = join(root, "node_modules/@tauri-apps/cli/tauri.js");
  const child = spawn(process.execPath, [cli, "dev", ...args], { cwd: root, env, stdio: "inherit" });
  // 端末のシグナルはプロセス群にも届く。明示転送して二重に送らない。
  child.on("error", (error) => { console.error(error.message); process.exitCode = 1; });
  child.on("exit", (code, signal) => { process.exitCode = code ?? (signal ? 1 : 0); });
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  runDevelopment().catch((error) => { console.error(error.message); process.exitCode = 1; });
}
