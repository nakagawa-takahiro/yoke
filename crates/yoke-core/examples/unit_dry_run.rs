//! テーマ機能の読み取り専用の確認（実リポジトリで作成はしない）。DBは一時フォルダ。
//! cargo run -p yoke-core --example unit_dry_run -- <リポジトリ置き場> <テーマ名> <repo[:branch[:detached]]>...
use serde_json::json;
use std::sync::Arc;
use std::time::Instant;
use yoke_core::app::{Core, InitOptions, Mode, NullSink};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = std::path::PathBuf::from(&args[1]);
    let slug = &args[2];
    let tmp = std::env::temp_dir().join(format!("yoke-unit-dry-{}", std::process::id()));
    let c = Core::init(
        InitOptions {
            mode: Mode::Real,
            root: tmp.clone(),
            bridge_path: None,
            app_version: "dry".into(),
            start_ingest: false,
            start_control: false,
        },
        Arc::new(NullSink),
    )
    .unwrap();
    let p = c.project_register(&root).unwrap();
    let pid = p["id"].as_str().unwrap().to_string();
    println!(
        "gitRoot={} childRepos={}",
        p["gitRoot"],
        p["childRepos"].as_array().unwrap().len()
    );
    let t = Instant::now();
    for r in c.project_repos(&pid).unwrap() {
        println!(
            "  repo {:<45} 本線={}",
            r["repo"].as_str().unwrap(),
            r["branch"]
        );
    }
    println!("project_repos: {:?}", t.elapsed());
    let repos: Vec<_> = args[3..]
        .iter()
        .map(|s| {
            let mut it = s.splitn(3, ':');
            let repo = it.next().unwrap();
            let branch = it.next().filter(|b| !b.is_empty());
            let detached = it.next() == Some("detached");
            json!({ "repo": repo, "branch": branch, "detached": detached })
        })
        .collect();
    if !repos.is_empty() {
        let b = c
            .project_repo_branches(&pid, repos[0]["repo"].as_str().unwrap())
            .unwrap();
        println!(
            "branches[{}]: defaultBase={} local={} remote={}",
            repos[0]["repo"],
            b["defaultBase"],
            b["local"].as_array().unwrap().len(),
            b["remote"].as_array().unwrap().len()
        );
        // fetchしない（読み取りだけ）
        let t = Instant::now();
        let plan = c
            .unit_plan(
                &pid,
                &json!({ "slug": slug, "fetch": false, "repos": repos }),
            )
            .unwrap();
        println!(
            "unit_plan ({:?}): ok={} path={}",
            t.elapsed(),
            plan["ok"],
            plan["displayPath"]
        );
        for r in plan["repos"].as_array().unwrap() {
            println!(
                "  {:<30} {:<45} {:<9} base={} problem={}",
                r["folder"].as_str().unwrap(),
                r["branch"].as_str().unwrap(),
                r["mode"].as_str().unwrap(),
                r["base"],
                r["problem"]
            );
        }
    }
    let t = Instant::now();
    let ch = c.git_changes(&format!("project:{pid}")).unwrap();
    println!(
        "git_changes(project) {:?}: multi={}",
        t.elapsed(),
        ch["multi"]
    );
    for r in ch["repos"].as_array().unwrap() {
        println!(
            "  {:<45} branch={} files={} error={}",
            r["repo"].as_str().unwrap(),
            r["branch"],
            r["files"].as_array().map(|a| a.len()).unwrap_or(0),
            r["error"]
        );
    }
    c.shutdown();
    let _ = std::fs::remove_dir_all(&tmp);
}
