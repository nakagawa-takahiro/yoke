---
status: accepted
date: 2026-11-25
---

# DEC-14：参照SQLからの変更

## Context and Problem Statement

実装で必要な状態を整合性制約付きで持つため。JSON列へ押し込まない

## Decision Outcome

追加：registered_executables、run_gauges、quarantined_events、replay_watermarks、quota_snapshots、quota_notifications、skill_sources、plans、profile_revisions、price_entries、write_journal。daily_rollupsは（series, timezone, day）で保持
