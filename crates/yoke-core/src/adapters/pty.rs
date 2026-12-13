//! PTYのsupervisor。各runはPTYペア、子プロセス群、入力writer、出力reader、終了監視、bounded queueを持つ。
//! 画面の購読有無に関係なくプロセスを保持し、購読解除でCLIを終了させない。
//!
//! 出力はバイト列のまま扱う（UTF-8の分割はxterm側で処理）。reader→forwarderは有界キューで、
//! UIの確認応答（ack）が追いつかない場合はreaderが待つ＝PTYのbackpressureになる（黙って捨てない）。

use super::procinfo::{self, ProcessIdentity};
use parking_lot::{Condvar, Mutex};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use yoke_i18n::tr;

const READ_CHUNK: usize = 64 * 1024;
const QUEUE_CHUNKS: usize = 32;
const BATCH_MAX: usize = 256 * 1024;
const RING_CAP: usize = 2 * 1024 * 1024;
const UNACKED_HIGH: usize = 1024 * 1024;
const ACK_STALL_TIMEOUT: Duration = Duration::from_secs(5);
pub const MAX_INPUT_CHUNK: usize = 64 * 1024;

#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub run_id: String,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env_set: Vec<(String, String)>,
    pub env_remove: Vec<String>,
    pub rows: u16,
    pub cols: u16,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExitInfo {
    pub exit_code: Option<i64>,
    pub signal: Option<String>,
    pub stop_requested: bool,
    /// 終了後も残っている子孫プロセス（自動では止めない）
    pub leftover: Vec<ProcessIdentity>,
}

pub trait RunObserver: Send + Sync + 'static {
    fn on_exit(&self, run_id: &str, info: ExitInfo);
    fn on_output_detached(&self, _run_id: &str, _reason: &str) {}
}

/// UIへの出力。trueを返す限り購読を続ける。
pub type FrameSink = Box<dyn FnMut(u64, &[u8]) -> bool + Send>;

struct OutputState {
    ring: VecDeque<u8>,
    seq: u64,
    sink: Option<FrameSink>,
    closed: bool,
}

struct RunHandle {
    pid: i32,
    pgid: i32,
    identity: ProcessIdentity,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    out: Mutex<OutputState>,
    out_cv: Condvar,
    /// UIが未確認の送信済みバイト数（ロック外で更新し、sink内からのackでも詰まらない）
    unacked: AtomicUsize,
    exited: AtomicBool,
    stop_requested: AtomicBool,
    known_descendants: Mutex<Vec<ProcessIdentity>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpawnResult {
    pub pid: i32,
    pub pgid: i32,
    pub identity: ProcessIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StopMode {
    /// Ctrl-C（0x03）を端末へ送る。CLI本来の中断操作。
    Interrupt,
    /// SIGINT→猶予→SIGTERM（プロセスグループと子孫）。
    Graceful,
    /// SIGKILL。明示操作のみ。
    Force,
    /// 端末を閉じる（ターミナルのタブを閉じるのと同じ）：SIGHUP→猶予→SIGTERM＋PTYを閉じる→猶予→SIGKILL。
    /// 対話シェルはSIGINT/SIGTERMを無視するため、シェルペインを閉じるときに使う。
    Hangup,
}

pub struct Supervisor {
    runs: Mutex<HashMap<String, Arc<RunHandle>>>,
    observer: Arc<dyn RunObserver>,
}

impl Supervisor {
    pub fn new(observer: Arc<dyn RunObserver>) -> Arc<Self> {
        Arc::new(Self {
            runs: Mutex::new(HashMap::new()),
            observer,
        })
    }

    pub fn spawn(self: &Arc<Self>, spec: LaunchSpec) -> std::io::Result<SpawnResult> {
        let pty = native_pty_system();
        let pair = pty
            .openpty(PtySize {
                rows: spec.rows.clamp(2, 1000),
                cols: spec.cols.clamp(2, 1000),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| std::io::Error::other(format!("openpty: {e}")))?;
        let mut cmd = CommandBuilder::new(&spec.program);
        cmd.args(&spec.args);
        cmd.cwd(&spec.cwd);
        for k in &spec.env_remove {
            cmd.env_remove(k);
        }
        for (k, v) in &spec.env_set {
            cmd.env(k, v);
        }
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| std::io::Error::other(format!("spawn: {e}")))?;
        drop(pair.slave);
        let pid = child
            .process_id()
            .map(|p| p as i32)
            .ok_or_else(|| std::io::Error::other("no pid"))?;
        // portable-ptyはsetsid()で子をセッションリーダーにするため pgid == pid
        let pgid = pid;
        let identity = procinfo::identity(pid, pgid);
        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| std::io::Error::other(format!("reader: {e}")))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| std::io::Error::other(format!("writer: {e}")))?;
        let handle = Arc::new(RunHandle {
            pid,
            pgid,
            identity: identity.clone(),
            writer: Mutex::new(Some(writer)),
            master: Mutex::new(Some(pair.master)),
            killer: Mutex::new(child.clone_killer()),
            out: Mutex::new(OutputState {
                ring: VecDeque::new(),
                seq: 0,
                sink: None,
                closed: false,
            }),
            out_cv: Condvar::new(),
            unacked: AtomicUsize::new(0),
            exited: AtomicBool::new(false),
            stop_requested: AtomicBool::new(false),
            known_descendants: Mutex::new(vec![]),
        });
        self.runs.lock().insert(spec.run_id.clone(), handle.clone());

        let (tx, rx) = crossbeam_channel::bounded::<Vec<u8>>(QUEUE_CHUNKS);
        // reader
        std::thread::Builder::new()
            .name(format!("pty-read-{}", spec.run_id))
            .spawn(move || {
                let mut reader = reader;
                let mut buf = vec![0u8; READ_CHUNK];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            if tx.send(buf[..n].to_vec()).is_err() {
                                break;
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
            })?;
        // forwarder（batching）
        let h2 = handle.clone();
        let obs2 = self.observer.clone();
        let rid2 = spec.run_id.clone();
        std::thread::Builder::new()
            .name(format!("pty-fwd-{}", spec.run_id))
            .spawn(move || {
                while let Ok(first) = rx.recv() {
                    let mut batch = first;
                    while batch.len() < BATCH_MAX {
                        match rx.try_recv() {
                            Ok(more) => batch.extend_from_slice(&more),
                            Err(_) => break,
                        }
                    }
                    deliver(&h2, &batch, &obs2, &rid2);
                }
                let mut st = h2.out.lock();
                st.closed = true;
                h2.out_cv.notify_all();
            })?;
        // 子孫の定期記録（自然終了後に残ったプロセスを提示するため）
        let h3 = handle.clone();
        std::thread::Builder::new()
            .name(format!("pty-desc-{}", spec.run_id))
            .spawn(move || {
                while !h3.exited.load(Ordering::SeqCst) {
                    let ds: Vec<ProcessIdentity> = procinfo::descendants(h3.pid)
                        .into_iter()
                        .map(|(p, g)| procinfo::identity(p, g))
                        .collect();
                    if !ds.is_empty() {
                        let mut known = h3.known_descendants.lock();
                        for d in ds {
                            if !known
                                .iter()
                                .any(|k| k.pid == d.pid && k.start_time == d.start_time)
                            {
                                known.push(d);
                            }
                        }
                        if known.len() > 256 {
                            let excess = known.len() - 256;
                            known.drain(0..excess);
                        }
                    }
                    for _ in 0..30 {
                        if h3.exited.load(Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            })?;
        // 終了監視
        let h4 = handle.clone();
        let obs4 = self.observer.clone();
        let rid4 = spec.run_id.clone();
        std::thread::Builder::new()
            .name(format!("pty-wait-{}", spec.run_id))
            .spawn(move || {
                let status = child.wait();
                h4.exited.store(true, Ordering::SeqCst);
                // 残りの出力を流し切る（最大1秒）
                {
                    let mut st = h4.out.lock();
                    let deadline = Instant::now() + Duration::from_secs(1);
                    while !st.closed {
                        if h4.out_cv.wait_until(&mut st, deadline).timed_out() {
                            break;
                        }
                    }
                }
                *h4.writer.lock() = None;
                *h4.master.lock() = None;
                let (exit_code, signal) = match &status {
                    Ok(s) => {
                        let sig = s.signal().map(|x| x.to_string());
                        (
                            if sig.is_some() {
                                None
                            } else {
                                Some(s.exit_code() as i64)
                            },
                            sig,
                        )
                    }
                    Err(_) => (None, Some("unknown".into())),
                };
                let leftover: Vec<ProcessIdentity> = h4
                    .known_descendants
                    .lock()
                    .iter()
                    .filter(|d| procinfo::same_process_alive(d))
                    .cloned()
                    .collect();
                obs4.on_exit(
                    &rid4,
                    ExitInfo {
                        exit_code,
                        signal,
                        stop_requested: h4.stop_requested.load(Ordering::SeqCst),
                        leftover,
                    },
                );
            })?;
        Ok(SpawnResult {
            pid,
            pgid,
            identity,
        })
    }

    fn get(&self, run_id: &str) -> Option<Arc<RunHandle>> {
        self.runs.lock().get(run_id).cloned()
    }

    pub fn is_live(&self, run_id: &str) -> bool {
        self.get(run_id)
            .is_some_and(|h| !h.exited.load(Ordering::SeqCst))
    }

    pub fn live_runs(&self) -> Vec<String> {
        self.runs
            .lock()
            .iter()
            .filter(|(_, h)| !h.exited.load(Ordering::SeqCst))
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// 出力購読。保持している直近の出力を先に流し、その後ライブ出力を送る。
    pub fn attach(&self, run_id: &str, mut sink: FrameSink) -> Option<AttachInfo> {
        let h = self.get(run_id)?;
        let mut st = h.out.lock();
        h.unacked.store(0, Ordering::SeqCst);
        let replay: Vec<u8> = st.ring.iter().copied().collect();
        let mut ok = true;
        for chunk in replay.chunks(BATCH_MAX) {
            if !sink(st.seq, chunk) {
                ok = false;
                break;
            }
        }
        if ok {
            st.sink = Some(sink);
        }
        h.unacked.store(0, Ordering::SeqCst);
        h.out_cv.notify_all();
        Some(AttachInfo {
            replayed_bytes: replay.len(),
            seq: st.seq,
            exited: h.exited.load(Ordering::SeqCst),
        })
    }

    pub fn detach(&self, run_id: &str) {
        if let Some(h) = self.get(run_id) {
            let mut st = h.out.lock();
            st.sink = None;
            h.unacked.store(0, Ordering::SeqCst);
            h.out_cv.notify_all();
        }
    }

    pub fn ack(&self, run_id: &str, bytes: usize) {
        if let Some(h) = self.get(run_id) {
            #[allow(deprecated)]
            let _ = h
                .unacked
                .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |u| {
                    Some(u.saturating_sub(bytes))
                });
            h.out_cv.notify_all();
        }
    }

    pub fn write(&self, run_id: &str, bytes: &[u8]) -> std::io::Result<()> {
        if bytes.len() > MAX_INPUT_CHUNK {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "input chunk too large",
            ));
        }
        let h = self
            .get(run_id)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "run not managed"))?;
        if h.exited.load(Ordering::SeqCst) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "process exited",
            ));
        }
        let mut w = h.writer.lock();
        let w = w
            .as_mut()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::BrokenPipe, "pty closed"))?;
        w.write_all(bytes)?;
        w.flush()
    }

    pub fn resize(&self, run_id: &str, rows: u16, cols: u16) -> std::io::Result<()> {
        if !(2..=1000).contains(&rows) || !(2..=1000).contains(&cols) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "size out of range",
            ));
        }
        let h = self
            .get(run_id)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "run not managed"))?;
        let m = h.master.lock();
        if let Some(m) = m.as_ref() {
            m.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| std::io::Error::other(e.to_string()))?;
        }
        Ok(())
    }

    /// 停止。管理しているプロセスグループと子孫だけを対象にする。
    pub fn stop(&self, run_id: &str, mode: StopMode) -> std::io::Result<()> {
        let h = self
            .get(run_id)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "run not managed"))?;
        if h.exited.load(Ordering::SeqCst) {
            return Ok(());
        }
        match mode {
            StopMode::Interrupt => self.write(run_id, &[0x03]),
            StopMode::Graceful => {
                h.stop_requested.store(true, Ordering::SeqCst);
                let h2 = h.clone();
                std::thread::spawn(move || {
                    let targets = snapshot_targets(&h2);
                    let _ = procinfo::signal_group(h2.pgid, libc::SIGINT);
                    if wait_exit(&h2, Duration::from_millis(1500)) {
                        terminate_leftovers(&targets, libc::SIGTERM);
                        return;
                    }
                    let _ = procinfo::signal_group(h2.pgid, libc::SIGTERM);
                    terminate_leftovers(&targets, libc::SIGTERM);
                    // PTYを閉じるとSIGHUPも届く
                    if !wait_exit(&h2, Duration::from_secs(5)) {
                        *h2.master.lock() = None;
                    }
                });
                Ok(())
            }
            StopMode::Hangup => {
                h.stop_requested.store(true, Ordering::SeqCst);
                let h2 = h.clone();
                std::thread::spawn(move || {
                    let targets = snapshot_targets(&h2);
                    let _ = procinfo::signal_group(h2.pgid, libc::SIGHUP);
                    terminate_leftovers(&targets, libc::SIGHUP);
                    if wait_exit(&h2, Duration::from_millis(1500)) {
                        terminate_leftovers(&targets, libc::SIGTERM);
                        return;
                    }
                    let _ = procinfo::signal_group(h2.pgid, libc::SIGTERM);
                    terminate_leftovers(&targets, libc::SIGTERM);
                    *h2.master.lock() = None;
                    if !wait_exit(&h2, Duration::from_secs(3)) {
                        let _ = procinfo::signal_group(h2.pgid, libc::SIGKILL);
                        terminate_leftovers(&targets, libc::SIGKILL);
                        let _ = h2.killer.lock().kill();
                    }
                });
                Ok(())
            }
            StopMode::Force => {
                h.stop_requested.store(true, Ordering::SeqCst);
                let targets = snapshot_targets(&h);
                let _ = procinfo::signal_group(h.pgid, libc::SIGKILL);
                terminate_leftovers(&targets, libc::SIGKILL);
                let _ = h.killer.lock().kill();
                Ok(())
            }
        }
    }

    /// 自然終了後に残ったプロセスを明示操作で止める（識別情報が一致するものだけ）。
    pub fn terminate_identities(ids: &[ProcessIdentity]) -> usize {
        let mut n = 0;
        for id in ids {
            if procinfo::same_process_alive(id)
                && procinfo::signal_pid(id.pid, libc::SIGTERM).is_ok()
            {
                n += 1;
            }
        }
        n
    }

    pub fn identity(&self, run_id: &str) -> Option<(i32, i32, ProcessIdentity)> {
        self.get(run_id)
            .map(|h| (h.pid, h.pgid, h.identity.clone()))
    }

    /// アプリ終了時：全runを停止し、最大timeoutまで終了を待つ。
    pub fn stop_all(&self, timeout: Duration) {
        let ids = self.live_runs();
        for id in &ids {
            let _ = self.stop(id, StopMode::Graceful);
        }
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline && !self.live_runs().is_empty() {
            std::thread::sleep(Duration::from_millis(100));
        }
        for id in self.live_runs() {
            let _ = self.stop(&id, StopMode::Force);
        }
    }

    /// 端末の前面プロセスグループ（tcgetpgrp）。シェルが待機中ならシェル自身のpgid。
    pub fn foreground_pgid(&self, run_id: &str) -> Option<i32> {
        let h = self.get(run_id)?;
        if h.exited.load(Ordering::SeqCst) {
            return None;
        }
        let m = h.master.lock();
        m.as_ref()?.process_group_leader()
    }

    /// 終了済みrunの出力バッファを解放する。
    pub fn forget(&self, run_id: &str) {
        let mut runs = self.runs.lock();
        if runs
            .get(run_id)
            .is_some_and(|h| h.exited.load(Ordering::SeqCst))
        {
            runs.remove(run_id);
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachInfo {
    pub replayed_bytes: usize,
    pub seq: u64,
    pub exited: bool,
}

fn deliver(h: &RunHandle, batch: &[u8], obs: &Arc<dyn RunObserver>, run_id: &str) {
    let mut st = h.out.lock();
    st.ring.extend(batch.iter().copied());
    if st.ring.len() > RING_CAP {
        let excess = st.ring.len() - RING_CAP;
        st.ring.drain(0..excess);
        // 行の途中から始まらないよう次の改行まで進める
        if let Some(pos) = st.ring.iter().take(4096).position(|b| *b == b'\n') {
            st.ring.drain(0..=pos);
        }
    }
    st.seq += 1;
    let seq = st.seq;
    if st.sink.is_none() {
        return;
    }
    // ackが追いつくまで待つ（reader側が詰まり、CLIの書込が待たされる＝backpressure）
    let deadline = Instant::now() + ACK_STALL_TIMEOUT;
    while h.unacked.load(Ordering::SeqCst) > UNACKED_HIGH && st.sink.is_some() {
        // 取りこぼし防止のため短い間隔で再確認する
        h.out_cv.wait_for(&mut st, Duration::from_millis(20));
        if Instant::now() >= deadline {
            st.sink = None;
            h.unacked.store(0, Ordering::SeqCst);
            drop(st);
            obs.on_output_detached(run_id, tr!("表示側の応答がないため出力の送信を一時停止しました。再表示で直近の出力を再送します", "Output was paused because the display isn't responding. Show again resends recent output"));
            return;
        }
    }
    if let Some(sink) = st.sink.as_mut() {
        h.unacked.fetch_add(batch.len(), Ordering::SeqCst);
        if !sink(seq, batch) {
            st.sink = None;
        }
    }
}

fn snapshot_targets(h: &RunHandle) -> Vec<ProcessIdentity> {
    let mut t: Vec<ProcessIdentity> = procinfo::descendants(h.pid)
        .into_iter()
        .map(|(p, g)| procinfo::identity(p, g))
        .collect();
    for k in h.known_descendants.lock().iter() {
        if !t.iter().any(|x| x.pid == k.pid) {
            t.push(k.clone());
        }
    }
    t
}

fn terminate_leftovers(targets: &[ProcessIdentity], sig: i32) {
    for t in targets {
        if procinfo::same_process_alive(t) {
            let _ = procinfo::signal_pid(t.pid, sig);
        }
    }
}

fn wait_exit(h: &RunHandle, d: Duration) -> bool {
    let deadline = Instant::now() + d;
    while Instant::now() < deadline {
        if h.exited.load(Ordering::SeqCst) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    h.exited.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    struct Obs(Mutex<Option<mpsc::Sender<(String, ExitInfo)>>>);
    impl RunObserver for Obs {
        fn on_exit(&self, run_id: &str, info: ExitInfo) {
            if let Some(tx) = self.0.lock().as_ref() {
                let _ = tx.send((run_id.to_string(), info));
            }
        }
    }

    fn sup() -> (Arc<Supervisor>, mpsc::Receiver<(String, ExitInfo)>) {
        let (tx, rx) = mpsc::channel();
        (Supervisor::new(Arc::new(Obs(Mutex::new(Some(tx))))), rx)
    }

    fn spec(id: &str, program: &str, args: &[&str], cwd: PathBuf) -> LaunchSpec {
        LaunchSpec {
            run_id: id.into(),
            program: program.into(),
            args: args.iter().map(|s| s.to_string()).collect(),
            cwd,
            env_set: vec![("LANG".into(), "en_US.UTF-8".into())],
            env_remove: vec![],
            rows: 24,
            cols: 80,
        }
    }

    fn collect(s: &Arc<Supervisor>, id: &str) -> Arc<Mutex<Vec<u8>>> {
        let buf = Arc::new(Mutex::new(vec![]));
        let b2 = buf.clone();
        let s2 = s.clone();
        let id2 = id.to_string();
        s.attach(
            id,
            Box::new(move |_, bytes| {
                b2.lock().extend_from_slice(bytes);
                s2.ack(&id2, bytes.len());
                true
            }),
        )
        .unwrap();
        buf
    }

    #[test]
    fn runs_in_path_with_spaces_and_japanese_and_keeps_streams_separate() {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path().join("作業 フォルダ (x)&y");
        std::fs::create_dir_all(&cwd).unwrap();
        let (s, rx) = sup();
        // 引数配列で渡すのでシェル展開されない
        s.spawn(spec(
            "r1",
            "/bin/echo",
            &["$HOME", "日本語🙂", "a;b"],
            cwd.clone(),
        ))
        .unwrap();
        s.spawn(spec("r2", "/bin/pwd", &[], cwd.clone())).unwrap();
        let b1 = collect(&s, "r1");
        let b2 = collect(&s, "r2");
        let mut exits = [
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        ];
        exits.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(exits[0].1.exit_code, Some(0));
        std::thread::sleep(Duration::from_millis(100));
        let o1 = String::from_utf8_lossy(&b1.lock()).to_string();
        let o2 = String::from_utf8_lossy(&b2.lock()).to_string();
        assert!(o1.contains("$HOME 日本語🙂 a;b"), "{o1:?}");
        assert!(o2.contains("作業 フォルダ (x)&y"), "{o2:?}");
        assert!(!o1.contains("フォルダ"));
    }

    #[test]
    fn input_and_graceful_stop_with_child_process() {
        let dir = tempfile::tempdir().unwrap();
        let (s, rx) = sup();
        // シェル内で子プロセス(sleep)を起動し、停止で子も残らないこと
        s.spawn(spec(
            "r3",
            "/bin/sh",
            &[
                "-c",
                "sleep 30 & echo started; read line; echo got:$line; wait",
            ],
            dir.path().into(),
        ))
        .unwrap();
        let buf = collect(&s, "r3");
        std::thread::sleep(Duration::from_millis(400));
        s.write("r3", b"hello\n").unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(String::from_utf8_lossy(&buf.lock()).contains("got:hello"));
        let ds = procinfo::descendants(s.identity("r3").unwrap().0);
        s.stop("r3", StopMode::Graceful).unwrap();
        let (_, info) = rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(info.stop_requested);
        std::thread::sleep(Duration::from_millis(300));
        for (pid, _) in ds {
            assert!(!procinfo::is_alive(pid), "descendant {pid} left running");
        }
    }

    #[test]
    fn large_output_is_not_dropped_with_backpressure() {
        let dir = tempfile::tempdir().unwrap();
        let (s, rx) = sup();
        // 約3MBを出力。ack付き購読で全量が届くこと
        s.spawn(spec("r4", "/bin/sh", &["-c", "i=0; while [ $i -lt 30000 ]; do echo line-$i-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx; i=$((i+1)); done"], dir.path().into())).unwrap();
        let buf = collect(&s, "r4");
        rx.recv_timeout(Duration::from_secs(60)).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let text = String::from_utf8_lossy(&buf.lock()).to_string();
        assert!(text.contains("line-0-"));
        assert!(text.contains("line-29999-"));
        assert_eq!(text.matches("line-").count(), 30000);
    }
}
