//! `yoke-cli` を PATH に入れるシンボリックリンク（既定は `~/.local/bin/yoke-cli`）。
//! 既存の通常ファイルや別の場所を指すリンクは置き換えない。
use crate::error::{AppError, Result};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use yoke_i18n::trf;

pub fn default_link_path() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(|h| PathBuf::from(h).join(".local/bin/yoke-cli"))
}

#[derive(Debug, PartialEq, Eq)]
pub enum LinkState {
    /// 同梱の yoke-cli がない（開発ビルドで未準備など）
    TargetMissing,
    Missing,
    Linked,
    /// 別の場所を指すリンク（壊れたリンクを含む）
    OtherLink(PathBuf),
    /// リンクではないファイル・フォルダ
    Occupied,
}

impl LinkState {
    fn code(&self) -> &'static str {
        match self {
            LinkState::TargetMissing => "target_missing",
            LinkState::Missing => "missing",
            LinkState::Linked => "linked",
            LinkState::OtherLink(_) => "other_link",
            LinkState::Occupied => "occupied",
        }
    }
}

pub fn state(target: &Path, link: &Path) -> LinkState {
    if !target.is_file() {
        return LinkState::TargetMissing;
    }
    let Ok(meta) = std::fs::symlink_metadata(link) else {
        return LinkState::Missing;
    };
    if !meta.file_type().is_symlink() {
        return LinkState::Occupied;
    }
    match std::fs::read_link(link) {
        Ok(dest) if dest == target => LinkState::Linked,
        Ok(dest) => LinkState::OtherLink(dest),
        Err(_) => LinkState::Occupied,
    }
}

fn dir_in_path(dir: &Path) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d == dir))
        .unwrap_or(false)
}

pub fn status(target: &Path, link: &Path) -> Value {
    let st = state(target, link);
    let dir = link.parent().unwrap_or(Path::new("/"));
    json!({
        "state": st.code(),
        "target": crate::util::display_path(target),
        "linkPath": crate::util::display_path(link),
        "linkDir": crate::util::display_path(dir),
        "otherTarget": match &st { LinkState::OtherLink(d) => Some(crate::util::display_path(d)), _ => None },
        // GUIアプリのPATHはログインシェルと異なることがあるため、参考値として返す
        "dirInAppPath": dir_in_path(dir),
    })
}

/// リンクを作る。作成済みなら何もしない。置き換えが必要な場合は CONFLICT。
pub fn install(target: &Path, link: &Path) -> Result<Value> {
    match state(target, link) {
        LinkState::TargetMissing => {
            return Err(AppError::not_found(trf!(
                "同梱の yoke-cli が見つかりません: {}",
                "The bundled yoke-cli was not found: {}",
                crate::util::display_path(target)
            )));
        }
        LinkState::Linked => return Ok(status(target, link)),
        LinkState::OtherLink(dest) => {
            return Err(AppError::conflict(trf!(
                "{} は別の場所（{}）を指しています。置き換える場合は手動で削除してください",
                "{} points elsewhere ({}). Delete it manually to replace it",
                crate::util::display_path(link),
                crate::util::display_path(&dest)
            )));
        }
        LinkState::Occupied => {
            return Err(AppError::conflict(trf!(
                "{} に別のファイルがあります。置き換えません",
                "Another file exists at {}. It won't be replaced",
                crate::util::display_path(link)
            )));
        }
        LinkState::Missing => {}
    }
    if let Some(dir) = link.parent() {
        std::fs::create_dir_all(dir).map_err(|e| {
            AppError::io(trf!(
                "{} を作れません: {e}",
                "Can't create {}: {e}",
                crate::util::display_path(dir)
            ))
        })?;
    }
    std::os::unix::fs::symlink(target, link).map_err(|e| {
        AppError::io(trf!(
            "{} を作れません: {e}",
            "Can't create {}: {e}",
            crate::util::display_path(link)
        ))
    })?;
    Ok(status(target, link))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_link_and_never_replaces_other_files() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("app/yoke-cli");
        let link = tmp.path().join("home/.local/bin/yoke-cli");
        assert_eq!(state(&target, &link), LinkState::TargetMissing);
        assert!(install(&target, &link).is_err());

        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, "bin").unwrap();
        assert_eq!(state(&target, &link), LinkState::Missing);
        let v = install(&target, &link).unwrap();
        assert_eq!(v["state"], "linked");
        assert_eq!(std::fs::read_link(&link).unwrap(), target);
        assert_eq!(install(&target, &link).unwrap()["state"], "linked");

        std::fs::remove_file(&link).unwrap();
        let other = tmp.path().join("other");
        std::os::unix::fs::symlink(&other, &link).unwrap();
        assert_eq!(state(&target, &link), LinkState::OtherLink(other.clone()));
        let e = install(&target, &link).unwrap_err();
        assert_eq!(e.code, crate::error::ErrorCode::Conflict);
        assert_eq!(std::fs::read_link(&link).unwrap(), other, "置き換えない");

        std::fs::remove_file(&link).unwrap();
        std::fs::write(&link, "user script").unwrap();
        assert_eq!(state(&target, &link), LinkState::Occupied);
        assert!(install(&target, &link).is_err());
        assert_eq!(std::fs::read_to_string(&link).unwrap(), "user script");
    }
}
