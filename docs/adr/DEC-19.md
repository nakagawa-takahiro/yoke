# DEC-19：スキルの無効化

- ステータス：採用
- 日付：2026-11-25

## 背景

公式文書の仕組みに合わせる。原本は削除しない

## 決定

Codexは `~/.codex/config.toml` の `[[skills.config]] path=… enabled=false`（toml_editでコメント保持）。Claudeは `skillOverrides`（JSONを整形し直すため差分を必ず提示）。yokeが配置したコピーは削除せずアプリ管理領域へ移動
