-- 会話の分岐元。CLIプロセスの親子関係（runs.parent_run_id）とは別に保持する。
CREATE TABLE session_forks (
    session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
    source_run_id TEXT REFERENCES runs(id) ON DELETE SET NULL,
    source_item_id TEXT NOT NULL,
    created_at TEXT NOT NULL
);
