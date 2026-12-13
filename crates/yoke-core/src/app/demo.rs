//! デモモード用の架空データ。別DB・別フォルダにのみ作り、実データモードでは呼ばない。
//! イベントは examples/events.jsonl と合成のdemoチャネルを、通常の取込パイプラインで取り込む。

use super::{Core, Mode};
use crate::error::{AppError, Result};
use crate::util::{new_id, now, ts};
use chrono::Duration;
use rusqlite::params;
use serde_json::{Value, json};
use yoke_i18n::tr;

impl Core {
    pub fn demo_seed_if_empty(&self) -> Result<bool> {
        if self.mode != Mode::Demo {
            return Err(AppError::unsupported(tr!(
                "デモデータはデモモードでのみ作成します",
                "Demo data is created only in demo mode"
            )));
        }
        let n: i64 = self
            .db
            .with(|c| Ok(c.query_row("SELECT count(*) FROM projects", [], |r| r.get(0))?))?;
        if n > 0 {
            return Ok(false);
        }
        let t = ts(&now());
        let demo_root = self.paths.root.join("demo-workspace");
        let p1 = demo_root.join("recruit-app");
        let p2 = demo_root.join("personal-tools");
        std::fs::create_dir_all(&p1)?;
        std::fs::create_dir_all(&p2)?;
        let p1s = std::fs::canonicalize(&p1)?.to_string_lossy().to_string();
        let p2s = std::fs::canonicalize(&p2)?.to_string_lossy().to_string();
        let ago = |m: i64| ts(&(now() - Duration::minutes(m)));
        self.db.tx(|tx| {
            tx.execute(&format!(
"INSERT INTO projects(id, canonical_path, display_name, tags_json, default_adapter, created_at, updated_at) VALUES('project-example',?1,'{}','[\"demo\"]','claude_code',?2,?2)",
 tr!("recruit-app（デモ）", "recruit-app (demo)")
), params![p1s, t])?;
            tx.execute(&format!(
"INSERT INTO projects(id, canonical_path, display_name, tags_json, created_at, updated_at) VALUES('project-demo-2',?1,'{}','[\"demo\"]',?2,?2)",
 tr!("personal-tools（デモ）", "personal-tools (demo)")
), params![p2s, t])?;
            for (id, pid, title, obj, status) in [
                ("task-example", "project-example", tr!("ログイン不具合の修正", "Fix login bug"), tr!("ログイン後にセッションが切れる問題を修正する", "Fix the session dropping after login"), "in_progress"),
                ("task-demo-2", "project-example", tr!("検索APIの実装", "Implement search API"), tr!("求人検索APIを追加する", "Add a job search API"), "in_progress"),
                ("task-demo-3", "project-example", tr!("テストの追加", "Add tests"), tr!("認証まわりのテストを増やす", "Add more authentication tests"), "resolved"),
                ("task-demo-4", "project-demo-2", tr!("CLIツールの整理", "Clean up CLI tools"), tr!("使っていないスクリプトを整理する", "Clean up unused scripts"), "open"),
            ] {
                tx.execute("INSERT INTO tasks(id, project_id, title, objective, status, created_at, updated_at) VALUES(?1,?2,?3,?4,?5,?6,?6)", params![id, pid, title, obj, status, t])?;
            }
            for (sid, tid, adapter, native) in [("ses-demo-1", "task-example", "claude_code", Some("demo-native-1")), ("ses-demo-2", "task-demo-2", "codex", None), ("ses-demo-3", "task-demo-3", "claude_code", Some("demo-native-3"))] {
                tx.execute(
                    "INSERT INTO sessions(id, task_id, adapter, native_session_id, profile_snapshot_json, created_at) VALUES(?1,?2,?3,?4,'{\"demo\":true}',?5)",
                    params![sid, tid, adapter, native, t],
                )?;
            }
            let integ_on = json!({ "telemetry": "on", "statuslineMode": "new", "hooksRegistered": ["Stop"], "notes": [tr!("デモ", "Demo")], "warnings": [] }).to_string();
            tx.execute(
                &format!(
"INSERT INTO runs(id, session_id, adapter, executable_path, argv_public_json, cwd, process_state, activity_state, activity_reason, activity_source, activity_updated_at, started_at, model_label, capability_snapshot_json, integration_json)
                 VALUES('run-example-1','ses-demo-1','claude_code','/demo/claude','[\"claude\"]',?1,'running','awaiting_approval','{}','demo',?2,?3,'fixture-model','{{}}',?4)",
 tr!("承認要求（デモ）", "Approval request (demo)")
),
                params![p1s, ago(2), ago(40), integ_on],
            )?;
            tx.execute(
                &format!(
"INSERT INTO runs(id, session_id, adapter, executable_path, argv_public_json, cwd, process_state, activity_state, activity_reason, activity_source, activity_updated_at, started_at, capability_snapshot_json, integration_json)
                 VALUES('run-demo-2','ses-demo-2','codex','/demo/codex','[\"codex\"]',?1,'running','unknown','{}','host',?2,?3,'{{}}','{{\"telemetry\":\"off\"}}')",
 tr!("稼働中・詳細状態不明（Codex）", "Running, status unknown (Codex)")
),
                params![p1s, ago(10), ago(25)],
            )?;
            tx.execute(
                &format!(
"INSERT INTO runs(id, session_id, adapter, executable_path, argv_public_json, cwd, process_state, activity_state, activity_reason, started_at, ended_at, exit_code, model_label, capability_snapshot_json, integration_json)
                 VALUES('run-demo-3','ses-demo-3','claude_code','/demo/claude','[\"claude\"]',?1,'exited','unknown','{}',?2,?3,0,'fixture-model','{{}}',?4)",
 tr!("プロセス終了", "Process exited")
),
                params![p1s, ago(300), ago(240), integ_on],
            )?;
            tx.execute(
                &format!(
"INSERT INTO attention_requests(id, run_id, native_request_id, kind, state, summary, turn_id, created_at) VALUES(?1,'run-example-1','request-example','approval','open','{}','turn-example',?2)",
 tr!("Bash: npm run test:integration（デモ）", "Bash: npm run test:integration (demo)")
),
                params![new_id("att"), ago(2)],
            )?;
            tx.execute(&format!("INSERT INTO accounts(id, adapter, opaque_subject, display_name) VALUES('account-example','claude_code','demo-a','{}'),('account-codex-example','codex','demo-b','{}')", tr!("Claude（デモアカウント）", "Claude (demo account)"), tr!("Codex（デモアカウント）", "Codex (demo account)")), [])?;
            let cost = json!({ "usd": 0.42, "label": tr!("CLI報告の推定費用", "Estimated cost reported by the CLI") }).to_string();
            tx.execute("INSERT INTO run_gauges(run_id, kind, value_json, source, observed_at) VALUES('run-example-1','cli_cost',?2,'demo',?1)", [ago(1), cost])?;
            Ok(())
        })?;
        // fixtureイベント（再送・順不同・新epoch・account bucketを含む）
        for line in include_str!("../../../../examples/events.jsonl")
            .lines()
            .filter(|l| !l.trim().is_empty())
        {
            let mut v: Value = serde_json::from_str(line)?;
            // 表示用に観測時刻を最近へずらす（期間集計がデモ画面に出るように）
            let shift = ts(&(now() - Duration::minutes(30)));
            v["observedAt"] = json!(shift);
            v["receivedAt"] = json!(shift);
            let _ = self.ingest_value(&v, None);
        }
        // 過去7日分の合成usage（demoチャネル）
        let tz = self.timezone();
        for d in 0..7i64 {
            let at = now() - Duration::days(d) - Duration::hours(1);
            for (metric, value) in [
                ("tokens.input_uncached", 800 + d * 120),
                ("tokens.cache_read", 9000 + d * 700),
                ("tokens.cache_write", 1200),
                ("tokens.output_total", 1500 + d * 90),
            ] {
                let ev = json!({
                    "schemaVersion": 1, "eventId": new_id("evt"), "dedupKey": format!("demo:{d}:{metric}"),
                    "source": { "adapter": "claude_code", "channel": "demo", "streamId": "demo-run-3", "epoch": "demo", "sequence": d },
                    "scope": { "kind": "run", "id": "run-demo-3", "projectId": "project-example", "taskId": "task-demo-3", "runId": "run-demo-3" },
                    "eventType": "usage.observed", "observedAt": ts(&at), "receivedAt": ts(&at), "quality": "reported",
                    "payload": { "metric": metric, "mode": "counter_delta", "value": value, "unit": "tokens", "model": "fixture-model", "coverage": "complete_for_run" }
                });
                let _ = self.ingest_value(&ev, None);
            }
        }
        let _ = tz;
        // 知識・スキル・プロファイル
        let _ = self.knowledge_save(&json!({ "title": tr!("認証方式の判断（架空の例）", "Choosing an auth method (fictional example)"), "body": tr!("この例のプロジェクトでは、既存Webアプリとの連携のためセッション方式を選択した。実プロジェクトの事実ではない。", "In this example project, session-based auth was chosen to integrate with the existing web app. Not a fact about a real project."),
            "kind": "memory", "scopeKind": "project", "scopeId": "project-example", "tags": ["architecture", "auth"], "verificationStatus": "draft", "sourceReference": "example://design-discussion" }));
        let _ = self.knowledge_save(&json!({ "title": tr!("変更時は対象テストを実行する", "Run relevant tests on changes"), "body": tr!("コードを変更したら、関係するテストを実行してから報告する。", "After changing code, run the relevant tests before reporting."), "kind": "rule", "scopeKind": "personal", "tags": ["testing"], "verificationStatus": "confirmed" }));
        let _ = self.skill_create(
            "project-review",
            tr!("このプロジェクトの変更を、規約とテスト結果に照らしてレビューする。", "Review this project's changes against its conventions and test results."),
            tr!("変更差分、関連する規約、実行済みテストを確認し、根拠のある指摘を報告する。", "Check the diff, related conventions, and tests that were run, then report well-founded findings."),
        );
        self.emit("projects", None);
        Ok(true)
    }
}
