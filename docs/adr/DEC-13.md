# DEC-13：Codexアカウント

- ステータス：採用
- 日付：2026-11-25

## 背景

`codex app-server generate-json-schema` で0.148.0のschemaを確認。

## 決定

読み取り専用app-serverをワンショットで起動し、`initialize`→`initialized`→`account/read`→`account/rateLimits/read`→`account/usage/read` のみ呼ぶ（許可リスト）。メールアドレスは保存せずhash（opaque subject）とマスク表示のみ。PTYとの紐付けは「未確認」と表示。自動更新は15分ごと

## 確認

**実機で取得**：5時間枠0%・7日枠27%
