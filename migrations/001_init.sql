PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS projects (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('active','paused','queued','archived')),
  phase TEXT NOT NULL CHECK (phase IN ('new','active','mature','maintenance')),
  goal TEXT NOT NULL,
  non_goals_json TEXT NOT NULL DEFAULT '[]',
  autonomy_level TEXT NOT NULL CHECK (autonomy_level IN ('L0','L1','L2','L3','L4')),
  risk_caps_json TEXT NOT NULL DEFAULT '{}',
  envelope_json TEXT NOT NULL DEFAULT '{}',
  attention_json TEXT NOT NULL DEFAULT '{}',
  state_json TEXT NOT NULL DEFAULT '{}',
  metrics_json TEXT NOT NULL DEFAULT '{}',
  memory_json TEXT NOT NULL DEFAULT '{}',
  is_demo INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS decisions (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  question TEXT NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('approve','choose','prioritize','accept_risk','review')),
  status TEXT NOT NULL CHECK (status IN ('open','decided','deferred','expired','cancelled')),
  priority TEXT NOT NULL CHECK (priority IN ('P0','P1','P2','P3')),
  impact TEXT NOT NULL CHECK (impact IN ('low','medium','high','critical')),
  reversibility TEXT NOT NULL CHECK (reversibility IN ('reversible','costly','irreversible')),
  risk_class TEXT NOT NULL CHECK (risk_class IN ('R0','R1','R2','R3')),
  cost_of_delay TEXT NOT NULL CHECK (cost_of_delay IN ('low','medium','high')),
  delay_impact TEXT,
  created_at TEXT NOT NULL,
  deadline TEXT,
  batch_id TEXT,
  requested_by TEXT NOT NULL,
  decision_maker TEXT NOT NULL DEFAULT 'human' CHECK (decision_maker = 'human'),
  recommendation_json TEXT NOT NULL,
  options_json TEXT NOT NULL,
  evidence_json TEXT NOT NULL,
  default_action_json TEXT NOT NULL,
  decided_json TEXT,
  links_json TEXT NOT NULL DEFAULT '[]',
  display_json TEXT NOT NULL DEFAULT '{}',
  is_demo INTEGER NOT NULL DEFAULT 0,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS batches (
  id TEXT PRIMARY KEY,
  date TEXT NOT NULL,
  window TEXT NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('decision','audit')),
  status TEXT NOT NULL CHECK (status IN ('planned','active','done','skipped')),
  project_ids_json TEXT NOT NULL DEFAULT '[]',
  decision_ids_json TEXT NOT NULL DEFAULT '[]',
  human_minutes INTEGER,
  outcome_json TEXT,
  is_demo INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS audits (
  id TEXT PRIMARY KEY,
  date TEXT NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('daily','weekly','incident')),
  summary TEXT NOT NULL,
  payload_json TEXT NOT NULL DEFAULT '{}',
  is_demo INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS actions (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  ts TEXT NOT NULL,
  actor TEXT NOT NULL,
  action TEXT NOT NULL,
  risk_class TEXT NOT NULL CHECK (risk_class IN ('R0','R1','R2','R3')),
  autonomy_level TEXT NOT NULL CHECK (autonomy_level IN ('L0','L1','L2','L3','L4')),
  envelope_allowed INTEGER NOT NULL,
  evidence_json TEXT NOT NULL DEFAULT '[]',
  result TEXT NOT NULL,
  reversible INTEGER NOT NULL,
  rollback TEXT,
  is_demo INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS attention_days (
  date TEXT PRIMARY KEY,
  windows_planned INTEGER NOT NULL,
  windows_used INTEGER NOT NULL DEFAULT 0,
  windows_skipped INTEGER NOT NULL DEFAULT 0,
  cards_used INTEGER NOT NULL DEFAULT 0,
  cards_by_project_json TEXT NOT NULL DEFAULT '{}',
  reserve_used INTEGER NOT NULL DEFAULT 0,
  p0_interrupts INTEGER NOT NULL DEFAULT 0,
  deferrals INTEGER NOT NULL DEFAULT 0,
  context_switches INTEGER NOT NULL DEFAULT 0,
  human_minutes INTEGER NOT NULL DEFAULT 0,
  budget_status TEXT NOT NULL DEFAULT 'ok' CHECK (budget_status IN ('ok','tight','over'))
);

CREATE TABLE IF NOT EXISTS promotions (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  from_level TEXT NOT NULL,
  to_level TEXT NOT NULL,
  evidence_json TEXT NOT NULL DEFAULT '[]',
  expected_attention_saved TEXT,
  risks TEXT,
  review_date TEXT,
  status TEXT NOT NULL DEFAULT 'proposed' CHECK (status IN ('proposed','approved','rejected','expired')),
  decided_at TEXT,
  is_demo INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS events (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  ts TEXT NOT NULL,
  type TEXT NOT NULL,
  entity TEXT NOT NULL,
  entity_id TEXT,
  payload_json TEXT NOT NULL DEFAULT '{}'
);

CREATE INDEX IF NOT EXISTS idx_decisions_project_status ON decisions(project_id, status);
CREATE INDEX IF NOT EXISTS idx_decisions_deadline ON decisions(deadline);
CREATE INDEX IF NOT EXISTS idx_batches_date_window ON batches(date, window);
CREATE INDEX IF NOT EXISTS idx_actions_project_ts ON actions(project_id, ts);
CREATE INDEX IF NOT EXISTS idx_events_ts ON events(ts);

INSERT OR IGNORE INTO meta(key, value) VALUES
  ('schema_version', '1'),
  ('owner', 'xuean'),
  ('timezone', 'Asia/Shanghai'),
  ('focus_until', ''),
  ('config_json', '{"touchpoints_per_day":5,"decision_windows":4,"audit_windows":1,"window_times":["09:30","11:30","14:00","16:00","17:30"],"max_cards_per_window":3,"target_cards_per_window":[1,2],"max_active_projects":3,"max_l1_projects":1,"reserve_windows":1,"due_lead_hours":4,"review_cadence":"weekly"}');
