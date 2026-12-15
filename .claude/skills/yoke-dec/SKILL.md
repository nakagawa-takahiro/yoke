---
name: yoke-dec
description: yoke の変更を仕上げるときの手順（判断を docs/adr/DEC-xx.md に記録し、docs/13 の一覧・IMPLEMENTATION_STATUS・IPC 契約・コンポーネント設計書（docs/components/）を更新し、i18n と検査を通し、DEC 番号つきのコミットメッセージを用意する）。yoke で機能追加・仕様変更・不具合修正を終えるとき、「ADR を書いて」「DEC にして」「コミットして」「main にマージして」と言われたときに使う。
---

# yoke の変更を仕上げる（DEC）

yoke の変更は、判断を1件1ファイルの ADR（`docs/adr/DEC-xx.md`）に残してから仕上げる。手順の正本は `CLAUDE.md`、文言の書き方は `docs/19-english-plan.md`。

## 1. 番号を決める

- 次の番号は、`docs/adr/` にあるファイルと `docs/13-decisions-and-open-questions.md` の一覧の両方を見て、大きいほうの次にする。作業ツリーに未コミットの DEC があることがあるので、`git status` でも確かめる。
- 小さな手直し（前の DEC の不具合修正や表示の微調整）は、新しい DEC にせず、元の DEC の「確認」「未確認・制約」に追記してもよい。迷ったら新しい DEC にする。

## 2. ADR を書く（`docs/adr/TEMPLATE.md` の形。MADR 4.0、DEC-201）

見出しは英語（テンプレートのまま）、本文は日本語。

- front matter：`status`（新しい判断は `accepted`。案のままなら `proposed`）と `date`。前の DEC の一部を変えるなら `amends: [DEC-yy]` を書き、**前の DEC の `amended-by` にも自分の番号を足す**。全体を置き換えるなら、前の DEC の status を `superseded by DEC-xx` にする。関係する DEC は `related`。
- 題名：`# DEC-xx：<何を決めたか>`。
- `## Context and Problem Statement`：ユーザーの依頼・指摘（言葉どおりに短く）、関係する要件（FR・AC・画面ID）、確認した環境（CLI の版など）。
- `## Considered Options`：検討した案を箇条書きで（採用した案に「（採用）」）。
- `## Decision Outcome`：1行目に「採用：「〇〇」。理由：〇〇。」。続けて選んだ方法と範囲。**ラベル**：で観点ごとに段落を分ける。互換性（DB スキーマの版、IPC の形）への影響。
  - `### Consequences`：良い点・悪い点。
  - `### Confirmation`：実施した検証を種類ごとに（Rust のテスト名、vitest、fixture、実アプリ・GUI で確かめた操作）。
- `## Pros and Cons of the Options`（任意）：採用しなかった案ごとの良い点・悪い点。ユーザーが別の案を選んだなど、案の短所ではない理由は「採らなかった理由：」。
- `## More Information` → `### Unverified Points and Constraints`：確かめていないこと（GUI を自動で操作できなかった、実 CLI での確認をしていない、など）を正直に書く。Linux や headless だけで確かめたことを macOS 実機で確かめたと書かない。

## 3. 一覧と状態を更新する

- `docs/13-decisions-and-open-questions.md` の一覧に1行：`| [DEC-xx](adr/DEC-xx.md) | <題名> | <日付> |`。
- `IMPLEMENTATION_STATUS.md` の末尾に節を足す：`## <機能名>（<日付>、DEC-xx）` と、チェック欄 `- [x]`（未確認は `- [ ]`）。
- IPC コマンド・yoke-cli・ファイル形式を変えたら `docs/14-ipc-contract.md`、用語を足したら `docs/20-glossary.md`。
- 画面を変えたら、コンポーネント設計書（`docs/components/`）の当たるページも同じ変更で直す（DEC-171）。
  - `node tools/check-components.mjs --changed`（コミット前は既定の HEAD と比べる。コミット後は `--changed <作業前のコミット>`）で、変えたソースのファイルと、見直す設計書のファイルが出る。
  - 足した・変えた・消した要素の行（ID・呼び名・操作 → 結果・出る条件・状態）と、領域の表（コード・データ・関連 DEC）を直す。新しい要素には ID を付ける（`docs/components/INDEX.md` §3・§4）。
  - 点検メモの項目を直したら、チェックを入れて DEC 番号を付け、対応する GitHub Issue があればそこにも書く。
  - 見え方・操作・文言を変えていない内部の変更なら、設計書はそのままでよい。

IPCの引数・点検メモの一覧は `npm run docs:generate`、図のソースを変えたら `npm run docs:diagrams` も更新する。

## 4. 検査

```
npm run check:i18n      # 利用者に見える文言は tr("日本語", "English") / tr!・trf!
npm run check:components  # 設計書（docs/components/）とコードのずれ（パス・関数・IPC・呼び名・ID・新しい画面ファイル）
npm run check:docs       # リンク・見出し・IPC引数・Schema・現行DB/ER・図・判断記録（MADR の形・amends の往復・一覧）
npm run test:tooling     # 文書検査と開発/公開ツールの回帰テスト
npm run typecheck
npm run test:web
npm run lint:rust       # fmt と clippy
npm run test:rust
```

- まとめて回すなら `npm run check`（文書・Schema・ER・図・公開候補の検査まで）。PATH に cargo・node が無ければ `export PATH="$HOME/.cargo/bin:$HOME/.volta/bin:$PATH"`。
- 時間がかかる `test:rust` は、変更に近いテストを先に回し、最後に全体を回す。
- 落ちたら、出力を添えて報告する。通ったことにしない。

## 5. コミット・マージ（頼まれたときだけ）

- コミットはユーザーに頼まれたときだけ。main で作業しているときに頼まれたら、そのまま main にコミットしてよいか確かめる（このリポジトリでは main への直接コミットが普段の流れ）。
- メッセージは英語。1行目は変更の要点と DEC 番号：`<What changed, in plain words> (DEC-xx)`。2行目から、利用者から見た変更を `- ` で数行。最後に `Co-Authored-By` の行。
- 関係のない変更（別の作業の未コミット分）を混ぜない。`git status` で対象のファイルだけを add する。
- worktree の作業を main にマージするよう頼まれたら、main 側の作業ツリーがきれいかを確かめてから行う。push はしない（頼まれたときだけ）。
