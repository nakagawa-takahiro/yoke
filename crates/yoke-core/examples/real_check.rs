//! 実CLIでの確認用ハーネス（docs/11「必須の実データ確認」）。yokeのコアをGUIなしで動かす。
//!
//!   cargo build -p yoke-bridge && cargo run -p yoke-core --example real_check -- claude <scratch-dir>
//!   cargo run -p yoke-core --example real_check -- codex <scratch-dir>
//!
//! claude: 作業フォルダの信頼確認に応答→短い依頼（ファイル作成）→承認要求にYes→応答終了→/exit。
//!         モデル呼出が1〜2回発生する（ユーザーの契約に従い課金・利用枠を消費する）。
//! codex : PTYでTUIを起動→数秒後に停止（モデル呼出なし）。アカウント情報は読み取り専用app-serverで取得。
//! 端末出力の文字列一致はこのハーネスの操作タイミングにだけ使い、状態判定には使わない。

use parking_lot::Mutex;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use yoke_core::adapters::pty::StopMode;
use yoke_core::app::{Core, InitOptions, Mode, NullSink, sessions::PARENT_SESSION_ENV};
use yoke_core::domain::types::Adapter;

fn strip_ansi(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' {
            match it.peek() {
                Some('[') => {
                    it.next();
                    for d in it.by_ref() {
                        if ('@'..='~').contains(&d) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    for d in it.by_ref() {
                        if d == '\x07' {
                            break;
                        }
                    }
                }
                _ => {
                    it.next();
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn row(c: &Core, run: &str) -> Value {
    c.session_list(&json!({ "runId": run }))
        .unwrap()
        .into_iter()
        .next()
        .unwrap_or(Value::Null)
}

fn wait<F: FnMut() -> bool>(secs: u64, mut f: F) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let which = args.get(1).cloned().unwrap_or_else(|| "claude".into());
    let base = PathBuf::from(args.get(2).cloned().expect("scratch dir"));
    // GUI起動と同じ条件にするため、親セッション固有の変数を外す
    for k in PARENT_SESSION_ENV {
        unsafe { std::env::remove_var(k) };
    }
    let bridge = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/yoke-bridge");
    let data = base.join("data");
    let project = base.join("project");
    std::fs::create_dir_all(&project).unwrap();
    if !project.join(".git").exists() {
        Command::new("/usr/bin/git")
            .current_dir(&project)
            .args(["init", "-q", "-b", "main"])
            .status()
            .unwrap();
        std::fs::write(project.join("README.md"), "yoke real check\n").unwrap();
        Command::new("/usr/bin/git")
            .current_dir(&project)
            .args(["add", "."])
            .status()
            .unwrap();
        Command::new("/usr/bin/git")
            .current_dir(&project)
            .args([
                "-c",
                "user.email=yoke@example.invalid",
                "-c",
                "user.name=yoke",
                "commit",
                "-q",
                "-m",
                "init",
            ])
            .status()
            .unwrap();
    }
    let c = Core::init(
        InitOptions {
            mode: Mode::Real,
            root: data,
            bridge_path: Some(bridge),
            app_version: "real-check".into(),
            start_ingest: true,
            start_control: false,
        },
        Arc::new(NullSink),
    )
    .unwrap();
    let agents = c.agent_detect().unwrap();
    let pid = c.project_register(&project).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let tid = c
        .task_create(&pid, &format!("実CLI確認 {which}"), "yokeの実機確認")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let adapter = if which == "codex" {
        Adapter::Codex
    } else {
        Adapter::ClaudeCode
    };
    let exe = agents
        .iter()
        .find(|a| a["adapter"] == adapter.as_str() && a["selected"] == true)
        .cloned()
        .unwrap_or(Value::Null);
    println!(
        "EXECUTABLE {}",
        json!({ "path": exe["path"], "version": exe["version"], "capabilities": exe["capabilities"] })
    );

    let resume_mode = which == "claude-resume";
    let preview = if resume_mode {
        // 前回のセッション（native session IDあり）を、承認を必ず求めるpermission modeで再開する
        let prev = c
            .session_list(&json!({}))
            .unwrap()
            .into_iter()
            .find(|r| r["adapter"] == "claude_code" && r["nativeSessionId"].is_string())
            .expect("前回のセッションがありません");
        let cfg: yoke_core::domain::profile::ProfileConfig = serde_json::from_value(json!({
            "adapter": "claude_code", "model": null, "extraArgv": ["--permission-mode", "manual"], "knowledgeIds": [], "skillIds": [],
            "workingDirectoryPolicy": "existing_cwd", "integrationSettings": { "activityEvents": true, "statusline": true, "telemetry": true, "statuslineMode": "wrap" }
        }))
        .unwrap();
        let prof = c
            .profile_save(None, "承認確認用（manual）", &cfg, None)
            .unwrap();
        println!("PROFILE_CHECK {}", prof["check"]);
        c.session_plan_launch(&json!({ "taskId": prev["taskId"], "resumeSessionId": prev["sessionId"], "profileId": prof["id"], "profilePolicy": "current", "rows": 40, "cols": 120 }))
            .unwrap()
    } else {
        c.session_plan_launch(&json!({ "taskId": tid, "adapter": adapter.as_str(), "workspace": { "kind": "project" }, "setTaskInProgress": true, "rows": 40, "cols": 120 }))
            .unwrap()
    };
    println!(
        "PLAN {}",
        json!({ "argv": preview["argvPublic"], "integration": preview["integration"], "resolved": preview["resolved"] })
    );
    let l = c
        .session_launch(
            if resume_mode { "real-2" } else { "real-1" },
            preview["planId"].as_str().unwrap(),
        )
        .unwrap();
    println!("LAUNCHED {l}");
    let run = l["runId"].as_str().unwrap().to_string();
    let out = Arc::new(Mutex::new(Vec::<u8>::new()));
    let o2 = out.clone();
    let c2 = c.clone();
    let r2 = run.clone();
    c.supervisor.attach(
        &run,
        Box::new(move |_, b| {
            o2.lock().extend_from_slice(b);
            c2.supervisor.ack(&r2, b.len());
            true
        }),
    );
    let text = |out: &Arc<Mutex<Vec<u8>>>| strip_ansi(&out.lock());
    let mut timeline = vec![];
    let mut note = |c: &Core, label: &str| {
        let r = row(c, &run);
        timeline.push(json!({ "t": label, "process": r["processState"], "activity": r["activityState"], "reason": r["activityReason"], "source": r["activitySource"], "approvals": r["openApprovals"] }));
    };

    if adapter == Adapter::Codex {
        std::thread::sleep(Duration::from_secs(8));
        note(&c, "after-start");
        let account = c.refresh_codex_account(true);
        println!(
            "CODEX_ACCOUNT {}",
            match &account {
                Ok(v) => v.clone(),
                Err(e) => json!({ "error": e.message }),
            }
        );
        c.session_stop(&run, StopMode::Graceful).ok();
        wait(20, || row(&c, &run)["processState"] == "exited");
        note(&c, "after-stop");
    } else {
        // 作業フォルダの信頼確認（このハーネスが作った一時フォルダのみ）
        let mut trusted = false;
        let ready = wait(40, || {
            let t = text(&out).to_lowercase();
            if !trusted && (t.contains("trust") && (t.contains("folder") || t.contains("files"))) {
                // 2.1.248では既定の選択が「No, exit」のため、↓で「Yes, I trust this folder」を選んでから確定する
                std::thread::sleep(Duration::from_millis(800));
                c.session_input(&run, b"\x1b[B").ok();
                std::thread::sleep(Duration::from_millis(400));
                c.session_input(&run, b"\r").ok();
                trusted = true;
            }
            row(&c, &run)["nativeSessionId"].is_string()
        });
        note(
            &c,
            if ready {
                "session-start"
            } else {
                "session-start-timeout"
            },
        );
        std::thread::sleep(Duration::from_secs(3));
        let prompt = if resume_mode {
            "Run exactly this shell command with the Bash tool and nothing else: touch approved.txt"
        } else {
            "Create a file named hello.txt containing exactly the word hi. Use the Write tool. Do nothing else."
        };
        c.session_input(&run, prompt.as_bytes()).ok();
        std::thread::sleep(Duration::from_millis(500));
        c.session_input(&run, b"\r").ok();
        let got = wait(120, || {
            let r = row(&c, &run);
            r["openApprovals"].as_i64().unwrap_or(0) > 0
                || r["activityState"] == "response_finished"
        });
        note(
            &c,
            if got {
                "after-prompt"
            } else {
                "after-prompt-timeout"
            },
        );
        if row(&c, &run)["openApprovals"].as_i64().unwrap_or(0) > 0 {
            println!("ATTENTION {}", json!(c.attention_list(false).unwrap()));
            std::thread::sleep(Duration::from_secs(2));
            c.session_input(&run, b"\r").ok();
            wait(120, || {
                row(&c, &run)["activityState"] == "response_finished"
            });
            note(&c, "after-approval");
        }
        println!("WAITING_FOR_OTEL");
        wait(30, || {
            c.run_usage(&run)
                .map(|u| u["status"] != "pending")
                .unwrap_or(false)
        });
        std::thread::sleep(Duration::from_secs(12));
        note(&c, "before-exit");
        c.session_input(&run, b"/exit").ok();
        std::thread::sleep(Duration::from_millis(600));
        c.session_input(&run, b"\r").ok();
        if !wait(30, || row(&c, &run)["processState"] == "exited") {
            c.session_stop(&run, StopMode::Graceful).ok();
            wait(20, || row(&c, &run)["processState"] == "exited");
        }
        note(&c, "after-exit");
    }
    let r = row(&c, &run);
    println!(
        "RESULT {}",
        json!({
            "timeline": timeline,
            "final": { "process": r["processState"], "exitCode": r["exitCode"], "activity": r["activityState"], "taskStatus": r["taskStatus"], "nativeSessionId": r["nativeSessionId"], "model": r["modelLabel"], "context": r["context"], "cliCost": r["cliCost"] },
            "usage": c.run_usage(&run).unwrap(),
            "quotas": c.quota_cards().unwrap(),
            "attentionAll": c.attention_list(true).unwrap().iter().map(|a| json!({ "kind": a["kind"], "state": a["state"], "summary": a["summary"], "weak": a["weak"] })).collect::<Vec<_>>(),
            "diagnose": c.integration_diagnose(&run).unwrap(),
            "fileCreated": Path::new(&project).join("hello.txt").exists(),
            "approvedFileCreated": Path::new(&project).join("approved.txt").exists(),
            "capabilitiesAfter": c.agent_list().unwrap().iter().filter(|a| a["adapter"] == adapter.as_str() && a["selected"] == true).map(|a| a["capabilities"].clone()).collect::<Vec<_>>(),
        })
    );
    let t = text(&out);
    let tail: String = t
        .chars()
        .rev()
        .take(1500)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    println!("OUTPUT_TAIL\n{tail}");
    c.shutdown();
}
