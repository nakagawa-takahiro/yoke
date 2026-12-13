# DEC-16：WebView境界

- ステータス：採用
- 日付：2026-11-25

## 背景

実機で「Attempted to assign to readonly property」を確認して判断

## 決定

アプリ定義コマンドのみ（capabilityはevent listen等の最小限）。フォルダ/ファイル選択はRust側のネイティブダイアログで行い、rendererから任意パスを受け取らない。CSPを設定。`freezePrototype` は依存ライブラリ（`Foo.prototype.toString = …` 等）が例外を出すため無効化
