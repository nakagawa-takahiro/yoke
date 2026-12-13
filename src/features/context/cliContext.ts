// CLI が自分で読み込む文脈（DEC-74）。エージェントの「読み込む文脈」と、設定の「エージェントなしで読み込む文脈」（DEC-179）で使う。
import { tr } from "../../shared/i18n";

export type CliContext = "selected" | "project" | "all";

/** CLIが自分で読み込む文脈（DEC-74）。エージェントの既定は「選んだものだけ」 */
export const cliContexts = (): { value: string; label: string; hint: string }[] => [
  {
    value: "selected",
    label: tr("選んだものだけ", "Only what you select"),
    hint: tr("CLAUDE.md・個人とリポジトリの設定（スキル・プラグイン・hooks・許可）・MCPサーバー・auto memory を読み込みません。Claude Code に組み込みのスキルは残ります。コマンドの許可は「追加の引数」の --allowedTools で指定します", "Doesn't load CLAUDE.md, personal or repository settings (skills, plugins, hooks, permissions), MCP servers, or auto memory. Skills built into Claude Code remain. Allow commands with --allowedTools in Additional arguments"),
  },
  {
    value: "project",
    label: tr("リポジトリの設定も", "Repository settings too"),
    hint: tr("作業フォルダと親フォルダの CLAUDE.md・ルール、リポジトリの .claude の設定とスキルを読み込みます。ホームの ~/.claude/CLAUDE.md とルールも親フォルダとして読まれます。個人のスキル・プラグイン・hooks・MCPサーバー・auto memory は読み込みません", "Loads CLAUDE.md and rules in the working folder and its parent folders, plus the repository's .claude settings and skills. ~/.claude/CLAUDE.md and its rules also load as a parent folder. Doesn't load personal skills, plugins, hooks, MCP servers, or auto memory"),
  },
  { value: "all", label: tr("すべて", "Everything"), hint: tr("yoke から起動しないときと同じです（個人の設定・CLAUDE.md・MCP・auto memory を読み込みます）", "Same as starting without yoke (loads personal settings, CLAUDE.md, MCP, and auto memory)") },
];

/** エージェントなしの起動の既定（DEC-179）。サーバーの既定と揃える */
export const AGENTLESS_CLI_CONTEXT_DEFAULT: CliContext = "project";

/** 設定の値を読む。未設定・知らない値は既定 */
export function parseCliContext(v: unknown, fallback: CliContext = AGENTLESS_CLI_CONTEXT_DEFAULT): CliContext {
  return v === "selected" || v === "project" || v === "all" ? v : fallback;
}
