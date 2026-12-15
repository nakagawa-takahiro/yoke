---
status: accepted
date: 2026-11-25
---

# DEC-15：外部変更の検知

## Context and Problem Statement

実装の単純さと確実性を優先

## Decision Outcome

登録した知識ファイルを5秒ごとにmtime→hashで確認（FSEventsは不使用）。保存直前にもhashを再確認
