//! Pure scoring engine: no database access, fully unit-tested.

use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayKind {
    Task,
    Habit,
}

#[derive(Debug, Clone)]
pub struct PlayCtx {
    pub kind: PlayKind,
    pub effort: u8,
    pub area: String,
    /// minutes since local midnight
    pub minutes: u32,
    /// 1 = Monday .. 7 = Sunday
    pub weekday: u32,
    pub streak: u32,
    /// 1-based index of this play among the day's plays
    pub nth_today: u32,
    pub is_subtask: bool,
    pub has_goal: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Cond {
    Always,
    Area(String),
    EffortAtLeast(u8),
    EffortAtMost(u8),
    Before(String),
    After(String),
    StreakAtLeast(u32),
    NthOfDay(u32),
    NthAtLeast(u32),
    IsSubtask,
    HasGoal,
    IsHabit,
    IsTask,
    Weekend,
    All(Vec<Cond>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Effect {
    Chips(f64),
    Mult(f64),
    XMult(f64),
    Coins(i64),
    MultPerStreak(f64),
    ChipsPerStreak(f64),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JokerDef {
    pub cond: Cond,
    pub effect: Effect,
}

#[derive(Debug, Clone)]
pub struct Joker {
    pub id: String,
    pub name: String,
    pub def: JokerDef,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub joker_id: String,
    pub name: String,
    pub label: String,
    pub chips: f64,
    pub mult: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayResult {
    pub base_chips: f64,
    pub chips: f64,
    pub mult: f64,
    pub coins: i64,
    pub score: i64,
    pub steps: Vec<Step>,
}

fn parse_hm(s: &str) -> Option<u32> {
    let (h, m) = s.split_once(':')?;
    Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?)
}

pub fn cond_met(c: &Cond, x: &PlayCtx) -> bool {
    match c {
        Cond::Always => true,
        Cond::Area(a) => x.area.eq_ignore_ascii_case(a),
        Cond::EffortAtLeast(n) => x.effort >= *n,
        Cond::EffortAtMost(n) => x.effort <= *n,
        Cond::Before(t) => parse_hm(t).map_or(false, |m| x.minutes < m),
        Cond::After(t) => parse_hm(t).map_or(false, |m| x.minutes >= m),
        Cond::StreakAtLeast(n) => x.streak >= *n,
        Cond::NthOfDay(n) => x.nth_today == *n,
        Cond::NthAtLeast(n) => x.nth_today >= *n,
        Cond::IsSubtask => x.is_subtask,
        Cond::HasGoal => x.has_goal,
        Cond::IsHabit => x.kind == PlayKind::Habit,
        Cond::IsTask => x.kind == PlayKind::Task,
        Cond::Weekend => x.weekday >= 6,
        Cond::All(v) => v.iter().all(|c| cond_met(c, x)),
    }
}

pub fn base_chips(kind: PlayKind, effort: u8, streak: u32) -> f64 {
    match kind {
        PlayKind::Task => [10.0, 20.0, 35.0, 55.0, 80.0][(effort.clamp(1, 5) - 1) as usize],
        PlayKind::Habit => 10.0 + 2.0 * streak.min(15) as f64,
    }
}

pub fn base_coins(kind: PlayKind, effort: u8) -> i64 {
    match kind {
        PlayKind::Task => 1 + (effort.clamp(1, 5) as i64) / 2,
        PlayKind::Habit => 1,
    }
}

/// Jokers fire left to right, so order matters (+mult before xMult is multiplied).
pub fn score_play(ctx: &PlayCtx, jokers: &[Joker]) -> PlayResult {
    let base = base_chips(ctx.kind, ctx.effort, ctx.streak);
    let mut chips = base;
    let mut mult = 1.0_f64;
    let mut coins = base_coins(ctx.kind, ctx.effort);
    let mut steps = Vec::new();
    for j in jokers {
        if !cond_met(&j.def.cond, ctx) {
            continue;
        }
        let s = ctx.streak.min(30) as f64;
        let label = match &j.def.effect {
            Effect::Chips(v) => {
                chips += v;
                format!("+{} Chips", fmt_num(*v))
            }
            Effect::Mult(v) => {
                mult += v;
                format!("+{} Mult", fmt_num(*v))
            }
            Effect::XMult(v) => {
                mult *= v;
                format!("x{} Mult", fmt_num(*v))
            }
            Effect::Coins(v) => {
                coins += v;
                format!("+{} coin", v)
            }
            Effect::MultPerStreak(v) => {
                mult += v * s;
                format!("+{} Mult", fmt_num(v * s))
            }
            Effect::ChipsPerStreak(v) => {
                chips += v * s;
                format!("+{} Chips", fmt_num(v * s))
            }
        };
        steps.push(Step {
            joker_id: j.id.clone(),
            name: j.name.clone(),
            label,
            chips,
            mult,
        });
    }
    PlayResult {
        base_chips: base,
        chips,
        mult,
        coins,
        score: (chips * mult).round() as i64,
        steps,
    }
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        format!("{:.2}", v).trim_end_matches('0').to_string()
    }
}

// ---------------------------------------------------------------- stats

/// Level n needs 25*(n-1)^2 lifetime points. Returns (level, progress 0..1, points to next level).
pub fn level_for_xp(xp: f64) -> (u32, f64, f64) {
    let lvl = 1 + (xp.max(0.0) / 25.0).sqrt().floor() as u32;
    let lo = 25.0 * ((lvl - 1) as f64).powi(2);
    let hi = 25.0 * (lvl as f64).powi(2);
    (lvl, (xp - lo) / (hi - lo), hi - xp)
}

/// The "meter": recent activity with a 7-day half-life. 100 = steadily meeting the weekly target.
pub fn vigor(events: &[(i64, f64)], weekly_target: f64) -> f64 {
    let decayed: f64 = events
        .iter()
        .map(|(age, amt)| amt * 0.5_f64.powf((*age).max(0) as f64 / 7.0))
        .sum();
    (100.0 * decayed / (weekly_target.max(1.0) * 1.44)).clamp(0.0, 100.0)
}

/// Radar axis value: points in the window relative to the area's weekly target scaled to the window.
pub fn radar_value(points_in_window: f64, weekly_target: f64, days: i64) -> f64 {
    (100.0 * points_in_window / (weekly_target.max(1.0) * days.max(1) as f64 / 7.0)).clamp(0.0, 100.0)
}

pub fn stat_points(kind: PlayKind, effort: u8) -> f64 {
    match kind {
        PlayKind::Task => effort.clamp(1, 5) as f64 * 10.0,
        PlayKind::Habit => 10.0,
    }
}

// --------------------------------------------------------------- blinds

pub fn blind_target(ante: i64) -> i64 {
    let raw = 100.0 * 1.5_f64.powi((ante.max(1) - 1) as i32);
    ((raw / 10.0).round() as i64) * 10
}

pub fn blind_reward(ante: i64) -> i64 {
    3 + ante.max(1)
}

// -------------------------------------------------------------- streaks

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recur<'a> {
    Daily,
    Weekdays(&'a [u32]),
    WeeklyN(u32),
}

pub fn week_start(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

/// Does this habit expect a check-in on `d`? (Weekly-N habits are always open until met.)
pub fn scheduled_on(r: Recur, d: NaiveDate) -> bool {
    match r {
        Recur::Daily | Recur::WeeklyN(_) => true,
        Recur::Weekdays(w) => w.contains(&d.weekday().number_from_monday()),
    }
}

/// Streak counted in days (daily/weekdays) or weeks (weekly-N). Skips protect the streak
/// without adding to it. Today being incomplete never breaks a streak.
pub fn streak(
    r: Recur,
    done: &HashSet<NaiveDate>,
    skips: &HashSet<NaiveDate>,
    starts_on: Option<NaiveDate>,
    today: NaiveDate,
) -> u32 {
    let mut n = 0;
    match r {
        Recur::Daily | Recur::Weekdays(_) => {
            let mut d = today;
            for _ in 0..800 {
                if starts_on.map_or(false, |s| d < s) {
                    break;
                }
                if scheduled_on(r, d) {
                    if done.contains(&d) {
                        n += 1;
                    } else if skips.contains(&d) || d == today {
                        // protected / still open
                    } else {
                        break;
                    }
                }
                d -= Duration::days(1);
            }
        }
        Recur::WeeklyN(per) => {
            let cur = week_start(today);
            for w in 0..200 {
                let ws = cur - Duration::days(7 * w);
                if starts_on.map_or(false, |s| ws + Duration::days(6) < s) {
                    break;
                }
                let count = (0..7)
                    .map(|i| ws + Duration::days(i))
                    .filter(|d| done.contains(d) || skips.contains(d))
                    .count() as u32;
                if count >= per {
                    n += 1;
                } else if w != 0 {
                    break;
                }
            }
        }
    }
    n
}

/// Is a check-in still wanted today?
pub fn due_today(
    r: Recur,
    done: &HashSet<NaiveDate>,
    skips: &HashSet<NaiveDate>,
    today: NaiveDate,
) -> bool {
    if done.contains(&today) || skips.contains(&today) {
        return false;
    }
    match r {
        Recur::Daily => true,
        Recur::Weekdays(_) => scheduled_on(r, today),
        Recur::WeeklyN(per) => {
            let ws = week_start(today);
            let count = (0..7)
                .map(|i| ws + Duration::days(i))
                .filter(|d| done.contains(d) || skips.contains(d))
                .count() as u32;
            count < per
        }
    }
}

// --------------------------------------------------------------- badges

#[derive(Debug, Clone, Default)]
pub struct Agg {
    pub best_day: i64,
    pub best_play: i64,
    pub total_plays: i64,
    pub blinds_beaten: i64,
    pub ante: i64,
    pub best_blind_streak: i64,
    pub best_habit_streak: i64,
    pub jokers_owned: i64,
    pub goals_completed: i64,
}

pub struct BadgeDef {
    pub id: &'static str,
    pub name: &'static str,
    pub rarity: &'static str,
    pub desc: &'static str,
    pub test: fn(&Agg) -> bool,
}

pub const BADGES: &[BadgeDef] = &[
    BadgeDef { id: "day_250", name: "Warm Hand", rarity: "common", desc: "Score 250 in one day", test: |a| a.best_day >= 250 },
    BadgeDef { id: "day_500", name: "Full House", rarity: "common", desc: "Score 500 in one day", test: |a| a.best_day >= 500 },
    BadgeDef { id: "day_1000", name: "Flush", rarity: "uncommon", desc: "Score 1,000 in one day", test: |a| a.best_day >= 1000 },
    BadgeDef { id: "day_2500", name: "Straight Flush", rarity: "rare", desc: "Score 2,500 in one day", test: |a| a.best_day >= 2500 },
    BadgeDef { id: "day_10000", name: "Five of a Kind", rarity: "rare", desc: "Score 10,000 in one day", test: |a| a.best_day >= 10000 },
    BadgeDef { id: "day_50000", name: "Off the Charts", rarity: "legendary", desc: "Score 50,000 in one day", test: |a| a.best_day >= 50000 },
    BadgeDef { id: "play_100", name: "Heavy Hitter", rarity: "common", desc: "A single play worth 100+", test: |a| a.best_play >= 100 },
    BadgeDef { id: "play_500", name: "Big Hand", rarity: "uncommon", desc: "A single play worth 500+", test: |a| a.best_play >= 500 },
    BadgeDef { id: "play_2000", name: "Glass Cannon", rarity: "rare", desc: "A single play worth 2,000+", test: |a| a.best_play >= 2000 },
    BadgeDef { id: "play_10000", name: "Naneinf", rarity: "legendary", desc: "A single play worth 10,000+", test: |a| a.best_play >= 10000 },
    BadgeDef { id: "blind_1", name: "Small Blind", rarity: "common", desc: "Beat your first daily blind", test: |a| a.blinds_beaten >= 1 },
    BadgeDef { id: "blind_streak_5", name: "Hot Streak", rarity: "uncommon", desc: "Beat the blind 5 days running", test: |a| a.best_blind_streak >= 5 },
    BadgeDef { id: "blind_streak_14", name: "On Fire", rarity: "rare", desc: "Beat the blind 14 days running", test: |a| a.best_blind_streak >= 14 },
    BadgeDef { id: "ante_3", name: "Ante Up", rarity: "uncommon", desc: "Reach ante 3", test: |a| a.ante >= 3 },
    BadgeDef { id: "ante_6", name: "High Roller", rarity: "rare", desc: "Reach ante 6", test: |a| a.ante >= 6 },
    BadgeDef { id: "ante_8", name: "Boss Blind", rarity: "legendary", desc: "Reach ante 8", test: |a| a.ante >= 8 },
    BadgeDef { id: "habit_7", name: "Seven Days", rarity: "common", desc: "A habit streak of 7", test: |a| a.best_habit_streak >= 7 },
    BadgeDef { id: "habit_30", name: "Locked In", rarity: "uncommon", desc: "A habit streak of 30", test: |a| a.best_habit_streak >= 30 },
    BadgeDef { id: "habit_100", name: "Unshakeable", rarity: "legendary", desc: "A habit streak of 100", test: |a| a.best_habit_streak >= 100 },
    BadgeDef { id: "jokers_5", name: "Joker Collector", rarity: "uncommon", desc: "Fill all 5 joker slots", test: |a| a.jokers_owned >= 5 },
    BadgeDef { id: "goal_1", name: "Goal Reached", rarity: "uncommon", desc: "Complete a goal", test: |a| a.goals_completed >= 1 },
    BadgeDef { id: "plays_100", name: "Century", rarity: "uncommon", desc: "Make 100 plays", test: |a| a.total_plays >= 100 },
];

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> PlayCtx {
        PlayCtx {
            kind: PlayKind::Task,
            effort: 3,
            area: "Health".into(),
            minutes: 8 * 60,
            weekday: 2,
            streak: 0,
            nth_today: 1,
            is_subtask: false,
            has_goal: false,
        }
    }
    fn j(id: &str, cond: Cond, effect: Effect) -> Joker {
        Joker { id: id.into(), name: id.into(), def: JokerDef { cond, effect } }
    }
    fn d(y: i32, m: u32, dd: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, dd).unwrap()
    }

    #[test]
    fn no_jokers_is_base_times_one() {
        let r = score_play(&ctx(), &[]);
        assert_eq!((r.chips, r.mult, r.score), (35.0, 1.0, 35));
    }

    #[test]
    fn joker_order_matters() {
        let plus = j("p", Cond::Always, Effect::Mult(4.0));
        let times = j("x", Cond::Always, Effect::XMult(2.0));
        let a = score_play(&ctx(), &[plus.clone(), times.clone()]); // (1+4)*2 = 10
        let b = score_play(&ctx(), &[times, plus]); // 1*2+4 = 6
        assert_eq!(a.mult, 10.0);
        assert_eq!(b.mult, 6.0);
        assert!(a.score > b.score);
    }

    #[test]
    fn conditions() {
        let c = ctx();
        assert!(cond_met(&Cond::Before("09:00".into()), &c));
        assert!(!cond_met(&Cond::After("09:00".into()), &c));
        assert!(cond_met(&Cond::Area("health".into()), &c));
        assert!(!cond_met(&Cond::Weekend, &c));
        assert!(cond_met(&Cond::All(vec![Cond::EffortAtLeast(3), Cond::IsTask]), &c));
        assert!(!cond_met(&Cond::All(vec![Cond::EffortAtLeast(4), Cond::IsTask]), &c));
    }

    #[test]
    fn unmet_joker_does_not_fire() {
        let r = score_play(&ctx(), &[j("h", Cond::IsHabit, Effect::Mult(10.0))]);
        assert!(r.steps.is_empty());
        assert_eq!(r.mult, 1.0);
    }

    #[test]
    fn per_streak_and_coins() {
        let mut c = ctx();
        c.kind = PlayKind::Habit;
        c.streak = 8;
        let r = score_play(
            &c,
            &[j("c", Cond::IsHabit, Effect::MultPerStreak(0.25)), j("t", Cond::Always, Effect::Coins(2))],
        );
        assert_eq!(r.mult, 3.0);
        assert_eq!(r.coins, 3);
        assert_eq!(r.base_chips, 26.0);
    }

    #[test]
    fn joker_json_roundtrip() {
        let s = r#"{"cond":{"type":"all","value":[{"type":"area","value":"Health"},{"type":"is_subtask"}]},"effect":{"type":"x_mult","value":2}}"#;
        let def: JokerDef = serde_json::from_str(s).unwrap();
        assert!(matches!(def.effect, Effect::XMult(_)));
    }

    #[test]
    fn levels() {
        assert_eq!(level_for_xp(0.0).0, 1);
        assert_eq!(level_for_xp(25.0).0, 2);
        assert_eq!(level_for_xp(99.0).0, 2);
        assert_eq!(level_for_xp(100.0).0, 3);
    }

    #[test]
    fn vigor_decays() {
        let fresh = vigor(&[(0, 100.0)], 100.0);
        let old = vigor(&[(14, 100.0)], 100.0);
        assert!(fresh > old * 3.9 && fresh <= 100.0);
    }

    #[test]
    fn blinds() {
        assert_eq!(blind_target(1), 100);
        assert_eq!(blind_target(2), 150);
        assert_eq!(blind_target(3), 230);
    }

    #[test]
    fn daily_streak_skip_and_open_today() {
        let today = d(2026, 12, 8);
        let done: HashSet<_> = [d(2026, 12, 7), d(2026, 12, 5), d(2026, 12, 4)].into();
        let skips: HashSet<_> = [d(2026, 12, 6)].into();
        // today open, 7th done, 6th skipped, 5th and 4th done -> 3
        assert_eq!(streak(Recur::Daily, &done, &skips, None, today), 3);
        // without the skip the streak is broken at the 6th
        assert_eq!(streak(Recur::Daily, &done, &HashSet::new(), None, today), 1);
    }

    #[test]
    fn weekday_streak_ignores_unscheduled_days() {
        // Mon/Wed/Fri habit; today is Tue 2026-12-08
        let today = d(2026, 12, 8);
        let done: HashSet<_> = [d(2026, 12, 7), d(2026, 12, 4), d(2026, 12, 2)].into();
        assert_eq!(streak(Recur::Weekdays(&[1, 3, 5]), &done, &HashSet::new(), None, today), 3);
    }

    #[test]
    fn weekly_streak() {
        let today = d(2026, 12, 8); // Tue; week starts Mon 7th
        let done: HashSet<_> = [d(2026, 12, 1), d(2026, 12, 3), d(2026, 12, 5), d(2026, 11, 24), d(2026, 11, 26), d(2026, 11, 28)].into();
        // current week in progress (0 done) doesn't break; previous two weeks met 3x
        assert_eq!(streak(Recur::WeeklyN(3), &done, &HashSet::new(), None, today), 2);
    }

    #[test]
    fn due_today_logic() {
        let today = d(2026, 12, 8);
        let none = HashSet::new();
        assert!(due_today(Recur::Daily, &none, &none, today));
        let done: HashSet<_> = [today].into();
        assert!(!due_today(Recur::Daily, &done, &none, today));
        assert!(!due_today(Recur::Weekdays(&[1, 3]), &none, &none, today)); // Tue
    }

    #[test]
    fn badge_ids_unique() {
        let mut ids: Vec<_> = BADGES.iter().map(|b| b.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), BADGES.len());
    }
}
