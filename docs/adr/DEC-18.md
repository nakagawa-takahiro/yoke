# DEC-18：worktree

- ステータス：採用
- 日付：2026-11-25

## 背景

AC-13

## 決定

作成先はアプリ管理ディレクトリ（`~/Library/Application Support/app.yoke.desktop/real/worktrees/…`）に限定。削除は `git worktree remove`（--forceなし）で、稼働中run・変更・未追跡があれば事前に止める。ブランチは削除しない
