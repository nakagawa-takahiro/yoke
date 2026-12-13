-- yoke schema v6. yoke-cli（制御ソケット）からの操作（docs/15-cli-control-plan.md）。
-- runs.parent_run_id：yoke-cli で run から起動したときの親の run（経歴の「起動元」と、起動の深さの上限に使う）。
-- control_audit：制御ソケット経由の write / act の記録（誰が・何を・どうなったか）。

ALTER TABLE runs ADD COLUMN parent_run_id TEXT REFERENCES runs(id);

CREATE TABLE control_audit (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at TEXT NOT NULL,
  caller_kind TEXT NOT NULL CHECK (caller_kind IN ('human', 'run')),
  caller_run_id TEXT,
  method TEXT NOT NULL,
  level TEXT NOT NULL CHECK (level IN ('write', 'act')),
  target TEXT,
  outcome TEXT NOT NULL CHECK (outcome IN ('ok', 'error', 'denied')),
  message TEXT
);
CREATE INDEX control_audit_at ON control_audit(at);
