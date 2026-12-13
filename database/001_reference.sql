-- Agent Harbor reference schema v1. This is a design starting point, not an executed app migration.
PRAGMA foreign_keys = ON;

CREATE TABLE projects (
  id TEXT PRIMARY KEY,
  canonical_path TEXT NOT NULL UNIQUE,
  git_root TEXT,
  display_name TEXT NOT NULL,
  timezone TEXT NOT NULL DEFAULT 'Asia/Tokyo',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE tasks (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id),
  title TEXT NOT NULL,
  objective TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL CHECK(status IN ('open','ready','in_progress','resolved','pending','closed')),
  pending_reason TEXT,
  revision INTEGER NOT NULL DEFAULT 1 CHECK(revision >= 1),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE accounts (
  id TEXT PRIMARY KEY,
  adapter TEXT NOT NULL CHECK(adapter IN ('claude_code','codex')),
  opaque_subject TEXT NOT NULL,
  display_name TEXT NOT NULL,
  auth_kind TEXT,
  UNIQUE(adapter, opaque_subject)
);
CREATE TABLE profiles (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  revision INTEGER NOT NULL CHECK(revision >= 1),
  config_json TEXT NOT NULL CHECK(json_valid(config_json)),
  updated_at TEXT NOT NULL
);
CREATE TABLE sessions (
  id TEXT PRIMARY KEY,
  task_id TEXT NOT NULL REFERENCES tasks(id),
  adapter TEXT NOT NULL CHECK(adapter IN ('claude_code','codex')),
  account_id TEXT REFERENCES accounts(id),
  native_session_id TEXT,
  profile_snapshot_json TEXT NOT NULL CHECK(json_valid(profile_snapshot_json)),
  created_at TEXT NOT NULL,
  archived_at TEXT
);
CREATE TABLE worktrees (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id),
  canonical_path TEXT NOT NULL UNIQUE,
  branch TEXT NOT NULL,
  managed INTEGER NOT NULL CHECK(managed IN (0,1)),
  created_at TEXT NOT NULL
);
CREATE TABLE runs (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions(id),
  worktree_id TEXT REFERENCES worktrees(id),
  pid INTEGER,
  process_group_id INTEGER,
  process_identity_json TEXT CHECK(process_identity_json IS NULL OR json_valid(process_identity_json)),
  cwd TEXT NOT NULL,
  process_state TEXT NOT NULL CHECK(process_state IN ('starting','running','stopping','exited','failed','lost')),
  activity_state TEXT NOT NULL DEFAULT 'unknown' CHECK(activity_state IN ('unknown','working','awaiting_approval','awaiting_input','response_finished')),
  started_at TEXT NOT NULL,
  ended_at TEXT,
  exit_code INTEGER,
  capability_snapshot_json TEXT NOT NULL CHECK(json_valid(capability_snapshot_json))
);
CREATE TABLE attention_requests (
  id TEXT PRIMARY KEY,
  run_id TEXT NOT NULL REFERENCES runs(id),
  native_request_id TEXT,
  kind TEXT NOT NULL CHECK(kind IN ('approval','input','error','review')),
  state TEXT NOT NULL CHECK(state IN ('open','resolved','dismissed','stale')),
  summary TEXT NOT NULL,
  created_at TEXT NOT NULL,
  resolved_at TEXT
);
CREATE TABLE observations (
  event_id TEXT PRIMARY KEY,
  source_key TEXT NOT NULL,
  dedup_key TEXT NOT NULL,
  schema_version INTEGER NOT NULL,
  event_type TEXT NOT NULL,
  scope_kind TEXT NOT NULL CHECK(scope_kind IN ('run','session','account','project','task','personal')),
  scope_id TEXT NOT NULL,
  project_id TEXT REFERENCES projects(id),
  task_id TEXT REFERENCES tasks(id),
  run_id TEXT REFERENCES runs(id),
  observed_at TEXT NOT NULL,
  received_at TEXT NOT NULL,
  quality TEXT NOT NULL CHECK(quality IN ('reported','derived','estimated','unknown')),
  normalized_json TEXT NOT NULL CHECK(json_valid(normalized_json)),
  UNIQUE(source_key, dedup_key),
  CHECK(scope_kind <> 'account' OR (project_id IS NULL AND task_id IS NULL AND run_id IS NULL)),
  CHECK(scope_kind <> 'run' OR (run_id IS NOT NULL AND scope_id = run_id))
);
CREATE INDEX observations_scope_time ON observations(scope_kind, scope_id, observed_at);
-- Compact receipts survive raw-observation retention; do not cascade-delete them.
CREATE TABLE ingest_receipts (
  source_key TEXT NOT NULL,
  dedup_key TEXT NOT NULL,
  first_event_id TEXT NOT NULL,
  observed_at TEXT NOT NULL,
  received_at TEXT NOT NULL,
  PRIMARY KEY(source_key, dedup_key)
);
CREATE TABLE usage_series (
  id TEXT PRIMARY KEY,
  scope_kind TEXT NOT NULL CHECK(scope_kind IN ('run','session','account')),
  scope_id TEXT NOT NULL,
  metric TEXT NOT NULL,
  unit TEXT NOT NULL CHECK(unit IN ('tokens','USD')),
  model TEXT,
  source_key TEXT NOT NULL,
  epoch TEXT NOT NULL,
  dimensions_json TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(dimensions_json)),
  series_key TEXT NOT NULL UNIQUE,
  coverage TEXT NOT NULL CHECK(coverage IN ('complete_for_run','since_attach','native_period','unknown')),
  last_sequence INTEGER,
  last_observed_at TEXT,
  last_cumulative REAL CHECK(last_cumulative IS NULL OR last_cumulative >= 0),
  local_total REAL NOT NULL DEFAULT 0 CHECK(local_total >= 0)
);
CREATE TABLE usage_samples (
  id TEXT PRIMARY KEY,
  observation_id TEXT UNIQUE REFERENCES observations(event_id) ON DELETE SET NULL,
  series_id TEXT NOT NULL REFERENCES usage_series(id),
  mode TEXT NOT NULL CHECK(mode IN ('counter_delta','counter_cumulative','bucket_snapshot')),
  reported_value REAL CHECK(reported_value IS NULL OR reported_value >= 0),
  applied_delta REAL CHECK(applied_delta IS NULL OR applied_delta >= 0),
  period_start TEXT,
  period_end TEXT,
  observed_at TEXT NOT NULL,
  CHECK(mode <> 'bucket_snapshot' OR (period_start IS NOT NULL AND period_end IS NOT NULL AND period_end > period_start))
);
CREATE TABLE usage_buckets (
  series_id TEXT NOT NULL REFERENCES usage_series(id),
  period_start TEXT NOT NULL,
  period_end TEXT NOT NULL,
  value REAL NOT NULL CHECK(value >= 0),
  source_observed_at TEXT NOT NULL,
  PRIMARY KEY(series_id, period_start, period_end),
  CHECK(period_end > period_start)
);
CREATE TABLE daily_rollups (
  projection_key TEXT NOT NULL,
  timezone TEXT NOT NULL,
  day TEXT NOT NULL,
  scope_kind TEXT NOT NULL,
  scope_id TEXT NOT NULL,
  metric TEXT NOT NULL,
  value REAL NOT NULL CHECK(value >= 0),
  coverage_json TEXT NOT NULL CHECK(json_valid(coverage_json)),
  checkpoint_json TEXT NOT NULL CHECK(json_valid(checkpoint_json)),
  PRIMARY KEY(projection_key, timezone, day)
);
CREATE TABLE account_quotas (
  account_id TEXT NOT NULL REFERENCES accounts(id),
  window_id TEXT NOT NULL,
  used_percentage REAL CHECK(used_percentage IS NULL OR (used_percentage >= 0 AND used_percentage <= 100)),
  window_duration_mins INTEGER,
  resets_at TEXT,
  observed_at TEXT NOT NULL,
  source TEXT NOT NULL,
  PRIMARY KEY(account_id, window_id)
);
CREATE TABLE knowledge_items (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK(kind IN ('memory','rule','native_auto_memory')),
  title TEXT NOT NULL,
  scope_kind TEXT NOT NULL CHECK(scope_kind IN ('personal','project','task')),
  scope_id TEXT,
  source_kind TEXT NOT NULL CHECK(source_kind IN ('managed','native_reference')),
  source_path TEXT NOT NULL,
  source_reference TEXT,
  verification_status TEXT NOT NULL CHECK(verification_status IN ('draft','confirmed','needs_review')),
  tags_json TEXT NOT NULL DEFAULT '[]' CHECK(json_valid(tags_json)),
  content_hash TEXT NOT NULL,
  revision INTEGER NOT NULL CHECK(revision >= 1),
  updated_at TEXT NOT NULL,
  archived_at TEXT,
  CHECK((scope_kind = 'personal' AND scope_id IS NULL) OR (scope_kind <> 'personal' AND scope_id IS NOT NULL))
);
CREATE TABLE knowledge_revisions (
  item_id TEXT NOT NULL REFERENCES knowledge_items(id),
  revision INTEGER NOT NULL,
  body TEXT NOT NULL,
  content_hash TEXT NOT NULL,
  created_at TEXT NOT NULL,
  PRIMARY KEY(item_id, revision)
);
CREATE TABLE skills (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL,
  source_kind TEXT NOT NULL CHECK(source_kind IN ('managed','native_reference','vendor')),
  canonical_directory TEXT NOT NULL,
  revision INTEGER NOT NULL CHECK(revision >= 1),
  content_hash TEXT NOT NULL,
  compatibility_json TEXT NOT NULL CHECK(json_valid(compatibility_json)),
  read_only INTEGER NOT NULL CHECK(read_only IN (0,1)),
  updated_at TEXT NOT NULL
);
CREATE TABLE skill_revisions (
  skill_id TEXT NOT NULL REFERENCES skills(id),
  revision INTEGER NOT NULL,
  bundle_root TEXT NOT NULL,
  manifest_json TEXT NOT NULL CHECK(json_valid(manifest_json)),
  created_at TEXT NOT NULL,
  PRIMARY KEY(skill_id, revision)
);
CREATE TABLE deployments (
  id TEXT PRIMARY KEY,
  artifact_kind TEXT NOT NULL CHECK(artifact_kind IN ('knowledge','skill')),
  artifact_id TEXT NOT NULL,
  artifact_revision INTEGER NOT NULL,
  adapter TEXT NOT NULL CHECK(adapter IN ('claude_code','codex')),
  target_path TEXT,
  target_scope_json TEXT NOT NULL CHECK(json_valid(target_scope_json)),
  state TEXT NOT NULL CHECK(state IN ('draft','prepared','deployed','read_confirmed','outdated','conflict','unsupported')),
  expected_hash TEXT,
  result_hash TEXT,
  evidence_json TEXT CHECK(evidence_json IS NULL OR json_valid(evidence_json)),
  updated_at TEXT NOT NULL
);
CREATE TABLE skill_invocations (
  id TEXT PRIMARY KEY,
  run_id TEXT NOT NULL REFERENCES runs(id),
  skill_id TEXT REFERENCES skills(id),
  skill_revision INTEGER,
  native_call_id TEXT,
  source TEXT NOT NULL,
  observed_at TEXT NOT NULL
);
CREATE TABLE operation_requests (
  request_id TEXT PRIMARY KEY,
  operation TEXT NOT NULL,
  request_hash TEXT NOT NULL,
  state TEXT NOT NULL CHECK(state IN ('pending','completed','failed')),
  result_json TEXT CHECK(result_json IS NULL OR json_valid(result_json)),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE projection_checkpoints (
  projection_id TEXT PRIMARY KEY,
  checkpoint_json TEXT NOT NULL CHECK(json_valid(checkpoint_json)),
  updated_at TEXT NOT NULL
);
CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value_json TEXT NOT NULL CHECK(json_valid(value_json))
);
