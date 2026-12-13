//! タスクの起動の設定（DEC-138）：新しい作業で選んだエージェント・モデル・権限モードをタスクに残し、
//! そのタスクの起動（2回目以降も）に使う。純粋な関数だけ。
//!
//! 値がない項目は「既定」（エージェントはプロジェクトの既定、モデルは DEC-73 の順、モードは CLI の既定）。
//! 権限モードは Claude Code の `--permission-mode` で渡す。確認をすべて省くモード（bypassPermissions）は選べない。

use super::permission_mode::{TARGETS, launched_with_bypass, normalize};
use super::types::valid_model;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use yoke_i18n::{tr, trf};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskLaunch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_mode: Option<String>,
}

impl TaskLaunch {
    pub fn is_empty(&self) -> bool {
        self.profile_id.is_none() && self.model.is_none() && self.permission_mode.is_none()
    }
}

fn text(v: Option<&Value>, key: &str) -> Result<Option<String>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.trim().to_string())),
        Some(_) => Err(trf!(
            "{key} は文字列で指定してください",
            "{key} must be a string"
        )),
    }
}

/// 画面・yoke-cli から受け取った値を確かめる。空・null の項目は「既定」。
pub fn parse(v: &Value) -> Result<TaskLaunch, String> {
    if !v.is_object() {
        return Err(tr!("起動の設定の形式が不正です", "Invalid launch settings").into());
    }
    let model = text(v.get("model"), "model")?;
    if let Some(m) = &model
        && !valid_model(m)
    {
        return Err(tr!(
            "モデル名に使えない文字があります（例: sonnet、opus）",
            "The model name has invalid characters (e.g. sonnet, opus)"
        )
        .into());
    }
    let mode = match text(v.get("permissionMode"), "permissionMode")? {
        None => None,
        Some(m) => match normalize(&m).filter(|n| TARGETS.contains(n)) {
            Some(n) => Some(n.to_string()),
            None => {
                return Err(trf!(
                    "権限モードは {} のどれかです（{m}）",
                    "The permission mode must be one of {} ({m})",
                    TARGETS.join(tr!("・", ", "))
                ));
            }
        },
    };
    Ok(TaskLaunch {
        profile_id: text(v.get("profileId"), "profileId")?,
        model,
        permission_mode: mode,
    })
}

/// エージェントの追加の引数に権限モードを入れる。もとの `--permission-mode` は置き換える。
/// 確認を省く指定（`--dangerously-skip-permissions` など）があれば入れずにエラー（どちらが効くか分からないため）。
pub fn with_permission_mode(argv: &[String], mode: &str) -> Result<Vec<String>, String> {
    if launched_with_bypass(argv) {
        return Err(tr!(
            "エージェントの引数が確認を省く指定のため、タスクの権限モードは使いません",
            "The agent's arguments skip permission checks, so the task's permission mode isn't used"
        )
        .into());
    }
    let mut out = Vec::with_capacity(argv.len() + 2);
    let mut skip = false;
    for a in argv {
        if skip {
            skip = false;
            continue;
        }
        if a == "--permission-mode" {
            skip = true;
            continue;
        }
        if a.starts_with("--permission-mode=") {
            continue;
        }
        out.push(a.clone());
    }
    out.push("--permission-mode".into());
    out.push(mode.into());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_and_treats_empty_as_default() {
        let t = parse(
            &json!({ "profileId": "prf_1", "model": "opus", "permissionMode": "acceptedits" }),
        )
        .unwrap();
        assert_eq!(t.model.as_deref(), Some("opus"));
        assert_eq!(t.permission_mode.as_deref(), Some("acceptEdits"));
        assert!(
            parse(&json!({ "profileId": "", "model": null, "permissionMode": " " }))
                .unwrap()
                .is_empty()
        );
        assert!(
            parse(&json!({ "permissionMode": "bypassPermissions" })).is_err(),
            "確認を省くモードは選べない"
        );
        assert!(parse(&json!({ "model": "opus; rm" })).is_err());
        assert!(parse(&json!("x")).is_err());
    }

    #[test]
    fn json_round_trip_omits_defaults() {
        let t = TaskLaunch {
            model: Some("sonnet".into()),
            ..Default::default()
        };
        let s = serde_json::to_string(&t).unwrap();
        assert_eq!(s, r#"{"model":"sonnet"}"#);
        assert_eq!(serde_json::from_str::<TaskLaunch>(&s).unwrap(), t);
    }

    #[test]
    fn permission_mode_replaces_existing_and_refuses_bypass() {
        assert_eq!(
            with_permission_mode(&v(&["--verbose"]), "plan").unwrap(),
            v(&["--verbose", "--permission-mode", "plan"])
        );
        assert_eq!(
            with_permission_mode(
                &v(&[
                    "--permission-mode",
                    "default",
                    "--x",
                    "--permission-mode=auto"
                ]),
                "plan"
            )
            .unwrap(),
            v(&["--x", "--permission-mode", "plan"])
        );
        assert!(with_permission_mode(&v(&["--dangerously-skip-permissions"]), "plan").is_err());
    }
}
