# DEC-07：活動状態の対応

- ステータス：採用
- 日付：2026-11-25

## 背景

（記録なし）

## 決定

SessionStart→unknown（セッション開始）、UserPromptSubmit→working、PreToolUse/PostToolUse→working、PermissionRequest→awaiting_approval（同じtool_name＋tool_input hashのPreToolUseの`tool_use_id`に紐付け）、PostToolUse(同じtool_use_id)で解決、Notification `permission_prompt` は同じrunでPermissionRequestを一度も受信していない場合だけ補完（weak）、`idle_prompt`は状態不明時のみ入力待ち、Stop→response_finished、StopFailure→エラー注意、SessionEnd→unknown、プロセス終了で未解決の注意はstale

## 確認

**実機で確認**：`--permission-mode manual` でBash実行を依頼→`tool:toolu_…` IDの承認待ち→承認→応答終了。2.1.248の既定permission modeではWriteは承認なしで実行された
