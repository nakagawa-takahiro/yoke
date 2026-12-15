---
status: accepted
date: 2026-11-25
---

# DEC-19：スキルの無効化

## Context and Problem Statement

公式文書の仕組みに合わせる。原本は削除しない

## Decision Outcome

Codexは `~/.codex/config.toml` の `[[skills.config]] path=… enabled=false`（toml_editでコメント保持）。Claudeは `skillOverrides`（JSONを整形し直すため差分を必ず提示）。yokeが配置したコピーは削除せずアプリ管理領域へ移動
