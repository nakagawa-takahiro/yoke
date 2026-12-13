# DEC-20：知識の受け渡し

- ステータス：採用（一部を [DEC-61](DEC-61.md) で変更）
- 日付：2026-11-25

## 背景

Codexに起動時注入の公式手段を確認できなかった

## 決定

Claudeはプロファイルで選んだ知識を `--append-system-prompt` でそのセッションだけに渡す（配置済み扱い、読込確認ではない）。CodexはAGENTS.mdへのmanaged block反映のみ
