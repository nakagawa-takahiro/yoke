//! CLI実行ファイルの検出と能力診断。GUIのPATHはシェルと一致しないため、
//! 代表的な導入位置・ユーザー指定・環境PATHから候補を出し、解決した絶対パスを保存する。
//! シェル起動ファイルを無条件でsourceしない。

use crate::domain::types::{
    Adapter, Capabilities, Capability, SESSION_ISOLATION, SESSION_SKILLS, Tri,
};
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use yoke_i18n::{tr, trf};

/// Claude Code のセッション単位のプラグイン（スキルを含む）の引数
pub const CLAUDE_PLUGIN_DIR: &str = "--plugin-dir";

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn exe_name(adapter: Adapter) -> &'static str {
    match adapter {
        Adapter::ClaudeCode => "claude",
        Adapter::Codex => "codex",
    }
}

/// 既知の導入位置＋追加PATH＋プロセスPATH。
pub fn candidate_paths(adapter: Adapter, extra_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let name = exe_name(adapter);
    let h = home();
    let mut dirs: Vec<PathBuf> = extra_dirs.to_vec();
    dirs.extend([
        h.join(".local/bin"),
        h.join(".claude/local"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        h.join(".npm-global/bin"),
        h.join(".bun/bin"),
        h.join(".volta/bin"),
    ]);
    if let Some(p) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&p));
    }
    let mut out: Vec<PathBuf> = vec![];
    for d in dirs {
        let c = d.join(name);
        if is_executable(&c) && !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

pub fn is_executable(p: &Path) -> bool {
    match std::fs::metadata(p) {
        Ok(m) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                m.is_file() && m.permissions().mode() & 0o111 != 0
            }
            #[cfg(not(unix))]
            {
                m.is_file()
            }
        }
        Err(_) => false,
    }
}

/// 起動するプロセスのPATH。実行ファイルのフォルダと既知の場所を前置する。
pub fn launch_path(exe: &Path, extra_dirs: &[PathBuf]) -> String {
    let h = home();
    let mut dirs: Vec<PathBuf> = vec![];
    if let Some(d) = exe.parent() {
        dirs.push(d.to_path_buf());
    }
    dirs.extend(extra_dirs.iter().cloned());
    if let Some(p) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&p));
    }
    dirs.extend([
        h.join(".local/bin"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/opt/homebrew/sbin"),
        PathBuf::from("/usr/local/bin"),
        PathBuf::from("/usr/bin"),
        PathBuf::from("/bin"),
        PathBuf::from("/usr/sbin"),
        PathBuf::from("/sbin"),
    ]);
    let mut seen = vec![];
    for d in dirs {
        if !seen.contains(&d) {
            seen.push(d);
        }
    }
    std::env::join_paths(seen)
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

pub struct CmdOutput {
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

/// 標準入力を渡して実行する（引数配列、シェルなし）。秘密値や長い本文は引数に出さずstdinで渡す。
/// `cancel` が立つか `timeout` を過ぎたら子プロセスを止める（timed_out=true）。
pub struct InputRun<'a> {
    pub exe: &'a Path,
    pub args: &'a [String],
    pub stdin: &'a [u8],
    pub cwd: Option<&'a Path>,
    pub env: &'a [(String, String)],
    pub env_remove: &'a [&'a str],
    pub timeout: Duration,
    pub cancel: Option<&'a std::sync::atomic::AtomicBool>,
    pub max_stdout: u64,
}

pub fn run_with_input(r: &InputRun) -> std::io::Result<CmdOutput> {
    use std::io::Write;
    let mut cmd = Command::new(r.exe);
    cmd.args(r.args)
        .env("NO_COLOR", "1")
        .env("TERM", "dumb")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for k in r.env_remove {
        cmd.env_remove(k);
    }
    for (k, v) in r.env {
        cmd.env(k, v);
    }
    if let Some(d) = r.cwd {
        cmd.current_dir(d);
    }
    let mut child = cmd.spawn()?;
    let mut si = child.stdin.take().unwrap();
    let input = r.stdin.to_vec();
    let t0 = std::thread::spawn(move || {
        let _ = si.write_all(&input);
        // dropで閉じてEOFを送る
    });
    let mut so = child.stdout.take().unwrap();
    let mut se = child.stderr.take().unwrap();
    let max = r.max_stdout;
    let t1 = std::thread::spawn(move || {
        let mut b = vec![];
        let _ = so.by_ref().take(max).read_to_end(&mut b);
        b
    });
    let t2 = std::thread::spawn(move || {
        let mut b = vec![];
        let _ = se.by_ref().take(256 * 1024).read_to_end(&mut b);
        b
    });
    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s.code();
        }
        let cancelled = r
            .cancel
            .is_some_and(|c| c.load(std::sync::atomic::Ordering::SeqCst));
        if cancelled || start.elapsed() > r.timeout {
            let _ = child.kill();
            let _ = child.wait();
            timed_out = true;
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let _ = t0.join();
    let stdout = String::from_utf8_lossy(&t1.join().unwrap_or_default()).to_string();
    let stderr = String::from_utf8_lossy(&t2.join().unwrap_or_default()).to_string();
    Ok(CmdOutput {
        status,
        stdout,
        stderr,
        timed_out,
    })
}

/// タイムアウト付きで実行する（引数配列、シェルなし）。
pub fn run_with_timeout(
    exe: &Path,
    args: &[&str],
    timeout: Duration,
    path_env: &str,
) -> std::io::Result<CmdOutput> {
    let mut child = Command::new(exe)
        .args(args)
        .env("PATH", path_env)
        .env("NO_COLOR", "1")
        .env("TERM", "dumb")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut so = child.stdout.take().unwrap();
    let mut se = child.stderr.take().unwrap();
    let t1 = std::thread::spawn(move || {
        let mut b = vec![];
        let _ = so.by_ref().take(2 * 1024 * 1024).read_to_end(&mut b);
        b
    });
    let t2 = std::thread::spawn(move || {
        let mut b = vec![];
        let _ = se.by_ref().take(256 * 1024).read_to_end(&mut b);
        b
    });
    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s.code();
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            timed_out = true;
            break None;
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    let stdout = String::from_utf8_lossy(&t1.join().unwrap_or_default()).to_string();
    let stderr = String::from_utf8_lossy(&t2.join().unwrap_or_default()).to_string();
    Ok(CmdOutput {
        status,
        stdout,
        stderr,
        timed_out,
    })
}

/// helpテキストからフラグを抽出する。
pub fn parse_flags(help: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for raw in help.split(|c: char| {
        c.is_whitespace() || c == ',' || c == '[' || c == ']' || c == '=' || c == '<'
    }) {
        let t = raw.trim_matches(|c: char| c == '(' || c == ')' || c == '.' || c == ':');
        let ok_long = t.starts_with("--")
            && t.len() > 2
            && t[2..]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-');
        let ok_short = t.len() == 2
            && t.starts_with('-')
            && t.chars().nth(1).is_some_and(|c| c.is_ascii_alphabetic());
        if ok_long || ok_short {
            out.insert(t.to_string());
        }
    }
    out
}

/// helpのUsage行に位置引数のプロンプト（`[prompt]`）があるか。
/// 例: `Usage: claude [options] [command] [prompt]`、`Usage: codex [OPTIONS] [PROMPT]`。
pub fn usage_accepts_prompt(help: &str) -> bool {
    help.lines().any(|l| {
        let l = l.trim().to_ascii_lowercase();
        l.starts_with("usage:") && l.contains("[prompt]")
    })
}

/// 実行ファイル本体に文字列が含まれるか（イベント名等の対応確認。実行はしない）。
pub fn binary_contains(path: &Path, needles: &[&str]) -> Option<BTreeSet<String>> {
    let real = std::fs::canonicalize(path).ok()?;
    let meta = std::fs::metadata(&real).ok()?;
    if meta.len() > 512 * 1024 * 1024 {
        return None;
    }
    let mut f = std::fs::File::open(&real).ok()?;
    let maxlen = needles.iter().map(|n| n.len() + 2).max().unwrap_or(0);
    let quoted: Vec<(String, Vec<u8>)> = needles
        .iter()
        .map(|n| (n.to_string(), format!("\"{n}\"").into_bytes()))
        .collect();
    let mut found = BTreeSet::new();
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    let mut carry: Vec<u8> = vec![];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        let mut window = std::mem::take(&mut carry);
        window.extend_from_slice(&buf[..n]);
        for (name, q) in &quoted {
            if !found.contains(name) && window.windows(q.len()).any(|w| w == q.as_slice()) {
                found.insert(name.clone());
            }
        }
        if found.len() == needles.len() {
            break;
        }
        let keep = maxlen.min(window.len());
        carry = window[window.len() - keep..].to_vec();
    }
    Some(found)
}

pub struct ProbeResult {
    pub version: Option<String>,
    pub flags: BTreeSet<String>,
    pub capabilities: Capabilities,
    pub error: Option<String>,
    pub hook_events: Option<BTreeSet<String>>,
}

pub const CLAUDE_HOOK_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "PermissionDenied",
    "PostToolUse",
    "PostToolUseFailure",
    "Notification",
    "Stop",
    "StopFailure",
    "SessionEnd",
    "InstructionsLoaded",
];

pub fn probe(adapter: Adapter, exe: &Path, now: &str) -> ProbeResult {
    let path_env = launch_path(exe, &[]);
    let cap = |v: Tri, r: &str, ver: &Option<String>| {
        Capability::new(v, Some(r.to_string()), ver.clone(), now)
    };
    let mut caps = Capabilities::new();
    let version = match run_with_timeout(exe, &["--version"], Duration::from_secs(15), &path_env) {
        Ok(o) if o.status == Some(0) => {
            Some(o.stdout.lines().next().unwrap_or("").trim().to_string()).filter(|s| !s.is_empty())
        }
        Ok(o) if o.timed_out => {
            return ProbeResult {
                version: None,
                flags: BTreeSet::new(),
                capabilities: caps,
                error: Some(
                    tr!(
                        "--version が15秒以内に応答しませんでした",
                        "--version didn't respond within 15 seconds"
                    )
                    .into(),
                ),
                hook_events: None,
            };
        }
        Ok(o) => {
            return ProbeResult {
                version: None,
                flags: BTreeSet::new(),
                capabilities: caps,
                error: Some(trf!(
                    "--version が失敗しました（終了コード{:?}）: {}",
                    "--version failed (exit code {:?}): {}",
                    o.status,
                    crate::util::truncate(o.stderr.trim(), 200)
                )),
                hook_events: None,
            };
        }
        Err(e) => {
            return ProbeResult {
                version: None,
                flags: BTreeSet::new(),
                capabilities: caps,
                error: Some(trf!("起動できません: {e}", "Can't start: {e}")),
                hook_events: None,
            };
        }
    };
    let help = run_with_timeout(exe, &["--help"], Duration::from_secs(15), &path_env)
        .map(|o| o.stdout + &o.stderr)
        .unwrap_or_default();
    let flags = parse_flags(&help);
    let v = &version;
    caps.insert(
        "pty".into(),
        cap(
            Tri::True,
            tr!(
                "端末（PTY）で起動できます（--versionに応答）",
                "Can start in a terminal (PTY); responded to --version"
            ),
            v,
        ),
    );
    caps.insert(
        "initialPrompt".into(),
        if usage_accepts_prompt(&help) {
            cap(
                Tri::True,
                tr!("ヘルプのUsageに[prompt]があります。起動時の引数で最初のメッセージを渡します", "Usage in --help lists [prompt]. The first message is passed as a launch argument"),
                v,
            )
        } else {
            cap(Tri::False, tr!("ヘルプのUsageに[prompt]がありません", "Usage in --help doesn't list [prompt]"), v)
        },
    );
    let mut hook_events = None;
    match adapter {
        Adapter::ClaudeCode => {
            let has_settings = flags.contains("--settings");
            caps.insert(
                "resume".into(),
                if flags.contains("--resume") {
                    cap(
                        Tri::True,
                        tr!("--resume <session_id>。hooksでsession IDを取得できたセッションのみ", "--resume <session_id>. Only for sessions whose ID was obtained through hooks"),
                        v,
                    )
                } else {
                    cap(Tri::False, tr!("--resume がヘルプにありません", "--resume is not in --help"), v)
                },
            );
            hook_events = binary_contains(exe, CLAUDE_HOOK_EVENTS);
            let hooks_ok = has_settings
                && hook_events
                    .as_ref()
                    .is_some_and(|s| s.contains("Stop") && s.contains("UserPromptSubmit"));
            caps.insert(
                "activityEvents".into(),
                if !has_settings {
                    cap(
                        Tri::False,
                        tr!("--settings がないためセッション単位でhooksを追加できません", "Can't add hooks per session because --settings is missing"),
                        v,
                    )
                } else if hooks_ok {
                    cap(
                        Tri::Unknown,
                        tr!("hooksイベント名を確認済み。実受信で確定します", "Hook event names verified. Confirmed once received"),
                        v,
                    )
                } else {
                    cap(
                        Tri::Unknown,
                        tr!("hooksイベント名を実行ファイルで確認できません。実受信で確定します", "Hook event names couldn't be verified in the executable. Confirmed once received"),
                        v,
                    )
                },
            );
            caps.insert(
                "contextUsage".into(),
                cap(
                    Tri::Unknown,
                    tr!(
                        "status lineの受信で確定します",
                        "Confirmed once the status line is received"
                    ),
                    v,
                ),
            );
            caps.insert(
                "estimatedCost".into(),
                cap(
                    Tri::Unknown,
                    tr!("status line/OTelの受信で確定します（CLI報告の推定費用）", "Confirmed once the status line or OTel is received (estimated cost reported by the CLI)"),
                    v,
                ),
            );
            caps.insert(
                "sessionTokenUsage".into(),
                cap(
                    Tri::Unknown,
                    tr!(
                        "OpenTelemetryの受信で確定します",
                        "Confirmed once OpenTelemetry is received"
                    ),
                    v,
                ),
            );
            caps.insert(
                "accountQuota".into(),
                cap(
                    Tri::Unknown,
                    tr!("status lineのrate_limitsはPro/Max等の契約で初回応答後にのみ提供されます", "rate_limits in the status line is provided only on plans such as Pro/Max, after the first response"),
                    v,
                ),
            );
            caps.insert(
                "accountHistory".into(),
                cap(
                    Tri::False,
                    tr!(
                        "Claude Codeにはアカウント利用履歴を取得する公式経路がありません",
                        "Claude Code has no official way to get account usage history"
                    ),
                    v,
                ),
            );
            caps.insert(
                "nativeMemoryRead".into(),
                cap(
                    Tri::True,
                    tr!(
                        "CLAUDE.mdとauto memoryのファイルを参照できます",
                        "CLAUDE.md and auto memory files can be read"
                    ),
                    v,
                ),
            );
            caps.insert(
                "nativeSkillRead".into(),
                cap(
                    Tri::True,
                    tr!(
                        "~/.claude/skills と .claude/skills を参照できます",
                        "~/.claude/skills and .claude/skills can be read"
                    ),
                    v,
                ),
            );
            caps.insert(
                "nativeSkillDeploy".into(),
                cap(
                    Tri::True,
                    tr!(
                        "スキルのフォルダへのコピーで配置します",
                        "Deployed by copying into the skills folder"
                    ),
                    v,
                ),
            );
            caps.insert(
                SESSION_SKILLS.into(),
                if flags.contains(CLAUDE_PLUGIN_DIR) {
                    cap(
                        Tri::True,
                        tr!("--plugin-dir で、エージェントに紐づけたスキルをそのセッションだけに読み込みます", "Loads skills linked to the agent for that session only, with --plugin-dir"),
                        v,
                    )
                } else {
                    cap(Tri::False, tr!("--plugin-dir がヘルプにありません", "--plugin-dir is not in --help"), v)
                },
            );
            caps.insert(
                SESSION_ISOLATION.into(),
                if flags.contains("--setting-sources") && flags.contains("--strict-mcp-config") {
                    cap(
                        Tri::True,
                        tr!("--setting-sources と --strict-mcp-config で、そのセッションだけ設定・CLAUDE.md・MCPを読み込まないようにできます", "--setting-sources and --strict-mcp-config can skip settings, CLAUDE.md, and MCP for that session only"),
                        v,
                    )
                } else {
                    cap(Tri::False, tr!("--setting-sources か --strict-mcp-config がヘルプにありません", "--setting-sources or --strict-mcp-config is not in --help"), v)
                },
            );
        }
        Adapter::Codex => {
            caps.insert(
                "resume".into(),
                cap(
                    Tri::False,
                    tr!("会話のIDを公式に取得できないため、会話の再開には対応しません", "Resuming isn't supported because the conversation ID can't be obtained officially"),
                    v,
                ),
            );
            let unsupported = tr!(
                "Codexのセッションの詳細な状態・トークンは取得できません（同じスレッドを公式に購読する方法が未実装）",
                "Detailed status and tokens aren't available for Codex sessions (officially subscribing to the same thread isn't implemented)"
            );
            caps.insert("activityEvents".into(), cap(Tri::False, unsupported, v));
            caps.insert("sessionTokenUsage".into(), cap(Tri::False, unsupported, v));
            caps.insert("contextUsage".into(), cap(Tri::False, unsupported, v));
            caps.insert("estimatedCost".into(), cap(Tri::False, unsupported, v));
            let has_app_server = help.contains("app-server");
            let acct = if has_app_server {
                cap(
                    Tri::Unknown,
                    tr!(
                        "app-serverのaccount/rateLimits/readで確認します",
                        "Checked with account/rateLimits/read on the app-server"
                    ),
                    v,
                )
            } else {
                cap(
                    Tri::False,
                    tr!(
                        "app-serverサブコマンドがありません",
                        "The app-server subcommand is missing"
                    ),
                    v,
                )
            };
            caps.insert("accountQuota".into(), acct.clone());
            caps.insert(
                "accountHistory".into(),
                if has_app_server {
                    cap(
                        Tri::Unknown,
                        tr!(
                            "app-serverのaccount/usage/readで確認します",
                            "Checked with account/usage/read on the app-server"
                        ),
                        v,
                    )
                } else {
                    acct
                },
            );
            caps.insert(
                "nativeMemoryRead".into(),
                cap(
                    Tri::False,
                    tr!("Codexの内部メモリは非公開形式のため読み取りません（AGENTS.mdは参照可能）", "Codex's internal memory uses a private format and isn't read (AGENTS.md can be)"),
                    v,
                ),
            );
            caps.insert(
                "nativeSkillRead".into(),
                cap(
                    Tri::True,
                    tr!(
                        "~/.agents/skills と .agents/skills を参照できます",
                        "~/.agents/skills and .agents/skills can be read"
                    ),
                    v,
                ),
            );
            caps.insert(
                "nativeSkillDeploy".into(),
                cap(
                    Tri::True,
                    tr!(
                        "スキルのフォルダへのコピーで配置します",
                        "Deployed by copying into the skills folder"
                    ),
                    v,
                ),
            );
            caps.insert(
                SESSION_SKILLS.into(),
                cap(
                    Tri::False,
                    tr!("Codexにはセッション単位でスキルを読み込ませる引数がありません。スキル画面で配置してください", "Codex has no argument to load skills per session. Deploy them on the Skills screen"),
                    v,
                ),
            );
            caps.insert(
                SESSION_ISOLATION.into(),
                cap(
                    Tri::False,
                    tr!("Codexには、設定（config.toml）・AGENTS.md・MCPの読み込みをセッション単位で止める引数がありません", "Codex has no argument to skip settings (config.toml), AGENTS.md, or MCP per session"),
                    v,
                ),
            );
        }
    }
    ProbeResult {
        version,
        flags,
        capabilities: caps,
        error: None,
        hook_events,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_are_parsed_from_help() {
        let help = "Options:\n  -r, --resume [value]   Resume\n  --settings <file-or-json>  x\n  --add-dir <directories...>\n  -c, --config <key=value>";
        let f = parse_flags(help);
        for x in [
            "-r",
            "--resume",
            "--settings",
            "--add-dir",
            "-c",
            "--config",
        ] {
            assert!(f.contains(x), "{x}");
        }
    }

    #[test]
    fn prompt_argument_is_read_from_usage_line() {
        // 実CLIのhelp（Claude Code 2.1.248 / codex-cli 0.148.0）の冒頭
        assert!(usage_accepts_prompt(
            "Usage: claude [options] [command] [prompt]\n\nClaude Code - starts an interactive session"
        ));
        assert!(usage_accepts_prompt(
            "Codex CLI\n\nUsage: codex [OPTIONS] [PROMPT]\n       codex [OPTIONS] <COMMAND> [ARGS]"
        ));
        assert!(!usage_accepts_prompt(
            "Usage: claude [options]\n  --prompt-file [prompt]"
        ));
        assert!(!usage_accepts_prompt(""));
    }

    #[test]
    fn binary_contains_finds_quoted_names() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("bin");
        std::fs::write(&p, b"xx\"Stop\"yy\"SessionStart\"").unwrap();
        let f = binary_contains(&p, &["Stop", "SessionStart", "Missing"]).unwrap();
        assert!(f.contains("Stop") && f.contains("SessionStart") && !f.contains("Missing"));
    }
}
