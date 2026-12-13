# DEC-10：usage系列

- ステータス：採用
- 日付：2026-11-25

## 背景

（記録なし）

## 決定

OTelのSumは属性の組ごとに別系列（stream IDに属性hash）。delta→counter_delta、cumulative→counter_cumulative（epoch=start_time）。Claudeの`input`はキャッシュを含まないため `tokens.input_uncached` とし、cacheRead/cacheCreationが揃う範囲だけ入力全体を導出。日別投影は観測時刻の日に計上し、日境界をまたぐdeltaは件数を `boundary_spans` に記録

## 確認

**実機で確認**：入力1,420・キャッシュ読取89,085・書込44,760・出力307→入力全体135,265（導出）・合計135,572
