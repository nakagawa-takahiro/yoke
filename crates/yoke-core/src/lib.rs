//! yoke core: ドメイン（純粋）・永続化・CLIアダプタ・アプリケーションサービス。
//! Tauriに依存しないため `cargo test -p yoke-core` で検証できる。
#![allow(clippy::too_many_arguments, clippy::type_complexity)]
pub mod adapters;
pub mod app;
pub mod domain;
pub mod error;
pub mod persistence;
pub mod util;
