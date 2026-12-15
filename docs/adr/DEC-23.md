---
status: accepted
date: 2026-11-25
---

# DEC-23：外部アプリで開く

## Context and Problem Statement

エディタを常駐させず、必要なときだけそのworktreeを開けるようにする。汎用のファイル/シェル実行APIは公開しない（docs/09）

## Decision Outcome

許可リスト（Cursor・VS Code・Windsurf・Zed・Sublime Text／ターミナル・iTerm・Ghostty・Warp／Finder）のアプリだけを、`/Applications`・`~/Applications`・`/System/Applications` で `.app/Contents` の存在を確かめて解決し、`/usr/bin/open -a <app> <path>`（引数配列）で起動する。rendererからは `run:`/`project:`/`worktree:` のIDとリポジトリ直下からの相対パスだけを受け取り、実パスはDBから解決して作業フォルダ内に限定（`..`・絶対パス・symlinkでの脱出は拒否）。既定アプリは設定 `defaultEditor`/`defaultTerminalApp`（空＝導入済みの先頭）。行番号指定は未対応
