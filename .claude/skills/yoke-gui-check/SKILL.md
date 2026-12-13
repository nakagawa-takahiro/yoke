---
name: yoke-gui-check
description: yoke の変更を、実データに触れずに画面で確かめる手順（YOKE_DATA_DIR で分けた開発起動、別 identifier のデバッグビルドと fixture の CLI、ヘッドレス Chrome での画面写真）。「run dev できますか」「動作確認したい」「画面で確かめて」「スクショを撮って」「GUI で確認」と言われたとき、UI の変更を仕上げる前に使う。
---

# yoke の画面での確認

どの方法でも、**実データ（`~/Library/Application Support/app.yoke.desktop`）を使わない**。起動したものは、確認が終わったら止める。

## 0. 先に聞く

- ユーザーが自分で `npm run dev` を動かしていることがある。起動する前に、今動いているかを確かめ（`pgrep -fl "tauri dev|target/debug/yoke"`）、動いていれば止めずに伝える。
- ユーザーが「こちらで起動します」と言ったら起動しない。確かめる手順（どの画面で何をすると何が見えるはずか）を渡す。

## 1. 開発起動（ユーザーが触って確かめるとき）

```
YOKE_DATA_DIR=<一時フォルダ>/yoke-data npm run dev
```

- バックグラウンドで起動し、ログの場所を伝える。起動に使ったデータフォルダも伝える（空のデータから始まる）。
- 起動中の本番の yoke とは、データフォルダとソケットが分かれるので同時に動く。yoke-cli で試すときは、同じ `YOKE_DATA_DIR` を付ける。
- 終わったら止める（`kill -INT <pid>`）。止めたことを確かめる。

## 2. 別 identifier のデバッグビルド（AI が自分で操作して確かめるとき）

本番の yoke と取り違えないよう、identifier と名前を変えて作る。

```
node scripts/prepare-bridge.mjs debug
npx tauri build --debug --no-bundle --config '{"identifier":"app.yoke.unitcheck","productName":"yoke-unitcheck"}'
```

- `target/debug/yoke` と `target/debug/yoke-bridge` を一時フォルダの `bin/` に写し、`yoke-unitcheck` の名前で起動する。
- 環境を分ける：`env -i HOME=<一時フォルダ>/home USER="$USER" LOGNAME="$USER" PATH=/usr/bin:/bin:/usr/sbin:/sbin LANG=ja_JP.UTF-8 TMPDIR="$TMPDIR" YOKE_DATA_DIR=<一時フォルダ>/data <bin>/yoke-unitcheck`。
- CLI は fixture を使う：`crates/yoke-core/tests/fixtures/fake-claude.sh`（承認の流れは `fake-claude-approval.sh`、続けて動くものは `fake-claude-loop.sh`）を `<一時フォルダ>/home/.local/bin/claude` に置く。モデルは呼ばない。
- リポジトリが要るときは、一時フォルダに bare の origin と clone を作る（実リポジトリを使わない）。
- 画面写真は `screencapture -x -o -l <ウィンドウID> <ファイル>`。画面収録・アクセシビリティの許可が無いと撮れない。撮れなければ「GUI は未確認」と報告し、確かめた範囲を書く。

## 3. ヘッドレス Chrome（見た目だけを確かめるとき）

- `npm run build:web` で作った CSS と、確かめたい部分の HTML を一時フォルダに置き、ヘッドレス Chrome で撮る：
  `"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=2 --window-size=<幅>,<高さ> --user-data-dir=<一時フォルダ>/chrome-prof --screenshot=<png> "file://<html>"`
- 画面全体を動かしたいときは、IPC（`src/shared/ipc.ts` の invoke）を一時フォルダの中だけで差し替えた HTML を作る。リポジトリのコードにモックを足さない。
- ダーク・ライト、狭い幅・広い幅の両方を撮る。WKWebView（実アプリ）と Chrome は描画が違うことがあるので、「Chrome で確かめた」と書き分ける。

## 4. 報告

- どの方法で、どのデータで、何を操作して何が見えたか。撮った画像のパス。
- 確かめられなかったこと（許可が無い、実 CLI を使っていない、など）。
- ADR の「確認」「未確認・制約」に、同じ内容を書く（`yoke-dec` スキル）。
