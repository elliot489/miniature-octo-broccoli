-- Habits are gone. Their rows are kept (renamed) rather than deleted, so no history is lost.
ALTER TABLE habits RENAME TO legacy_habits;
ALTER TABLE habit_logs RENAME TO legacy_habit_logs;
DELETE FROM kv WHERE key='best_habit_streak';

-- Projects: a container of ordered steps. Steps are ordinary tasks with project_id set.
CREATE TABLE IF NOT EXISTS projects(
  id INTEGER PRIMARY KEY,
  title TEXT NOT NULL,
  notes TEXT NOT NULL DEFAULT '',
  area_id INTEGER REFERENCES areas(id),
  due_date TEXT,
  in_order INTEGER NOT NULL DEFAULT 1,
  status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active','shelved','completed')),
  reward INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  completed_at TEXT
);
ALTER TABLE tasks ADD COLUMN project_id INTEGER REFERENCES projects(id);
ALTER TABLE tasks ADD COLUMN step_rank REAL;
CREATE INDEX IF NOT EXISTS tasks_project ON tasks(project_id, step_rank);
