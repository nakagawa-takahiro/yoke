# DEC-09：親セッションの環境変数

- ステータス：採用
- 日付：2026-11-25

## 背景

開発中に親セッションの変数が漏れることを確認したため

## 決定

yoke自体がClaude Codeのセッション内（ターミナル等）から起動された場合に備え、`CLAUDECODE`・`CLAUDE_CODE_SESSION_ID`・`CLAUDE_CODE_MESSAGING_*` 等の親セッション固有の変数を子CLIへ渡さない（`PARENT_SESSION_ENV`）。`CLAUDE_CODE_USE_BEDROCK` 等のユーザー設定は渡す
