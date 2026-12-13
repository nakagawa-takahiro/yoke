//! アプリ共通エラー。IPCの `CommandResult` のerror形式（docs/14-ipc-contract.md）に対応する。
//! messageへ生のenv・token・フルnative設定・stack traceを含めない。

use serde::Serialize;
use yoke_i18n::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    Validation,
    NotFound,
    Conflict,
    Unsupported,
    AuthRequired,
    ProcessFailed,
    Io,
    Internal,
    /// 許可レベル・確認・上限による拒否（yoke-cli の制御ソケット）
    Denied,
}

#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("{code:?}: {message}")]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail_id: Option<String>,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            retryable: false,
            detail_id: None,
        }
    }
    pub fn validation(m: impl Into<String>) -> Self {
        Self::new(ErrorCode::Validation, m)
    }
    pub fn not_found(m: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, m)
    }
    pub fn conflict(m: impl Into<String>) -> Self {
        Self::new(ErrorCode::Conflict, m)
    }
    pub fn unsupported(m: impl Into<String>) -> Self {
        Self::new(ErrorCode::Unsupported, m)
    }
    pub fn process(m: impl Into<String>) -> Self {
        Self::new(ErrorCode::ProcessFailed, m)
    }
    pub fn io(m: impl Into<String>) -> Self {
        Self::new(ErrorCode::Io, m)
    }
    pub fn internal(m: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, m)
    }
    pub fn denied(m: impl Into<String>) -> Self {
        Self::new(ErrorCode::Denied, m)
    }
    pub fn retryable(mut self) -> Self {
        self.retryable = true;
        self
    }
}

/// 内部エラーは詳細をログへ、UIへは分類と短い説明だけを返す。
fn detail_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..8].to_string()
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        let id = detail_id();
        log::error!("[{id}] sqlite: {e}");
        if let rusqlite::Error::SqliteFailure(f, _) = &e {
            if f.code == rusqlite::ErrorCode::DatabaseBusy
                || f.code == rusqlite::ErrorCode::DatabaseLocked
            {
                return AppError {
                    code: ErrorCode::Internal,
                    message: tr!("データベースが使用中です", "The database is busy").into(),
                    retryable: true,
                    detail_id: Some(id),
                };
            }
            if f.code == rusqlite::ErrorCode::ConstraintViolation {
                return AppError {
                    code: ErrorCode::Conflict,
                    message: tr!(
                        "データの整合性制約に違反しました",
                        "A data integrity constraint was violated"
                    )
                    .into(),
                    retryable: false,
                    detail_id: Some(id),
                };
            }
        }
        AppError {
            code: ErrorCode::Internal,
            message: tr!(
                "データベース操作に失敗しました",
                "A database operation failed"
            )
            .into(),
            retryable: false,
            detail_id: Some(id),
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        let id = detail_id();
        log::error!("[{id}] io: {e}");
        let msg = match e.kind() {
            std::io::ErrorKind::NotFound => tr!(
                "ファイルまたはフォルダが見つかりません",
                "File or folder not found"
            ),
            std::io::ErrorKind::PermissionDenied => {
                tr!("アクセス権がありません", "Permission denied")
            }
            _ => tr!("ファイル操作に失敗しました", "A file operation failed"),
        };
        AppError {
            code: ErrorCode::Io,
            message: msg.into(),
            retryable: false,
            detail_id: Some(id),
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        let id = detail_id();
        log::error!("[{id}] json: {e}");
        AppError {
            code: ErrorCode::Internal,
            message: tr!("データの解釈に失敗しました", "Couldn't parse the data").into(),
            retryable: false,
            detail_id: Some(id),
        }
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
