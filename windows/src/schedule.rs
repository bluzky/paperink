//! Daily schedule, same behaviour as `Schedule.swift`: each rule fires once per day at its time;
//! on launch, wake or a rule change the app catches up to the rule currently in effect
//! (yesterday's last rule before today's first), and a manual change sticks until the next rule.

use crate::model::Settings;
use serde::{Deserialize, Serialize};

/// "Every day at `time`, do `action`." Kept as plain strings so the JSON stays easy to edit:
/// `{ "time": "20:00", "action": "Evening" }`, or `"action": "off"`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleRule {
    pub time: String,
    pub action: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Preset(String),
    Off,
}

impl Action {
    pub const OFF: &'static str = "off";
}

impl ScheduleRule {
    pub fn examples() -> Vec<ScheduleRule> {
        vec![
            ScheduleRule { time: "08:00".into(), action: "Office".into() },
            ScheduleRule { time: "20:00".into(), action: "Evening".into() },
        ]
    }

    /// Minutes since midnight, or None if `time` isn't a valid "H:MM" / "HH:MM".
    pub fn minute_of_day(&self) -> Option<u32> {
        let (h, m) = self.time.trim().split_once(':')?;
        if h.is_empty() || h.len() > 2 || m.len() != 2 {
            return None;
        }
        let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
        (h < 24 && m < 60).then_some(h * 60 + m)
    }

    pub fn action(&self) -> Action {
        let a = self.action.trim();
        if a.eq_ignore_ascii_case(Action::OFF) { Action::Off } else { Action::Preset(a.to_string()) }
    }
}

/// The rule in effect at (`day`, `minute`) and the day it last fired. `day` is any day counter
/// that goes up by one each local day (see `days_from_civil`). Rules with a bad time are ignored.
pub fn active_rule(rules: &[ScheduleRule], day: i64, minute: u32) -> Option<(&ScheduleRule, i64)> {
    let mut valid: Vec<(u32, &ScheduleRule)> =
        rules.iter().filter_map(|r| r.minute_of_day().map(|m| (m, r))).collect();
    valid.sort_by_key(|(m, _)| *m); // stable: among equal times the later rule wins, as on macOS
    if let Some((_, r)) = valid.iter().rev().find(|(m, _)| *m <= minute) {
        return Some((r, day));
    }
    // Before today's first rule: yesterday's last rule is still in effect.
    valid.last().map(|(_, r)| (*r, day - 1))
}

/// Applies the rule in effect, once per firing. Returns true if `settings` changed.
pub fn tick(settings: &mut Settings, day: i64, minute: u32) -> bool {
    if !settings.schedule_enabled {
        return false;
    }
    let Some((rule, fired_day)) = active_rule(&settings.schedule_rules, day, minute) else {
        return false;
    };
    let key = format!("{} {}@{}", rule.time.trim(), rule.action.trim(), fired_day);
    if settings.schedule_last_applied.as_deref() == Some(key.as_str()) {
        return false;
    }
    let action = rule.action();
    settings.schedule_last_applied = Some(key);
    match action {
        Action::Off => settings.enabled = false,
        Action::Preset(name) => {
            if let Some(p) = settings.all_presets().into_iter().find(|p| p.name == name) {
                settings.apply(&p);
                settings.enabled = true;
            }
        }
    }
    true
}

/// Days since 1970-01-01 for a civil date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Preset;

    fn rule(time: &str, action: &str) -> ScheduleRule {
        ScheduleRule { time: time.into(), action: action.into() }
    }

    fn at(h: u32, m: u32) -> u32 {
        h * 60 + m
    }

    fn scheduled() -> Settings {
        Settings { schedule_enabled: true, ..Settings::default() }
    }

    #[test]
    fn parses_times() {
        assert_eq!(rule("8:05", "x").minute_of_day(), Some(485));
        assert_eq!(rule(" 23:59 ", "x").minute_of_day(), Some(1439));
        for bad in ["24:00", "12:60", "12", "12:5", "ab:cd", "", "123:00"] {
            assert_eq!(rule(bad, "x").minute_of_day(), None, "{bad}");
        }
    }

    #[test]
    fn active_rule_wraps_to_yesterday() {
        let rules = ScheduleRule::examples();
        let (r, d) = active_rule(&rules, 100, at(7, 0)).unwrap();
        assert_eq!((r.action.as_str(), d), ("Evening", 99));
        let (r, d) = active_rule(&rules, 100, at(8, 0)).unwrap();
        assert_eq!((r.action.as_str(), d), ("Office", 100));
        let (r, _) = active_rule(&rules, 100, at(23, 0)).unwrap();
        assert_eq!(r.action, "Evening");
        assert!(active_rule(&[], 100, 0).is_none());
        assert!(active_rule(&[rule("nope", "Office")], 100, 0).is_none());
    }

    #[test]
    fn applies_preset_once_per_firing() {
        let mut s = scheduled();
        assert!(tick(&mut s, 100, at(9, 0)));
        assert!(s.enabled);
        assert_eq!(s.current_preset().unwrap().name, "Office");

        // A manual change sticks until the next rule.
        s.apply(&Preset::built_in()[0].clone());
        assert!(!tick(&mut s, 100, at(12, 0)));
        assert_eq!(s.current_preset().unwrap().name, "Default");

        assert!(tick(&mut s, 100, at(20, 0)));
        assert_eq!(s.current_preset().unwrap().name, "Evening");
        // Past midnight the evening rule is still the same firing.
        assert!(!tick(&mut s, 101, at(1, 0)));
        // Next morning the office rule fires again.
        assert!(tick(&mut s, 101, at(8, 0)));
        assert_eq!(s.current_preset().unwrap().name, "Office");
    }

    #[test]
    fn off_rule_turns_filter_off() {
        let mut s = scheduled();
        s.enabled = true;
        s.schedule_rules = vec![rule("22:00", "Off")];
        assert!(tick(&mut s, 5, at(22, 30)));
        assert!(!s.enabled);
    }

    #[test]
    fn disabled_schedule_does_nothing() {
        let mut s = Settings::default();
        assert!(!tick(&mut s, 100, at(9, 0)));
        assert!(!s.enabled);
    }

    #[test]
    fn unknown_preset_is_marked_applied_but_changes_nothing() {
        let mut s = scheduled();
        s.schedule_rules = vec![rule("06:00", "Gone")];
        assert!(tick(&mut s, 3, at(7, 0)));
        assert!(!s.enabled);
        assert!(!tick(&mut s, 3, at(7, 1)));
    }

    #[test]
    fn custom_presets_can_be_scheduled() {
        let mut s = scheduled();
        let mut p = Preset::built_in()[4].clone();
        p.name = "Reading".into();
        p.saturation = 0.2;
        s.custom_presets.push(p);
        s.schedule_rules = vec![rule("06:00", "Reading")];
        assert!(tick(&mut s, 3, at(7, 0)));
        assert_eq!(s.current_preset().unwrap().name, "Reading");
    }

    #[test]
    fn civil_days() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11017);
        assert_eq!(days_from_civil(2026, 1, 1) - days_from_civil(2025, 12, 31), 1);
        assert_eq!(days_from_civil(2024, 3, 1) - days_from_civil(2024, 2, 28), 2);
    }
}
