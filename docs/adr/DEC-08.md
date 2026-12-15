---
status: accepted
date: 2026-11-25
---

# DEC-08：workspace trust

## Context and Problem Statement

実機で確認。検証ハーネスだけが一時フォルダに対して「Yes」を選ぶ

## Decision Outcome

2.1.248の信頼確認ダイアログは既定選択が「No, exit」。yokeは自動応答しない（ユーザーが端末で選ぶ）。誤ってEnterすると終了コード1で終了し、yokeは異常終了として注意事項に出す
