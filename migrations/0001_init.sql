CREATE TABLE IF NOT EXISTS kv(key TEXT PRIMARY KEY, value TEXT NOT NULL);

CREATE TABLE IF NOT EXISTS areas(
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  weekly_target REAL NOT NULL DEFAULT 100,
  color TEXT NOT NULL DEFAULT '#8a8a8a',
  archived INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS goals(
  id INTEGER PRIMARY KEY,
  title TEXT NOT NULL,
  notes TEXT NOT NULL DEFAULT '',
  start_date TEXT,
  end_date TEXT,
  metric_name TEXT,
  metric_unit TEXT,
  target_value REAL,
  area_id INTEGER REFERENCES areas(id),
  status TEXT NOT NULL DEFAULT 'active',
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tasks(
  id INTEGER PRIMARY KEY,
  parent_id INTEGER REFERENCES tasks(id),
  title TEXT NOT NULL,
  notes TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'queued' CHECK(status IN ('queued','done','dropped')),
  effort INTEGER NOT NULL DEFAULT 2 CHECK(effort BETWEEN 1 AND 5),
  area_id INTEGER REFERENCES areas(id),
  goal_id INTEGER REFERENCES goals(id),
  queue_rank REAL NOT NULL,
  scheduled_date TEXT,
  due_date TEXT,
  anchor_goal_id INTEGER REFERENCES goals(id),
  anchor_edge TEXT CHECK(anchor_edge IN ('start','end')),
  anchor_offset INTEGER NOT NULL DEFAULT 0,
  measure_prompt INTEGER NOT NULL DEFAULT 0,
  done_at TEXT,
  created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS tasks_parent ON tasks(parent_id);
CREATE INDEX IF NOT EXISTS tasks_status ON tasks(status, queue_rank);

CREATE TABLE IF NOT EXISTS task_events(
  id INTEGER PRIMARY KEY,
  task_id INTEGER NOT NULL,
  at TEXT NOT NULL,
  kind TEXT NOT NULL,
  detail TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS hand(
  date TEXT NOT NULL,
  task_id INTEGER NOT NULL REFERENCES tasks(id),
  PRIMARY KEY(date, task_id)
);

CREATE TABLE IF NOT EXISTS goal_measurements(
  id INTEGER PRIMARY KEY,
  goal_id INTEGER NOT NULL REFERENCES goals(id),
  at TEXT NOT NULL,
  value REAL NOT NULL,
  label TEXT NOT NULL DEFAULT '',
  task_id INTEGER
);

CREATE TABLE IF NOT EXISTS habits(
  id INTEGER PRIMARY KEY,
  title TEXT NOT NULL,
  area_id INTEGER REFERENCES areas(id),
  goal_id INTEGER REFERENCES goals(id),
  kind TEXT NOT NULL DEFAULT 'daily' CHECK(kind IN ('daily','weekly_n','weekdays')),
  per_week INTEGER NOT NULL DEFAULT 3,
  weekdays TEXT NOT NULL DEFAULT '',
  starts_on TEXT,
  ends_on TEXT,
  effort INTEGER NOT NULL DEFAULT 1,
  archived INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS habit_logs(
  id INTEGER PRIMARY KEY,
  habit_id INTEGER NOT NULL REFERENCES habits(id),
  date TEXT NOT NULL,
  kind TEXT NOT NULL CHECK(kind IN ('done','skip')),
  UNIQUE(habit_id, date)
);

CREATE TABLE IF NOT EXISTS jokers(
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL,
  rarity TEXT NOT NULL,
  price INTEGER NOT NULL,
  def TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS owned_jokers(
  slot INTEGER PRIMARY KEY,
  joker_id TEXT NOT NULL REFERENCES jokers(id)
);
CREATE TABLE IF NOT EXISTS shop(
  slot INTEGER PRIMARY KEY,
  joker_id TEXT NOT NULL REFERENCES jokers(id),
  sold INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS plays(
  id INTEGER PRIMARY KEY,
  at TEXT NOT NULL,
  date TEXT NOT NULL,
  kind TEXT NOT NULL,
  ref_id INTEGER NOT NULL,
  label TEXT NOT NULL,
  area_id INTEGER,
  base_chips REAL NOT NULL,
  chips REAL NOT NULL,
  mult REAL NOT NULL,
  score INTEGER NOT NULL,
  coins INTEGER NOT NULL,
  trace TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS plays_date ON plays(date);

CREATE TABLE IF NOT EXISTS stat_events(
  id INTEGER PRIMARY KEY,
  play_id INTEGER NOT NULL,
  date TEXT NOT NULL,
  area_id INTEGER NOT NULL,
  amount REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS stat_events_date ON stat_events(date);

CREATE TABLE IF NOT EXISTS blinds(
  date TEXT PRIMARY KEY,
  target INTEGER NOT NULL,
  ante INTEGER NOT NULL,
  beaten_at TEXT,
  reward INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS badges_earned(
  id TEXT PRIMARY KEY,
  at TEXT NOT NULL,
  detail TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS api_keys(
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  hash TEXT NOT NULL UNIQUE,
  scope TEXT NOT NULL CHECK(scope IN ('read','write')),
  created_at TEXT NOT NULL,
  last_used_at TEXT,
  revoked_at TEXT
);

CREATE TABLE IF NOT EXISTS sessions(
  token_hash TEXT PRIMARY KEY,
  created_at TEXT NOT NULL
);

INSERT OR IGNORE INTO areas(name, color) VALUES
  ('Health','#e8554e'),('Focus','#4da3ff'),('Work','#f5b041'),
  ('Home','#58c27d'),('Learning','#b07cf0'),('Social','#f08cc0');
INSERT OR IGNORE INTO kv(key,value) VALUES
  ('coins','5'),('hand_size','5'),('ante','1'),('blind_streak','0'),('best_blind_streak','0'),('best_habit_streak','0');
