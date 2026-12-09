//! Pure scoring engine: no database access, fully unit-tested.

use serde::{Deserialize, Serialize};

/// What is printed on (or wrapped around) the card being played, plus run-wide modifiers.
#[derive(Debug, Clone, Default)]
pub struct CardMods {
    /// steel, gold, glass, stone, lucky, wild, bonus, heat
    pub enhancement: Option<String>,
    /// foil, holo, prism, ghost
    pub edition: Option<String>,
    /// 1-based set number for a task done in sets (0 when it has none)
    pub set_no: u32,
    /// Almanac level of the card's area
    pub area_level: u32,
    /// played after its due date (shatters Glass)
    pub overdue: bool,
    /// pre-rolled Lucky outcomes, so scoring stays deterministic
    pub lucky_mult: bool,
    pub lucky_coin: bool,
    /// current blind streak, for Heat
    pub blind_streak: u32,
    /// After Hours "Double Shift" is active for this play
    pub double_shift: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PlayCtx {
    pub effort: u8,
    pub area: String,
    /// minutes since local midnight
    pub minutes: u32,
    /// 1 = Monday .. 7 = Sunday
    pub weekday: u32,
    /// 1-based index of this play among the day's plays
    pub nth_today: u32,
    /// a subtask or a project step
    pub is_subtask: bool,
    pub has_goal: bool,
    pub in_project: bool,
    /// this play finishes the last open step of a project
    pub final_step: bool,
    /// blinds beaten, ever (for Compound Interest)
    pub blinds_beaten: u32,
    pub card: CardMods,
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
    NthOfDay(u32),
    NthAtLeast(u32),
    IsSubtask,
    HasGoal,
    InProject,
    FinalStep,
    Weekend,
    /// the card wears this enhancement (a shattered Glass card no longer counts as Glass)
    Enhancement(String),
    /// the card wears any edition
    HasEdition,
    All(Vec<Cond>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Effect {
    Chips(f64),
    Mult(f64),
    XMult(f64),
    /// x(1 + v per day of the current blind streak)
    XMultPerStreak(f64),
    /// x(1 + v per play already made today)
    XMultPerPlay(f64),
    /// x(1 + v per other joker held)
    XMultPerJoker(f64),
    /// x(1 + v per blind ever beaten)
    XMultPerBlind(f64),
    Coins(i64),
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
    /// foil, holo, prism or ghost: applies on every play, whether or not the joker triggers
    pub edition: Option<String>,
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
        Cond::Area(a) => x.area.eq_ignore_ascii_case(a) || x.card.enhancement.as_deref() == Some("wild"),
        Cond::EffortAtLeast(n) => x.effort >= *n,
        Cond::EffortAtMost(n) => x.effort <= *n,
        Cond::Before(t) => parse_hm(t).map_or(false, |m| x.minutes < m),
        Cond::After(t) => parse_hm(t).map_or(false, |m| x.minutes >= m),
        Cond::NthOfDay(n) => x.nth_today == *n,
        Cond::NthAtLeast(n) => x.nth_today >= *n,
        Cond::IsSubtask => x.is_subtask,
        Cond::HasGoal => x.has_goal,
        Cond::InProject => x.in_project,
        Cond::FinalStep => x.final_step,
        Cond::Weekend => x.weekday >= 6,
        Cond::Enhancement(e) => {
            x.card.enhancement.as_deref().map_or(false, |h| h.eq_ignore_ascii_case(e)) && !(e == "glass" && x.card.overdue)
        }
        Cond::HasEdition => x.card.edition.is_some(),
        Cond::All(v) => v.iter().all(|c| cond_met(c, x)),
    }
}

pub fn base_chips(effort: u8) -> f64 {
    [10.0, 20.0, 35.0, 55.0, 80.0][(effort.clamp(1, 5) - 1) as usize]
}

pub fn base_coins(effort: u8) -> i64 {
    1 + (effort.clamp(1, 5) as i64) / 2
}

/// Coins for clearing a project: one per finished step, between 2 and 10.
pub fn project_reward(steps_done: i64) -> i64 {
    steps_done.clamp(2, 10)
}

pub const ENHANCEMENTS: &[&str] = &["steel", "gold", "glass", "stone", "lucky", "wild", "bonus", "heat"];
pub const EDITIONS: &[&str] = &["foil", "holo", "prism", "ghost"];

/// Chips/mult from an edition (foil, holo, prism). Returns the trace label, or None for ghost.
fn apply_edition(e: &str, chips: &mut f64, mult: &mut f64) -> Option<String> {
    match e {
        "foil" => {
            *chips += 50.0;
            Some("Foil +50 Chips".into())
        }
        "holo" => {
            *mult += 10.0;
            Some("Holo +10 Mult".into())
        }
        "prism" => {
            *mult *= 1.5;
            Some("Prism x1.5 Mult".into())
        }
        _ => None,
    }
}

/// Order: area level, the card's enhancement, the card's edition, then jokers left to right
/// (each joker's own edition right after it), then Double Shift. A Stone card scores a flat
/// 50 Chips and no jokers trigger on it.
pub fn score_play(ctx: &PlayCtx, jokers: &[Joker]) -> PlayResult {
    let m = &ctx.card;
    let enh = m.enhancement.as_deref();
    let stone = enh == Some("stone");
    let base = if stone { 50.0 } else { base_chips(ctx.effort) };
    let mut chips = base;
    let mut mult = 1.0_f64;
    let mut coins = base_coins(ctx.effort);
    let mut steps = Vec::new();
    let mut push = |id: &str, name: &str, label: String, chips: f64, mult: f64| {
        steps.push(Step { joker_id: id.into(), name: name.into(), label, chips, mult });
    };
    if m.area_level > 0 && !stone {
        let l = m.area_level as f64;
        chips += 10.0 * l;
        mult += l;
        push("area_level", &format!("{} Lv {}", ctx.area, m.area_level), format!("+{} Chips +{} Mult", 10 * m.area_level, m.area_level), chips, mult);
    }
    if let Some(e) = enh {
        let label = match e {
            "bonus" => {
                chips += 30.0;
                Some("+30 Chips".to_string())
            }
            "steel" if m.set_no > 0 => {
                mult += m.set_no as f64;
                Some(format!("+{} Mult (set {})", m.set_no, m.set_no))
            }
            "heat" => {
                let v = 4 + m.blind_streak.min(4);
                mult += v as f64;
                Some(format!("+{v} Mult"))
            }
            "glass" if m.overdue => Some("Shattered (late)".to_string()),
            "glass" => {
                mult *= 2.0;
                Some("x2 Mult".to_string())
            }
            "gold" => {
                coins += 2;
                Some("+2 coin".to_string())
            }
            "lucky" => {
                let mut parts = vec![];
                if m.lucky_mult {
                    mult += 10.0;
                    parts.push("+10 Mult");
                }
                if m.lucky_coin {
                    coins += 5;
                    parts.push("+5 coin");
                }
                if parts.is_empty() { None } else { Some(parts.join(" ")) }
            }
            "stone" => Some("Flat 50 Chips".to_string()),
            _ => None,
        };
        if let Some(l) = label {
            let mut name = e.to_string();
            name[..1].make_ascii_uppercase();
            push(&format!("enh:{e}"), &name, l, chips, mult);
        }
    }
    if let Some(e) = m.edition.as_deref() {
        if let Some(l) = apply_edition(e, &mut chips, &mut mult) {
            push(&format!("edi:{e}"), "Card", l, chips, mult);
        }
    }
    if !stone {
        let others = jokers.len().saturating_sub(1) as f64;
        for j in jokers {
            // scaling xMult: (per-unit rate, units, what the units are)
            let scaling = match &j.def.effect {
                Effect::XMultPerStreak(v) => Some((*v, m.blind_streak as f64, "day streak")),
                Effect::XMultPerPlay(v) => Some((*v, ctx.nth_today.saturating_sub(1) as f64, "plays today")),
                Effect::XMultPerJoker(v) => Some((*v, others, "jokers")),
                Effect::XMultPerBlind(v) => Some((*v, ctx.blinds_beaten as f64, "blinds beaten")),
                _ => None,
            };
            if let Some((v, n, what)) = scaling {
                let x = 1.0 + v * n;
                // nothing to multiply yet: stay silent rather than show a x1
                if x > 1.0 + 1e-9 && cond_met(&j.def.cond, ctx) {
                    mult *= x;
                    push(&j.id, &j.name, format!("x{} Mult ({} {what})", fmt_num(x), fmt_num(n)), chips, mult);
                }
            } else if cond_met(&j.def.cond, ctx) {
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
                    _ => unreachable!("scaling effects handled above"),
                };
                push(&j.id, &j.name, label, chips, mult);
            }
            if let Some(l) = j.edition.as_deref().and_then(|e| apply_edition(e, &mut chips, &mut mult)) {
                push(&j.id, &j.name, l, chips, mult);
            }
        }
    }
    if m.double_shift {
        mult *= 2.0;
        push("double_shift", "Double Shift", "x2 Mult".into(), chips, mult);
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

pub fn stat_points(effort: u8) -> f64 {
    effort.clamp(1, 5) as f64 * 10.0
}

// --------------------------------------------------------------- blinds

pub fn blind_target(ante: i64) -> i64 {
    let raw = 100.0 * 1.5_f64.powi((ante.max(1) - 1) as i32);
    ((raw / 10.0).round() as i64) * 10
}

pub fn blind_reward(ante: i64) -> i64 {
    3 + ante.max(1)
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
    pub projects_completed: i64,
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
    BadgeDef { id: "project_1", name: "Ship It", rarity: "common", desc: "Clear a project", test: |a| a.projects_completed >= 1 },
    BadgeDef { id: "project_10", name: "Workhorse", rarity: "rare", desc: "Clear 10 projects", test: |a| a.projects_completed >= 10 },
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
            effort: 3,
            area: "Health".into(),
            minutes: 8 * 60,
            weekday: 2,
            nth_today: 1,
            is_subtask: false,
            has_goal: false,
            in_project: false,
            final_step: false,
            blinds_beaten: 0,
            card: CardMods::default(),
        }
    }
    fn j(id: &str, cond: Cond, effect: Effect) -> Joker {
        Joker { id: id.into(), name: id.into(), def: JokerDef { cond, effect }, edition: None }
    }
    fn with(enh: Option<&str>, edi: Option<&str>) -> PlayCtx {
        let mut c = ctx();
        c.card.enhancement = enh.map(String::from);
        c.card.edition = edi.map(String::from);
        c
    }

    #[test]
    fn enhancements() {
        let mut c = with(Some("steel"), None);
        c.card.set_no = 3;
        assert_eq!(score_play(&c, &[]).mult, 4.0);
        assert_eq!(score_play(&with(Some("bonus"), None), &[]).chips, 65.0);
        assert_eq!(score_play(&with(Some("glass"), None), &[]).mult, 2.0);
        let mut late = with(Some("glass"), None);
        late.card.overdue = true;
        assert_eq!(score_play(&late, &[]).mult, 1.0);
        assert_eq!(score_play(&with(Some("gold"), None), &[]).coins, base_coins(3) + 2);
        let mut hot = with(Some("heat"), None);
        hot.card.blind_streak = 9;
        assert_eq!(score_play(&hot, &[]).mult, 9.0); // 1 + 4 + capped 4
        let mut lucky = with(Some("lucky"), None);
        lucky.card.lucky_mult = true;
        assert_eq!(score_play(&lucky, &[]).mult, 11.0);
        // stone: flat 50 chips, jokers silent
        let r = score_play(&with(Some("stone"), None), &[j("p", Cond::Always, Effect::Mult(4.0))]);
        assert_eq!((r.chips, r.mult), (50.0, 1.0));
        // wild: every area joker triggers
        let mut w = with(Some("wild"), None);
        w.area = "Home".into();
        assert_eq!(score_play(&w, &[j("s", Cond::Area("Learning".into()), Effect::Chips(20.0))]).chips, 55.0);
    }

    #[test]
    fn editions_and_levels() {
        assert_eq!(score_play(&with(None, Some("foil")), &[]).chips, 85.0);
        assert_eq!(score_play(&with(None, Some("holo")), &[]).mult, 11.0);
        assert_eq!(score_play(&with(None, Some("prism")), &[]).mult, 1.5);
        // a joker's edition applies even when it does not trigger
        let mut jk = j("h", Cond::InProject, Effect::Mult(10.0));
        jk.edition = Some("holo".into());
        assert_eq!(score_play(&ctx(), &[jk]).mult, 11.0);
        let mut c = ctx();
        c.card.area_level = 2;
        c.card.double_shift = true;
        let r = score_play(&c, &[]);
        assert_eq!((r.chips, r.mult), (55.0, 6.0));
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
    fn scaling_xmult() {
        let mut c = ctx();
        c.card.blind_streak = 4;
        c.nth_today = 6;
        c.blinds_beaten = 20;
        let r = score_play(&c, &[j("s", Cond::Always, Effect::XMultPerStreak(0.5))]);
        assert_eq!(r.mult, 3.0);
        assert_eq!(r.steps[0].label, "x3 Mult (4 day streak)");
        assert_eq!(score_play(&c, &[j("p", Cond::Always, Effect::XMultPerPlay(0.25))]).mult, 2.25);
        assert_eq!(score_play(&c, &[j("b", Cond::Always, Effect::XMultPerBlind(0.1))]).mult, 3.0);
        let e = j("e", Cond::Always, Effect::XMultPerJoker(0.5));
        let r = score_play(&c, &[e.clone(), j("a", Cond::FinalStep, Effect::Mult(1.0)), j("b", Cond::FinalStep, Effect::Mult(1.0))]);
        assert_eq!(r.mult, 2.0);
        // nothing to scale yet: no x1 step in the trace
        let r = score_play(&ctx(), &[j("s", Cond::Always, Effect::XMultPerStreak(0.5))]);
        assert_eq!(score_play(&ctx(), &[e]).steps.len(), 0);
        assert_eq!((r.mult, r.steps.len()), (1.0, 0));
    }

    #[test]
    fn wrapper_conditions_and_big_scores() {
        let cannon = j("g", Cond::Enhancement("glass".into()), Effect::XMult(3.0));
        assert_eq!(score_play(&with(Some("glass"), None), &[cannon.clone()]).mult, 6.0);
        let mut late = with(Some("glass"), None);
        late.card.overdue = true;
        assert_eq!(score_play(&late, &[cannon]).mult, 1.0);
        let kal = j("k", Cond::HasEdition, Effect::XMult(2.0));
        assert_eq!(score_play(&with(None, Some("prism")), &[kal.clone()]).mult, 3.0);
        assert_eq!(score_play(&ctx(), &[kal]).mult, 1.0);
        // a stacked build reaches the billions without overflowing
        let mut c = with(Some("glass"), Some("prism"));
        c.effort = 5;
        c.card.blind_streak = 20;
        c.card.double_shift = true;
        c.blinds_beaten = 100;
        c.nth_today = 12;
        let mut js: Vec<Joker> = vec![
            j("a", Cond::Always, Effect::Mult(40.0)),
            j("b", Cond::Enhancement("glass".into()), Effect::XMult(3.0)),
            j("c", Cond::Always, Effect::XMultPerStreak(0.5)),
            j("d", Cond::Always, Effect::XMultPerBlind(0.1)),
            j("e", Cond::Always, Effect::XMultPerJoker(0.5)),
            j("f", Cond::Always, Effect::XMultPerPlay(0.25)),
            j("g", Cond::EffortAtLeast(5), Effect::XMult(2.0)),
        ];
        for k in js.iter_mut() {
            k.edition = Some("prism".into());
        }
        let r = score_play(&c, &js);
        assert!(r.score > 1_000_000_000, "{}", r.score);
    }

    #[test]
    fn conditions() {
        let c = ctx();
        assert!(cond_met(&Cond::Before("09:00".into()), &c));
        assert!(!cond_met(&Cond::After("09:00".into()), &c));
        assert!(cond_met(&Cond::Area("health".into()), &c));
        assert!(!cond_met(&Cond::Weekend, &c));
        assert!(cond_met(&Cond::All(vec![Cond::EffortAtLeast(3), Cond::Area("Health".into())]), &c));
        assert!(!cond_met(&Cond::All(vec![Cond::EffortAtLeast(4), Cond::Area("Health".into())]), &c));
    }

    #[test]
    fn unmet_joker_does_not_fire() {
        let r = score_play(&ctx(), &[j("h", Cond::InProject, Effect::Mult(10.0))]);
        assert!(r.steps.is_empty());
        assert_eq!(r.mult, 1.0);
    }

    #[test]
    fn project_steps_and_coins() {
        let mut c = ctx();
        c.in_project = true;
        c.final_step = true;
        let r = score_play(
            &c,
            &[j("f", Cond::InProject, Effect::Mult(3.0)), j("r", Cond::FinalStep, Effect::XMult(2.0)), j("t", Cond::Always, Effect::Coins(2))],
        );
        assert_eq!(r.mult, 8.0);
        assert_eq!(r.coins, 4);
        assert_eq!(project_reward(1), 2);
        assert_eq!(project_reward(30), 10);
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
    fn badge_ids_unique() {
        let mut ids: Vec<_> = BADGES.iter().map(|b| b.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), BADGES.len());
    }
}
