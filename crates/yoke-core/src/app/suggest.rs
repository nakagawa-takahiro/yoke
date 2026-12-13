//! 次の指示の候補（プロンプトサジェスト）。応答終了のhook（公式シグナル）を契機に、会話の末尾から
//! `claude -p` で1件だけ作り、チャットの入力欄にグレーで出す。送信は人が行う（Tabで入力欄へ入れるだけ）。
//! 追加のモデル呼び出しなので設定 `promptSuggestEnabled`（既定オフ）で切り替える。メモリのみで、DBには残さない。

use super::sessions::PARENT_SESSION_ENV;
use super::{Core, Mode};
use crate::adapters::{probe, suggest};
use crate::domain::types::Adapter;
use crate::error::Result;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// runごとの最新の候補。textがNoneの間は生成中
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Suggestion {
    pub turn_key: String,
    pub text: Option<String>,
}

/// 生成を待つ間、会話ログの書き込みが追いつくのを待つ時間
const SETTLE: Duration = Duration::from_millis(800);
const TIMEOUT: Duration = Duration::from_secs(40);

impl Core {
    /// 応答終了のたびに呼ぶ（同じturn_keyでは1回だけ生成する）。待たずに戻る
    pub(crate) fn suggest_after_response(&self, run_id: &str, turn_key: &str) {
        if self.mode != Mode::Real || !self.setting_bool("promptSuggestEnabled", false) {
            return;
        }
        {
            let mut m = self.suggestions.lock();
            if m.get(run_id).is_some_and(|s| s.turn_key == turn_key) {
                return;
            }
            m.insert(
                run_id.to_string(),
                Suggestion {
                    turn_key: turn_key.to_string(),
                    text: None,
                },
            );
        }
        let Some(core) = self.try_arc() else { return };
        let (run_id, turn_key) = (run_id.to_string(), turn_key.to_string());
        std::thread::Builder::new()
            .name("yoke-suggest".into())
            .spawn(move || {
                let text = core.generate_suggestion(&run_id);
                // 生成中に次の送信・応答があれば捨てる
                let mut m = core.suggestions.lock();
                let current = m.get(&run_id).is_some_and(|s| s.turn_key == turn_key);
                if !current {
                    return;
                }
                match text {
                    Some(t) => {
                        m.insert(
                            run_id.clone(),
                            Suggestion {
                                turn_key,
                                text: Some(t),
                            },
                        );
                        drop(m);
                        core.emit("suggestions", Some(&run_id));
                    }
                    None => {
                        m.remove(&run_id);
                    }
                }
            })
            .ok();
    }

    fn generate_suggestion(&self, run_id: &str) -> Option<String> {
        std::thread::sleep(SETTLE);
        let ctx = self.run_ctx(run_id).ok()?;
        if ctx.adapter != Adapter::ClaudeCode {
            return None;
        }
        let turns = self.recent_dialogue(run_id, suggest::MAX_ITEMS);
        // 最後がアシスタントの発言のときだけ（ユーザーの発言で終わる会話には出さない）
        if turns.last().is_none_or(|t| t.from_user) {
            return None;
        }
        let (_, exe, ..) = self.selected_executable(Adapter::ClaudeCode).ok()?;
        let cwd = self.paths.runtime.join("suggest");
        std::fs::create_dir_all(&cwd).ok()?;
        let path_env = probe::launch_path(&exe, &self.extra_path_dirs());
        let mut env_remove: Vec<&str> = PARENT_SESSION_ENV.to_vec();
        env_remove.extend([
            "YOKE_RUN_TOKEN",
            "YOKE_INGEST_URL",
            "YOKE_RUN_ID",
            "YOKE_STATUSLINE_COMMAND",
            "YOKE_CONTROL_TOKEN",
            "YOKE_CONTROL_SOCKET",
        ]);
        let model = self
            .setting("promptSuggestModel")
            .and_then(|v| v.as_str().map(str::to_string))
            .filter(|m| !m.is_empty());
        let cancel = AtomicBool::new(false);
        suggest::run(&suggest::SuggestRequest {
            exe: &exe,
            prompt: &suggest::build_prompt(&turns),
            model: model.as_deref(),
            cwd: &cwd,
            path_env: &path_env,
            env_remove: &env_remove,
            timeout: TIMEOUT,
            cancel: &cancel,
        })
        .ok()
        .flatten()
    }

    /// 入力欄に出す候補。なければ `{ "text": null }`
    pub fn prompt_suggestion_get(&self, run_id: &str) -> Result<Value> {
        let s = self.suggestions.lock().get(run_id).cloned();
        Ok(match s {
            Some(Suggestion {
                turn_key,
                text: Some(t),
            }) => json!({ "text": t, "turnKey": turn_key }),
            _ => json!({ "text": null }),
        })
    }

    /// 新しい指示を送ったら候補は古くなる（生成中のものも捨てる）
    pub(crate) fn suggestion_clear(&self, run_id: &str) {
        if self.suggestions.lock().remove(run_id).is_some() {
            self.emit("suggestions", Some(run_id));
        }
    }
}
