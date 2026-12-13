//! GUI検証用のデータを用意する（YOKE_DATA_DIRで起動するyoke用）。fixture CLIをClaude Codeとして登録する。
//!   cargo run -p yoke-core --example seed_gui -- <base-dir>
use serde_json::json;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use yoke_core::app::{Core, InitOptions, Mode, NullSink};
use yoke_core::domain::types::Adapter;

fn main() {
    let base = PathBuf::from(std::env::args().nth(1).expect("base dir"));
    let project = base.join("work").join("GUI確認 プロジェクト");
    std::fs::create_dir_all(&project).unwrap();
    let g = |args: &[&str]| {
        Command::new("/usr/bin/git")
            .current_dir(&project)
            .args(args)
            .status()
            .unwrap()
    };
    g(&["init", "-q", "-b", "main"]);
    std::fs::write(project.join("README.md"), "gui check\n").unwrap();
    g(&["add", "."]);
    g(&[
        "-c",
        "user.email=yoke@example.invalid",
        "-c",
        "user.name=yoke",
        "commit",
        "-q",
        "-m",
        "init",
    ]);
    let bin = base.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let exe = bin.join("claude");
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh"),
        &exe,
    )
    .unwrap();
    let c = Core::init(
        InitOptions {
            mode: Mode::Real,
            root: base.join("real"),
            bridge_path: None,
            app_version: "seed".into(),
            start_ingest: false,
            start_control: false,
        },
        Arc::new(NullSink),
    )
    .unwrap();
    let p = c.project_register(&project).unwrap();
    let t = c
        .task_create(
            p["id"].as_str().unwrap(),
            "GUIで端末を確認",
            "fixture CLIで承認待ち→入力→応答終了を確認する",
        )
        .unwrap();
    c.agent_register_manual(Adapter::ClaudeCode, &exe).unwrap();
    // 2つ目の引数 "multi"：複数リポジトリ・複数タスク（ワークスペースのタブ/分割の確認用）
    let mut extra = vec![];
    if std::env::args().nth(2).as_deref() == Some("multi") {
        c.task_create(
            p["id"].as_str().unwrap(),
            "README を整える",
            "分割ペインの確認",
        )
        .unwrap();
        let api = base.join("work").join("api-server");
        std::fs::create_dir_all(&api).unwrap();
        for args in [
            &["init", "-q", "-b", "feat/login"][..],
            &["commit", "-q", "--allow-empty", "-m", "init"][..],
        ] {
            Command::new("/usr/bin/git")
                .current_dir(&api)
                .args([
                    "-c",
                    "user.email=yoke@example.invalid",
                    "-c",
                    "user.name=yoke",
                ])
                .args(args)
                .status()
                .unwrap();
        }
        std::fs::write(api.join("server.ts"), "export {}\n").unwrap();
        let p2 = c.project_register(&api).unwrap();
        for title in ["ログインAPIの実装", "エラー処理の見直し"] {
            extra.push(
                c.task_create(p2["id"].as_str().unwrap(), title, "")
                    .unwrap()["id"]
                    .clone(),
            );
        }
    }
    println!(
        "{}",
        json!({ "project": p["id"], "task": t["id"], "extraTasks": extra })
    );
    c.shutdown();
}
