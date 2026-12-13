# DEC-02：リポジトリ構成

- ステータス：採用
- 日付：2026-11-25

## 背景

READMEの「このフォルダをリポジトリルートにする」に従う。コアをTauri非依存にして `cargo test` で検証できるようにした

## 決定

仕様パッケージを `yoke/` 直下へ移し、そこをリポジトリルートにした。Rustはワークスペース（`src-tauri`=Tauriホスト、`crates/yoke-core`=ドメイン・永続化・アダプタ・ユースケース、`crates/yoke-bridge`=hooks/status line中継）
