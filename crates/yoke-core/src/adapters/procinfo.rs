//! プロセスの識別とsignal。PID再利用で別プロセスを停止しないよう、開始時刻で所有権を確認する。
//! 同名CLIをまとめてkillせず、起動したプロセスグループと子孫だけを対象にする。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessIdentity {
    pub pid: i32,
    pub pgid: i32,
    /// 起動時刻（UNIX秒+マイクロ秒）。PID再利用の判定に使う。
    pub start_time: Option<String>,
}

#[cfg(target_os = "macos")]
pub fn start_time(pid: i32) -> Option<String> {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    let n = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            &mut info as *mut _ as *mut libc::c_void,
            size,
        )
    };
    if n != size {
        return None;
    }
    Some(format!(
        "{}.{:06}",
        info.pbi_start_tvsec, info.pbi_start_tvusec
    ))
}

#[cfg(not(target_os = "macos"))]
pub fn start_time(pid: i32) -> Option<String> {
    let out = std::process::Command::new("ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// プロセス名（表示用。シェルペインで前面に何が動いているかを示す）。
#[cfg(target_os = "macos")]
pub fn name(pid: i32) -> Option<String> {
    let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_bsdinfo>() as i32;
    let n = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTBSDINFO,
            0,
            &mut info as *mut _ as *mut libc::c_void,
            size,
        )
    };
    if n != size {
        return None;
    }
    let raw = if info.pbi_name[0] != 0 {
        &info.pbi_name[..]
    } else {
        &info.pbi_comm[..]
    };
    let bytes: Vec<u8> = raw
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8)
        .collect();
    let s = String::from_utf8_lossy(&bytes).to_string();
    if s.is_empty() { None } else { Some(s) }
}

#[cfg(not(target_os = "macos"))]
pub fn name(pid: i32) -> Option<String> {
    let out = std::process::Command::new("ps")
        .args(["-o", "comm=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

pub fn identity(pid: i32, pgid: i32) -> ProcessIdentity {
    ProcessIdentity {
        pid,
        pgid,
        start_time: start_time(pid),
    }
}

pub fn is_alive(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    let r = unsafe { libc::kill(pid, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// 記録した識別情報と同じプロセスが今も存在するか。開始時刻が取れなければfalse（安全側）。
pub fn same_process_alive(id: &ProcessIdentity) -> bool {
    if !is_alive(id.pid) {
        return false;
    }
    match (&id.start_time, start_time(id.pid)) {
        (Some(a), Some(b)) => *a == b,
        _ => false,
    }
}

/// 記録したプロセスがもう存在しないと確かめられたか。開始時刻を読めないときはfalse（残っているとみなす）。
pub fn confirmed_gone(id: &ProcessIdentity) -> bool {
    if !is_alive(id.pid) {
        return true;
    }
    match (&id.start_time, start_time(id.pid)) {
        (Some(a), Some(b)) => *a != b,
        _ => false,
    }
}

pub fn signal_group(pgid: i32, sig: i32) -> std::io::Result<()> {
    if pgid <= 1 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "invalid pgid",
        ));
    }
    let r = unsafe { libc::killpg(pgid, sig) };
    if r == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

pub fn signal_pid(pid: i32, sig: i32) -> std::io::Result<()> {
    if pid <= 1 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "invalid pid",
        ));
    }
    let r = unsafe { libc::kill(pid, sig) };
    if r == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// rootの子孫プロセス（pid, pgid）。別プロセスグループへ移った子も含める。
pub fn descendants(root: i32) -> Vec<(i32, i32)> {
    let Ok(out) = std::process::Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid=,pgid="])
        .output()
    else {
        return vec![];
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let rows: Vec<(i32, i32, i32)> = text
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace().map(|x| x.parse::<i32>().ok());
            Some((it.next()??, it.next()??, it.next()??))
        })
        .collect();
    let mut result = vec![];
    let mut frontier = vec![root];
    while let Some(p) = frontier.pop() {
        for (pid, ppid, pgid) in &rows {
            if *ppid == p && !result.iter().any(|(x, _)| x == pid) {
                result.push((*pid, *pgid));
                frontier.push(*pid);
            }
        }
        if result.len() > 4096 {
            break;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_of_self_is_stable_and_pid_reuse_is_detected() {
        let me = std::process::id() as i32;
        let id = identity(me, me);
        assert!(id.start_time.is_some());
        assert!(same_process_alive(&id));
        let fake = ProcessIdentity {
            start_time: Some("1.000000".into()),
            ..id
        };
        assert!(
            !same_process_alive(&fake),
            "different start time must not be treated as ours"
        );
    }

    #[test]
    fn descendants_finds_child() {
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("5")
            .spawn()
            .unwrap();
        let ds = descendants(std::process::id() as i32);
        assert!(ds.iter().any(|(p, _)| *p == child.id() as i32));
        child.kill().unwrap();
        child.wait().unwrap();
    }
}
