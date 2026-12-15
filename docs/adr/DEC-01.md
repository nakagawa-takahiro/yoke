---
status: accepted
date: 2026-11-25
---

# DEC-01：アプリ名・識別子の確定

## Context and Problem Statement

ユーザー指示。crates.ioの `yoke`（ICU依存）と名前が衝突するため、パッケージ名だけ変えた

## Decision Outcome

アプリ名を **yoke** に確定。bundle ID `app.yoke.desktop`、補助バイナリ `yoke-bridge`、managed blockマーカー `<!-- yoke:begin ID -->` / `<!-- yoke:end ID -->`。Cargoのパッケージ名は `yoke-app`（バイナリ名は `yoke`）

## More Information

- 関連：ADR-01（[初期仕様の判断](../13-decisions-and-open-questions.md#初期仕様の判断履歴)）
