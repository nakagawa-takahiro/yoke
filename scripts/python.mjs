// ローカルのvenv、明示指定、PATHの順でPythonを解決する。
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const local = join(root, ".venv/bin/python3");
const executable = process.env.YOKE_PYTHON || (existsSync(local) ? local : "python3");
const result = spawnSync(executable, process.argv.slice(2), { cwd: root, stdio: "inherit" });
if (result.error) console.error(result.error.message);
process.exitCode = result.status ?? 1;
