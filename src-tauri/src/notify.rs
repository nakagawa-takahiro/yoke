//! macOS通知。クリックされたら該当runへ移動するイベントを送る。通知を閉じる操作は承認ではない（何もしない）。

use serde_json::json;
use tauri::{AppHandle, Emitter};

#[cfg(target_os = "macos")]
pub fn send(app: &AppHandle, title: &str, body: &str, run_id: Option<&str>) {
    use std::sync::Once;
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        // バンドル外（開発起動）では既定のアプリ名義で表示される
        let bundled = std::env::current_exe()
            .map(|p| p.to_string_lossy().contains(".app/Contents/MacOS"))
            .unwrap_or(false);
        let id = if bundled {
            "app.yoke.desktop".to_string()
        } else {
            mac_notification_sys::get_bundle_identifier_or_default("Terminal")
        };
        let _ = mac_notification_sys::set_application(&id);
    });
    let app = app.clone();
    let title = title.to_string();
    let body = body.to_string();
    let run_id = run_id.map(str::to_string);
    std::thread::spawn(move || {
        let resp = mac_notification_sys::Notification::new()
            .title(&title)
            .message(&body)
            .wait_for_click(true)
            .send();
        if let Ok(mac_notification_sys::NotificationResponse::Click) = resp {
            // 閉じて（非表示）いても最小化していても戻してから、該当runのペインへ移動する
            crate::bring_to_front(&app);
            let _ = app.emit("navigate:run", json!({ "runId": run_id }));
        }
    });
}

#[cfg(not(target_os = "macos"))]
pub fn send(app: &AppHandle, title: &str, body: &str, run_id: Option<&str>) {
    let _ = app.emit(
        "app:toast",
        json!({ "title": title, "body": body, "runId": run_id }),
    );
}
