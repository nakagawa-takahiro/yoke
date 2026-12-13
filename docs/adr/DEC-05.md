# DEC-05：status line

- ステータス：採用
- 日付：2026-11-25

## 背景

docs/05の既存status line保護

## 決定

既存のstatusLineがある場合は、bridgeが同じstdinを `/bin/sh -c "$YOKE_STATUSLINE_COMMAND"` に渡して表示を保つ（コマンド文字列は補間しない）。「連携しない」も選べる
