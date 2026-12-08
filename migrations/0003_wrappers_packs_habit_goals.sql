-- Card wrappers: one enhancement and one edition per task card; jokers can wear an edition too.
ALTER TABLE tasks ADD COLUMN enhancement TEXT CHECK(enhancement IN ('steel','gold','glass','stone','lucky','wild','bonus','heat'));
ALTER TABLE tasks ADD COLUMN edition TEXT CHECK(edition IN ('foil','holo','prism','ghost'));
-- Repeatable tasks done in sets (e.g. 5 sets of pull-ups). Each set is its own play.
ALTER TABLE tasks ADD COLUMN sets_total INTEGER NOT NULL DEFAULT 1 CHECK(sets_total BETWEEN 1 AND 20);
ALTER TABLE tasks ADD COLUMN sets_done INTEGER NOT NULL DEFAULT 0;
ALTER TABLE owned_jokers ADD COLUMN edition TEXT CHECK(edition IN ('foil','holo','prism','ghost'));
ALTER TABLE shop ADD COLUMN edition TEXT CHECK(edition IN ('foil','holo','prism','ghost'));

-- Almanac levels: every task in the area gets +10 Chips and +1 Mult per level.
ALTER TABLE areas ADD COLUMN level INTEGER NOT NULL DEFAULT 0;

-- Booster packs offered by the shop, and the one currently being opened.
CREATE TABLE IF NOT EXISTS shop_packs(
  slot INTEGER PRIMARY KEY,
  kind TEXT NOT NULL CHECK(kind IN ('jester','tuneup','almanac','wrapped','afterhours')),
  size TEXT NOT NULL CHECK(size IN ('normal','jumbo','mega')),
  price INTEGER NOT NULL,
  sold INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS pack_open(
  id INTEGER PRIMARY KEY CHECK(id = 1),
  kind TEXT NOT NULL,
  size TEXT NOT NULL,
  picks_left INTEGER NOT NULL,
  options TEXT NOT NULL
);

-- Goals can track a habit: N times a day or N times a week.
ALTER TABLE goals ADD COLUMN cadence TEXT CHECK(cadence IN ('daily','weekly'));
ALTER TABLE goals ADD COLUMN cadence_target INTEGER NOT NULL DEFAULT 1;
ALTER TABLE goals ADD COLUMN habit_effort INTEGER NOT NULL DEFAULT 1 CHECK(habit_effort BETWEEN 1 AND 5);
CREATE TABLE IF NOT EXISTS goal_checkins(
  id INTEGER PRIMARY KEY,
  goal_id INTEGER NOT NULL REFERENCES goals(id),
  date TEXT NOT NULL,
  at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS goal_checkins_goal ON goal_checkins(goal_id, date);
