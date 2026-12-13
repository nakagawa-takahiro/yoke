# DEC-03：依存の版

- ステータス：採用
- 日付：2026-11-25

## 背景

実際にビルド・テストが通る組合せ

## 決定

`.node-version`=24.4.1、`rust-toolchain.toml`=1.100.0。Tauri 2.12（3.0はalphaのため不採用）、React 19.3、Vite 8.3、TypeScript 7.0.2、@xterm/xterm 6.0、rusqlite 0.37（bundled、FTS5 trigram）、portable-pty 0.9、opentelemetry-proto 0.31
