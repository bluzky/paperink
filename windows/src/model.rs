//! Presets and settings. Same values and rules as the macOS app (`Settings.swift`), but stored as a
//! JSON file the user can edit, since this port has no settings window.

use crate::hotkey::HotKey;
use crate::schedule::{Action, ScheduleRule};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub name: String,
    pub saturation: f64,
    pub black_level: f64,
    pub paper_r: f64,
    pub paper_g: f64,
    pub paper_b: f64,
    pub grain: f64,
    pub grain_density: f64,
    /// One-line description. Built-in presets only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

fn hex(v: u32) -> (f64, f64, f64) {
    (
        ((v >> 16) & 0xFF) as f64 / 255.0,
        ((v >> 8) & 0xFF) as f64 / 255.0,
        (v & 0xFF) as f64 / 255.0,
    )
}

fn make(name: &str, sat: f64, black: f64, paper: u32, grain: f64, density: f64, note: &str) -> Preset {
    let (r, g, b) = hex(paper);
    Preset {
        name: name.into(),
        saturation: sat,
        black_level: black,
        paper_r: r,
        paper_g: g,
        paper_b: b,
        grain,
        grain_density: density,
        note: Some(note.into()),
    }
}

static BUILT_IN: LazyLock<Vec<Preset>> = LazyLock::new(|| {
    vec![
        make("Default", 0.41, 0.04, 0xF5F1E7, 0.03, 1.2,
             "Balanced everyday look: muted colour, soft off-white, faint grain."),
        make("Office", 0.60, 0.02, 0xF7F6F3, 0.02, 1.5,
             "Lightest touch for work and code: near-white paper, deep blacks, colour still clear."),
        make("Color e-ink", 0.38, 0.10, 0xECE8DF, 0.05, 1.45,
             "Typical colour e-reader: muted colour, light grey paper, soft blacks."),
        make("Gallery", 0.55, 0.08, 0xEEEBE3, 0.04, 1.2,
             "Colour e-paper with fuller colour (ACeP / Gallery 3): cool paper, moderate contrast."),
        make("Mono e-ink", 0.00, 0.08, 0xF0EEE8, 0.04, 1.45,
             "Black and white e-reader (Carta): no colour, neutral paper."),
        make("Evening", 0.35, 0.05, 0xF2E0BE, 0.03, 1.2,
             "Warm cream paper for night reading, less blue light."),
    ]
});

impl Preset {
    /// Ordered from closest-to-normal to most paper-like.
    pub fn built_in() -> &'static [Preset] {
        &BUILT_IN
    }

    /// True when every value matches (within slider rounding), ignoring the name.
    pub fn same_values(&self, o: &Preset) -> bool {
        let a = [self.saturation, self.black_level, self.paper_r, self.paper_g, self.paper_b, self.grain, self.grain_density];
        let b = [o.saturation, o.black_level, o.paper_r, o.paper_g, o.paper_b, o.grain, o.grain_density];
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.003)
    }
}

/// Paper colour swatches, from cool white to warm cream (sRGB hex).
pub const PAPER_SWATCHES: [u32; 7] = [0xFBFBFB, 0xF7F6F3, 0xF5F1E7, 0xF0ECE4, 0xEFE6D4, 0xF0E0C0, 0xE8E4DA];

/// Everything the app stores, in `%APPDATA%\Paperink\settings.json`. Missing fields take their
/// defaults, so a hand-edited file only needs the keys it changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub enabled: bool,
    pub saturation: f64,
    pub black_level: f64,
    pub paper_r: f64,
    pub paper_g: f64,
    pub paper_b: f64,
    pub grain: f64,
    pub grain_density: f64,
    /// The preset last applied, so the menu can say "modified from X".
    #[serde(rename = "basePreset")]
    pub base_preset_name: Option<String>,
    pub custom_presets: Vec<Preset>,
    /// Global shortcut that toggles the filter, e.g. "Ctrl+Alt+Shift+E". Empty = none.
    pub hot_key: String,
    pub schedule_enabled: bool,
    pub schedule_rules: Vec<ScheduleRule>,
    /// Which rule firing was last applied (see `schedule::tick`). Not meant to be edited.
    pub schedule_last_applied: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        let p = &Preset::built_in()[0];
        Settings {
            enabled: false,
            saturation: p.saturation,
            black_level: p.black_level,
            paper_r: p.paper_r,
            paper_g: p.paper_g,
            paper_b: p.paper_b,
            grain: p.grain,
            grain_density: p.grain_density,
            base_preset_name: None,
            custom_presets: Vec::new(),
            hot_key: HotKey::DEFAULT.into(),
            schedule_enabled: false,
            schedule_rules: ScheduleRule::examples(),
            schedule_last_applied: None,
        }
    }
}

impl Settings {
    pub fn all_presets(&self) -> Vec<Preset> {
        Preset::built_in().iter().chain(&self.custom_presets).cloned().collect()
    }

    /// The current values as a preset with the given name.
    pub fn snapshot(&self, name: &str) -> Preset {
        Preset {
            name: name.into(),
            saturation: self.saturation,
            black_level: self.black_level,
            paper_r: self.paper_r,
            paper_g: self.paper_g,
            paper_b: self.paper_b,
            grain: self.grain,
            grain_density: self.grain_density,
            note: None,
        }
    }

    /// The preset whose values match the current settings, if any (custom ones win).
    pub fn current_preset(&self) -> Option<Preset> {
        let now = self.snapshot("");
        self.custom_presets
            .iter()
            .chain(Preset::built_in())
            .find(|p| p.same_values(&now))
            .cloned()
    }

    pub fn is_custom(&self, name: &str) -> bool {
        self.custom_presets.iter().any(|p| p.name == name)
    }

    pub fn is_built_in(name: &str) -> bool {
        Preset::built_in().iter().any(|p| p.name == name)
    }

    /// Why `raw` can't be used as a custom preset name, or None if it can.
    pub fn name_problem(&self, raw: &str) -> Option<String> {
        self.name_problem_renaming(raw, None)
    }

    /// Like `name_problem`; `renaming` is the preset being renamed, which may keep its own name.
    pub fn name_problem_renaming(&self, raw: &str, renaming: Option<&str>) -> Option<String> {
        let name = raw.trim();
        if name.is_empty() {
            return Some("Enter a name.".into());
        }
        if name.eq_ignore_ascii_case(Action::OFF) {
            return Some(format!("“{name}” is reserved for schedule rules that turn the filter off."));
        }
        if Self::is_built_in(name) {
            return Some(format!("“{name}” is a built-in preset."));
        }
        if Some(name) != renaming && self.is_custom(name) {
            return Some(format!("You already have a preset called “{name}”."));
        }
        None
    }

    /// A free name for a new preset: "<base> copy", "<base> copy 2", … or "My preset".
    pub fn suggested_name(&self, base: Option<&str>) -> String {
        let stem = base.map(|b| format!("{b} copy")).unwrap_or_else(|| "My preset".into());
        if self.name_problem(&stem).is_none() {
            return stem;
        }
        (2..).map(|i| format!("{stem} {i}")).find(|n| self.name_problem(n).is_none()).unwrap()
    }

    /// Adds the current values as a custom preset and makes it the active preset.
    /// Returns the name used.
    pub fn save_current_as_preset(&mut self) -> String {
        let name = self.suggested_name(self.base_preset_name.clone().as_deref());
        let p = self.snapshot(&name);
        self.custom_presets.push(p.clone());
        self.apply(&p);
        name
    }

    /// Adds a custom preset with the current values under `raw`, and makes it the active
    /// preset. Does nothing if the name can't be used.
    pub fn add_preset(&mut self, raw: &str) {
        let name = raw.trim();
        if self.name_problem(name).is_some() {
            return;
        }
        let p = self.snapshot(name);
        self.custom_presets.push(p.clone());
        self.apply(&p);
    }

    /// Renames a custom preset, and the base preset and schedule rules that refer to it.
    pub fn rename_preset(&mut self, old: &str, raw: &str) {
        let name = raw.trim().to_string();
        if self.name_problem_renaming(&name, Some(old)).is_some() {
            return;
        }
        let Some(p) = self.custom_presets.iter_mut().find(|p| p.name == old) else { return };
        p.name = name.clone();
        if self.base_preset_name.as_deref() == Some(old) {
            self.base_preset_name = Some(name.clone());
        }
        for r in &mut self.schedule_rules {
            if r.action() == Action::Preset(old.to_string()) {
                r.action = name.clone();
            }
        }
    }

    /// Overwrites a custom preset with the current values.
    pub fn update_preset(&mut self, name: &str) {
        let snapshot = self.snapshot(name);
        let Some(p) = self.custom_presets.iter_mut().find(|p| p.name == name) else { return };
        *p = snapshot;
        self.base_preset_name = Some(name.to_string());
    }

    pub fn delete_custom_preset(&mut self, name: &str) {
        self.custom_presets.retain(|p| p.name != name);
        if self.base_preset_name.as_deref() == Some(name) {
            self.base_preset_name = None;
        }
    }

    pub fn set_paper(&mut self, hex: u32) {
        (self.paper_r, self.paper_g, self.paper_b) = self::hex(hex);
    }

    pub fn is_paper(&self, hex: u32) -> bool {
        let c = |v: f64| (v * 255.0).round() as u32;
        (c(self.paper_r) << 16 | c(self.paper_g) << 8 | c(self.paper_b)) == hex
    }

    pub fn apply(&mut self, p: &Preset) {
        self.base_preset_name = Some(p.name.clone());
        self.saturation = p.saturation;
        self.black_level = p.black_level;
        self.paper_r = p.paper_r;
        self.paper_g = p.paper_g;
        self.paper_b = p.paper_b;
        self.grain = p.grain;
        self.grain_density = p.grain_density;
    }

    pub fn paper(&self) -> (f64, f64, f64) {
        (self.paper_r, self.paper_g, self.paper_b)
    }

    /// Clamps values to the macOS slider ranges and drops custom presets whose names can't be
    /// used. Returns a description of each problem found, for the tray menu.
    pub fn sanitize(&mut self) -> Vec<String> {
        let mut problems = Vec::new();
        fn clamp(v: &mut f64, lo: f64, hi: f64) {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { lo };
        }
        clamp(&mut self.saturation, 0.0, 1.0);
        clamp(&mut self.black_level, 0.0, 0.3);
        clamp(&mut self.paper_r, 0.0, 1.0);
        clamp(&mut self.paper_g, 0.0, 1.0);
        clamp(&mut self.paper_b, 0.0, 1.0);
        clamp(&mut self.grain, 0.0, 0.25);
        clamp(&mut self.grain_density, 0.5, 2.0);

        let presets = std::mem::take(&mut self.custom_presets);
        for mut p in presets {
            p.name = p.name.trim().to_string();
            if let Some(why) = self.name_problem(&p.name) {
                problems.push(format!("Preset skipped: {why}"));
                continue;
            }
            clamp(&mut p.saturation, 0.0, 1.0);
            clamp(&mut p.black_level, 0.0, 0.3);
            clamp(&mut p.paper_r, 0.0, 1.0);
            clamp(&mut p.paper_g, 0.0, 1.0);
            clamp(&mut p.paper_b, 0.0, 1.0);
            clamp(&mut p.grain, 0.0, 0.25);
            clamp(&mut p.grain_density, 0.5, 2.0);
            p.note = None;
            self.custom_presets.push(p);
        }

        if let Err(e) = HotKey::parse(&self.hot_key) {
            problems.push(format!("Shortcut “{}”: {e}", self.hot_key));
        }
        let names = self.all_presets();
        for r in &self.schedule_rules {
            if r.minute_of_day().is_none() {
                problems.push(format!("Schedule time “{}” isn't HH:MM; rule ignored.", r.time));
            } else if let Action::Preset(n) = r.action() {
                if !names.iter().any(|p| p.name == n) {
                    problems.push(format!("Schedule rule at {} uses unknown preset “{n}”.", r.time));
                }
            }
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Preset {
        let mut p = Preset::built_in()[0].clone();
        p.name = name.into();
        p.saturation = 0.123;
        p.note = None;
        p
    }

    #[test]
    fn defaults_match_default_preset() {
        let s = Settings::default();
        assert_eq!(s.current_preset().unwrap().name, "Default");
        assert!(!s.enabled);
        assert_eq!(s.hot_key, HotKey::DEFAULT);
    }

    #[test]
    fn built_ins_have_distinct_values() {
        let b = Preset::built_in();
        for (i, p) in b.iter().enumerate() {
            for q in &b[i + 1..] {
                assert!(!p.same_values(q), "{} and {} look the same", p.name, q.name);
            }
        }
    }

    #[test]
    fn same_values_tolerates_rounding_but_not_more() {
        let a = Preset::built_in()[0].clone();
        let mut b = a.clone();
        b.saturation += 0.002;
        b.name = "x".into();
        assert!(a.same_values(&b));
        b.saturation += 0.01;
        assert!(!a.same_values(&b));
    }

    #[test]
    fn apply_sets_values_and_base() {
        let mut s = Settings::default();
        let evening = Preset::built_in()[5].clone();
        s.apply(&evening);
        assert_eq!(s.base_preset_name.as_deref(), Some("Evening"));
        assert_eq!(s.current_preset().unwrap().name, "Evening");
        s.saturation = 0.9;
        assert!(s.current_preset().is_none());
    }

    #[test]
    fn custom_preset_wins_over_built_in_with_same_values() {
        let mut s = Settings::default();
        let mut p = Preset::built_in()[0].clone();
        p.name = "Mine".into();
        s.custom_presets.push(p);
        assert_eq!(s.current_preset().unwrap().name, "Mine");
    }

    #[test]
    fn name_problems() {
        let mut s = Settings::default();
        s.custom_presets.push(named("Mine"));
        assert!(s.name_problem("  ").is_some());
        assert!(s.name_problem("Office").is_some());
        assert!(s.name_problem("Mine").is_some());
        assert!(s.name_problem("OFF").is_some());
        assert!(s.name_problem("Fresh").is_none());
    }

    #[test]
    fn save_current_picks_free_name() {
        let mut s = Settings::default();
        s.apply(&Preset::built_in()[1].clone());
        s.saturation = 0.2;
        assert_eq!(s.save_current_as_preset(), "Office copy");
        s.saturation = 0.3;
        assert_eq!(s.save_current_as_preset(), "Office copy copy");
        s.base_preset_name = None;
        s.saturation = 0.4;
        assert_eq!(s.save_current_as_preset(), "My preset");
        assert_eq!(s.custom_presets.len(), 3);
        assert_eq!(s.current_preset().unwrap().name, "My preset");
    }

    #[test]
    fn sanitize_clamps_and_drops_bad_presets() {
        let mut s = Settings {
            saturation: 4.0,
            grain_density: f64::NAN,
            custom_presets: vec![named("Office"), named("A"), named("A"), named(" B ")],
            ..Settings::default()
        };
        let problems = s.sanitize();
        assert_eq!(s.saturation, 1.0);
        assert_eq!(s.grain_density, 0.5);
        let names: Vec<_> = s.custom_presets.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["A", "B"]);
        assert_eq!(problems.len(), 2);
    }

    #[test]
    fn sanitize_reports_bad_rules_and_shortcut() {
        let mut s = Settings { hot_key: "Ctrl+Banana".into(), ..Settings::default() };
        s.schedule_rules = vec![
            ScheduleRule { time: "25:00".into(), action: "Office".into() },
            ScheduleRule { time: "07:00".into(), action: "Nope".into() },
            ScheduleRule { time: "22:00".into(), action: "off".into() },
        ];
        assert_eq!(s.sanitize().len(), 3);
    }

    #[test]
    fn add_preset_validates_and_applies() {
        let mut s = Settings { saturation: 0.2, ..Settings::default() };
        s.add_preset("  Night ");
        assert_eq!(s.current_preset().unwrap().name, "Night");
        assert_eq!(s.base_preset_name.as_deref(), Some("Night"));
        s.add_preset("Night");
        s.add_preset("Office");
        assert_eq!(s.custom_presets.len(), 1);
    }

    #[test]
    fn rename_updates_base_and_schedule() {
        let mut s = Settings::default();
        s.add_preset("Night");
        s.schedule_rules.push(ScheduleRule { time: "22:00".into(), action: "Night".into() });
        s.rename_preset("Night", "Late");
        assert_eq!(s.custom_presets[0].name, "Late");
        assert_eq!(s.base_preset_name.as_deref(), Some("Late"));
        assert_eq!(s.schedule_rules.last().unwrap().action, "Late");
        assert_eq!(s.schedule_rules[0].action, "Office");
        // Keeping its own name is fine; taking a built-in's is not.
        s.rename_preset("Late", "Late");
        s.rename_preset("Late", "Office");
        assert_eq!(s.custom_presets[0].name, "Late");
    }

    #[test]
    fn update_and_delete() {
        let mut s = Settings::default();
        s.add_preset("Mine");
        s.saturation = 0.9;
        assert!(s.current_preset().is_none());
        s.update_preset("Mine");
        assert_eq!(s.current_preset().unwrap().name, "Mine");
        s.delete_custom_preset("Mine");
        assert!(s.custom_presets.is_empty());
        assert_eq!(s.base_preset_name, None);
    }

    #[test]
    fn paper_hex() {
        let mut s = Settings::default();
        for hex in PAPER_SWATCHES {
            s.set_paper(hex);
            assert!(s.is_paper(hex));
        }
        assert!(!s.is_paper(0xFFFFFF));
    }

    #[test]
    fn json_round_trip_and_partial_files() {
        let s = Settings { custom_presets: vec![named("Mine")], ..Settings::default() };
        let text = serde_json::to_string_pretty(&s).unwrap();
        assert!(text.contains("\"paperR\""));
        assert!(text.contains("\"basePreset\""));
        assert_eq!(serde_json::from_str::<Settings>(&text).unwrap(), s);

        let partial: Settings = serde_json::from_str(r#"{ "enabled": true, "grain": 0.1 }"#).unwrap();
        assert!(partial.enabled);
        assert_eq!(partial.grain, 0.1);
        assert_eq!(partial.saturation, Settings::default().saturation);
    }
}
