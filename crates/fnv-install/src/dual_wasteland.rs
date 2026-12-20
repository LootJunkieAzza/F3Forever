//! Native TTW dual-wasteland configuration, rulesets, and install guards
//! (`docs/design/native-ttw.md`) [design].
//!
//! Kept in a dedicated module so `lib.rs` carries only thin hooks and single-game
//! Fallout: New Vegas / Fallout 3 behavior stays unchanged when dual-wasteland mode is off.

use crate::{check_separation, ini_get, ini_set, key, Config, EngineHome, GameInstall, GameKind, InstallError, Violation};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The linked secondary wasteland install in Native TTW mode, also strictly read-only.
pub(crate) static SECONDARY_GAME_IN_USE: OnceLock<GameInstall> = OnceLock::new();

/// Remember a linked secondary wasteland install in Native TTW mode so [`crate::guard_write`]
/// refuses writes into BOTH original game directories.
pub fn remember_secondary_game(game: &GameInstall) {
    let _ = SECONDARY_GAME_IN_USE.set(game.clone());
}

/// The remembered secondary wasteland install, if any.
pub(crate) fn secondary_game_in_use() -> Option<&'static GameInstall> {
    SECONDARY_GAME_IN_USE.get()
}

impl GameKind {
    /// The other wasteland in a Native TTW dual-wasteland session.
    pub fn other(self) -> GameKind {
        match self {
            GameKind::FalloutNV => GameKind::Fallout3,
            GameKind::Fallout3 => GameKind::FalloutNV,
        }
    }

    /// Short CLI/file slug (`"fnv"` or `"fo3"`).
    pub fn wasteland_slug(self) -> &'static str {
        match self {
            GameKind::FalloutNV => "fnv",
            GameKind::Fallout3 => "fo3",
        }
    }

    /// Human-readable wasteland region name.
    pub fn wasteland_label(self) -> &'static str {
        match self {
            GameKind::FalloutNV => "Mojave Wasteland",
            GameKind::Fallout3 => "Capital Wasteland",
        }
    }

    /// Parse a wasteland selector from CLI/console arguments (`dc`, `fo3`, `capital`,
    /// `fallout3`, `mojave`, `fnv`, `nv`, `falloutnv`).
    pub fn from_wasteland_arg(s: &str) -> Option<GameKind> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fo3" | "fallout3" | "dc" | "capital" | "capital_wasteland" | "capital-wasteland" => Some(GameKind::Fallout3),
            "fnv" | "falloutnv" | "nv" | "mojave" | "mojave_wasteland" | "mojave-wasteland" => Some(GameKind::FalloutNV),
            _ => None,
        }
    }
}

impl EngineHome {
    /// Paired dual-wasteland save directory (`<saves>/dual`).
    pub fn dual_saves(&self) -> PathBuf {
        self.saves().join("dual")
    }

    /// Paired dual-wasteland directory for a specific playthrough ID (`<saves>/dual/<id>`).
    pub fn dual_playthrough_dir(&self, playthrough_id: &str) -> PathBuf {
        self.dual_saves().join(playthrough_id)
    }

    /// Per-wasteland plugin list file: `<home>/plugins.txt` in single-game or classic MPI
    /// TTW mode; `<home>/plugins-fo3.txt` or `<home>/plugins-fnv.txt` in Native TTW
    /// dual-wasteland mode so Fallout 3 and Fallout: New Vegas DLC lists never collide.
    pub fn plugins_file_for(&self, kind: GameKind, dual_wasteland: bool) -> PathBuf {
        if !dual_wasteland {
            return self.plugins_file();
        }
        match kind {
            GameKind::Fallout3 => self.root.join("plugins-fo3.txt"),
            GameKind::FalloutNV => self.root.join("plugins-fnv.txt"),
        }
    }
}

/// Ruleset policy for Native TTW dual-wasteland sessions [design].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DualRuleset {
    /// Each wasteland runs its authentic native rules (Fallout 3 DR-only / Big Guns /
    /// perk-per-level in the Capital Wasteland; Fallout: New Vegas DT+DR / Survival /
    /// perk-every-2-levels in the Mojave Wasteland).
    #[default]
    Native,
    /// Optional toggle: apply Fallout: New Vegas gameplay rules across both wastelands
    /// while keeping Fallout 3 rendering/imagespace/UI-XML guards active in DC.
    UnifiedFnv,
}

impl DualRuleset {
    pub fn parse(s: &str) -> Option<DualRuleset> {
        match s.trim().to_ascii_lowercase().as_str() {
            "native" | "per_wasteland" | "per-wasteland" | "default" => Some(DualRuleset::Native),
            "unified_fnv" | "unified-fnv" | "unified" | "fnv" | "classic_ttw" | "classic-ttw"
            | "ttw" => Some(DualRuleset::UnifiedFnv),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            DualRuleset::Native => "native",
            DualRuleset::UnifiedFnv => "unified_fnv",
        }
    }
}

/// How Fallout 3 bobbleheads grant bonuses in Native TTW [design].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BobbleheadMode {
    /// Vanilla Fallout 3 bonuses (`+1 SPECIAL` / `+10 Skill`).
    #[default]
    Fallout3,
    /// Classic-TTW-inspired unique passive mini-perks carried across both wastelands.
    TtwPerks,
}

impl BobbleheadMode {
    pub fn parse(s: &str) -> Option<BobbleheadMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fallout3" | "fo3" | "native" | "default" => Some(BobbleheadMode::Fallout3),
            "ttw_perks" | "ttw-perks" | "ttw" | "perks" => Some(BobbleheadMode::TtwPerks),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            BobbleheadMode::Fallout3 => "fallout3",
            BobbleheadMode::TtwPerks => "ttw_perks",
        }
    }
}

/// Armor mitigation model applied to Fallout 3 armors in Native TTW [design].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArmorFormulaMode {
    /// Native per-wasteland formula (DR-only in Capital Wasteland, DT+DR in Mojave).
    #[default]
    Native,
    /// Derive balanced DT + residual DR for Fallout 3 armors under Unified TTW rules.
    HybridDtDr,
}

impl ArmorFormulaMode {
    pub fn parse(s: &str) -> Option<ArmorFormulaMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "native" | "default" | "fo3" => Some(ArmorFormulaMode::Native),
            "hybrid_dt_dr" | "hybrid-dt-dr" | "hybrid" | "dt_dr" => Some(ArmorFormulaMode::HybridDtDr),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ArmorFormulaMode::Native => "native",
            ArmorFormulaMode::HybridDtDr => "hybrid_dt_dr",
        }
    }
}

/// Speech check resolution mode in Capital Wasteland dialogue [design].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechCheckMode {
    /// Native Fallout 3 percentage roll.
    #[default]
    Native,
    /// Deterministic Fallout: New Vegas `[Speech X/Y]` threshold check.
    FnvThreshold,
}

impl SpeechCheckMode {
    pub fn parse(s: &str) -> Option<SpeechCheckMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "native" | "default" | "fo3" | "percent" => Some(SpeechCheckMode::Native),
            "fnv_threshold" | "fnv-threshold" | "threshold" | "fnv" => {
                Some(SpeechCheckMode::FnvThreshold)
            }
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SpeechCheckMode::Native => "native",
            SpeechCheckMode::FnvThreshold => "fnv_threshold",
        }
    }
}

/// How the player first arrives in the Mojave Wasteland from the Capital Wasteland [design].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MojaveFirstArrival {
    /// Prompt the player on their first DC -> Mojave boarding.
    #[default]
    AskOnArrival,
    /// Start with Doc Mitchell's opening in Goodsprings and carry passport state through.
    DocMitchellOpening,
    /// Bypass the Goodsprings intro and disembark directly at Freeside North station.
    DirectTrain,
}

impl MojaveFirstArrival {
    pub fn parse(s: &str) -> Option<MojaveFirstArrival> {
        match s.trim().to_ascii_lowercase().as_str() {
            "ask_on_arrival" | "ask-on-arrival" | "ask" | "prompt" | "default" => {
                Some(MojaveFirstArrival::AskOnArrival)
            }
            "doc_mitchell_opening" | "doc-mitchell-opening" | "doc_mitchell" | "doc-mitchell"
            | "opening" => Some(MojaveFirstArrival::DocMitchellOpening),
            "direct_train" | "direct-train" | "direct" | "train" | "freeside" => {
                Some(MojaveFirstArrival::DirectTrain)
            }
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            MojaveFirstArrival::AskOnArrival => "ask_on_arrival",
            MojaveFirstArrival::DocMitchellOpening => "doc_mitchell_opening",
            MojaveFirstArrival::DirectTrain => "direct_train",
        }
    }
}

/// Perk award cadence across Native TTW playthroughs [design].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerkRateMode {
    /// Native per-wasteland rate (every level in DC, every 2 levels in Mojave).
    #[default]
    Native,
    /// One perk every level in both wastelands.
    EveryLevel,
    /// One perk every two levels in both wastelands.
    EveryTwoLevels,
    /// Classic TTW 3.3 split: every level when Hardcore is off, every 2 levels when on.
    TtwHardcoreSplit,
}

impl PerkRateMode {
    pub fn parse(s: &str) -> Option<PerkRateMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "native" | "default" => Some(PerkRateMode::Native),
            "every_level" | "every-level" | "1" => Some(PerkRateMode::EveryLevel),
            "every_two_levels" | "every-two-levels" | "2" => Some(PerkRateMode::EveryTwoLevels),
            "ttw_hardcore_split" | "ttw-hardcore-split" | "ttw_hardcore" | "ttw" => {
                Some(PerkRateMode::TtwHardcoreSplit)
            }
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            PerkRateMode::Native => "native",
            PerkRateMode::EveryLevel => "every_level",
            PerkRateMode::EveryTwoLevels => "every_two_levels",
            PerkRateMode::TtwHardcoreSplit => "ttw_hardcore_split",
        }
    }
}

/// Handling of Fallout 3's Big Guns skill in Native TTW [design].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BigGunsMode {
    /// Preserve all 14 skills (keep both Big Guns and Survival).
    #[default]
    Keep,
    /// Classic-TTW-style merge of Big Guns into Guns / Explosives / Energy Weapons.
    MergeTtw,
}

impl BigGunsMode {
    pub fn parse(s: &str) -> Option<BigGunsMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "keep" | "default" | "native" => Some(BigGunsMode::Keep),
            "merge_ttw" | "merge-ttw" | "merge" | "ttw" => Some(BigGunsMode::MergeTtw),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            BigGunsMode::Keep => "keep",
            BigGunsMode::MergeTtw => "merge_ttw",
        }
    }
}

/// Maximum configurable cross-country rail fare in caps (`0` = free travel) [design].
pub const MAX_TRAIN_FARE_CAPS: i32 = 5_000;

/// Allowed bounds for the dual-wasteland XP curve multiplier [design].
pub const MIN_XP_SCALE: f32 = 0.25;
pub const MAX_XP_SCALE: f32 = 2.0;

/// Clamp a cross-country rail fare to `0..=MAX_TRAIN_FARE_CAPS` [design].
pub const fn clamp_train_fare_caps(caps: i32) -> i32 {
    if caps < 0 {
        0
    } else if caps > MAX_TRAIN_FARE_CAPS {
        MAX_TRAIN_FARE_CAPS
    } else {
        caps
    }
}

/// Clamp a dual-wasteland XP multiplier to `[MIN_XP_SCALE, MAX_XP_SCALE]` (non-finite -> `1.0`) [design].
pub fn clamp_xp_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(MIN_XP_SCALE, MAX_XP_SCALE)
    } else {
        1.0
    }
}

/// Granular per-feature ruleset configuration for Native TTW dual-wasteland sessions [design].
///
/// Built from [`DualRuleset`] presets via [`DualWastelandRules::for_ruleset`] and
/// individually overridable under `[DualWasteland]` in `F3Forever.ini`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DualWastelandRules {
    pub ruleset: DualRuleset,
    /// Unified level cap across both wastelands (`Some(50)` default in dual mode; supports `60`).
    pub max_level: Option<i32>,
    /// Cap fare for the cross-country rail ticket (`0..=5000`, `0` = free).
    pub train_fare_caps: i32,
    /// Science skill required to hack a free rail pass.
    pub train_science_bypass: u8,
    /// Years skipped on the first DC -> Mojave rail trip (`0.0` = off).
    pub first_trip_time_skip_years: f32,
    /// Game days elapsed on subsequent DC <-> Mojave rail trips.
    pub repeat_trip_travel_days: f32,
    pub mojave_first_arrival: MojaveFirstArrival,
    pub companion_wheel_in_dc: bool,
    pub companion_perks_both_wastes: bool,
    pub companion_slot_limit: bool,
    pub unified_crafting: bool,
    pub true_iron_sights_fo3: bool,
    pub armor_formula: ArmorFormulaMode,
    pub hardcore_in_dc: bool,
    pub bobblehead_mode: BobbleheadMode,
    pub speech_check_mode: SpeechCheckMode,
    pub perk_rate: PerkRateMode,
    pub unified_challenges: bool,
    pub dc_goat_traits: bool,
    pub shared_dropboxes: bool,
    pub big_guns_mode: BigGunsMode,
    /// Opt-in Broken Steel bullet-sponge HP & Point Lookout unblockable `+35` damage rebalance [design].
    pub broken_steel_balance: bool,
    /// Dual-wasteland XP award multiplier clamped to `[0.25, 2.0]` (`1.0` default in Native) [design].
    pub xp_scale: f32,
    /// Opt-in FO3 weapon DT-penetration / per-pellet floor balance pass under `HybridDtDr` [design].
    pub fo3_weapon_dt_balance: bool,
}

impl Default for DualWastelandRules {
    fn default() -> Self {
        Self::for_ruleset(DualRuleset::Native)
    }
}

impl DualWastelandRules {
    /// Construct the preset ruleset baseline for `ruleset`.
    ///
    /// Both presets preserve `BigGunsMode::Keep` so all 14 skills stay intact unless the
    /// user explicitly opts into `merge_ttw`.
    pub fn for_ruleset(ruleset: DualRuleset) -> Self {
        let unified = ruleset == DualRuleset::UnifiedFnv;
        Self {
            ruleset,
            max_level: Some(50),
            train_fare_caps: 500,
            train_science_bypass: 50,
            first_trip_time_skip_years: 9.0,
            repeat_trip_travel_days: 14.0,
            mojave_first_arrival: MojaveFirstArrival::AskOnArrival,
            companion_wheel_in_dc: unified,
            companion_perks_both_wastes: true,
            companion_slot_limit: true,
            unified_crafting: true,
            true_iron_sights_fo3: true,
            armor_formula: if unified {
                ArmorFormulaMode::HybridDtDr
            } else {
                ArmorFormulaMode::Native
            },
            hardcore_in_dc: true,
            bobblehead_mode: if unified {
                BobbleheadMode::TtwPerks
            } else {
                BobbleheadMode::Fallout3
            },
            speech_check_mode: if unified {
                SpeechCheckMode::FnvThreshold
            } else {
                SpeechCheckMode::Native
            },
            perk_rate: if unified {
                PerkRateMode::TtwHardcoreSplit
            } else {
                PerkRateMode::Native
            },
            unified_challenges: true,
            dc_goat_traits: unified,
            shared_dropboxes: true,
            big_guns_mode: BigGunsMode::Keep,
            broken_steel_balance: unified,
            xp_scale: if unified { 0.75 } else { 1.0 },
            fo3_weapon_dt_balance: unified,
        }
    }
}

/// Optional Native TTW dual-wasteland settings read from `[DualWasteland]` (and the
/// backward-compatible `[Game] LinkedFallout3Path` / `LinkedFalloutNVPath` keys) in
/// `F3Forever.ini` [design].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DualWastelandConfig {
    /// Explicit `[DualWasteland] Enabled=1|0` toggle. `None` enables dual-wasteland
    /// automatically when both distinct read-only installs are configured.
    pub enabled: Option<bool>,
    /// Read-only Fallout 3 install folder.
    pub fallout3_dir: Option<PathBuf>,
    /// Read-only Fallout: New Vegas install folder.
    pub fallout_nv_dir: Option<PathBuf>,
    /// Native per-wasteland rules (default) or unified FNV rules.
    pub ruleset: DualRuleset,
    /// Optional unified level cap across both wastelands (`[DualWasteland] MaxLevel=50`).
    /// Defaults to `Some(50)` in active dual-wasteland sessions when unset.
    pub max_level: Option<i32>,
    /// Game days elapsed during cross-country train travel (`[DualWasteland] TrainTravelDays`,
    /// default `14.0`; `0` for instant travel).
    pub train_travel_days: Option<f32>,
    /// Granular Wave 2 ruleset toggles (synced with `ruleset`, `max_level`, and
    /// `train_travel_days` via [`DualWastelandConfig::effective_rules`]).
    pub rules: DualWastelandRules,
}

impl DualWastelandConfig {
    pub fn is_empty(&self) -> bool {
        self.enabled.is_none()
            && self.fallout3_dir.is_none()
            && self.fallout_nv_dir.is_none()
            && self.ruleset == DualRuleset::Native
            && self.max_level.is_none()
            && self.train_travel_days.is_none()
            && self.rules == DualWastelandRules::for_ruleset(DualRuleset::Native)
    }

    /// Resolve effective [`DualWastelandRules`] keeping Wave 1 shorthand fields
    /// (`ruleset`, `max_level`, `train_travel_days`) and `rules` synchronized.
    pub fn effective_rules(&self) -> DualWastelandRules {
        let mut r = if self.rules.ruleset == self.ruleset {
            self.rules
        } else {
            DualWastelandRules::for_ruleset(self.ruleset)
        };
        if let Some(cap) = self.max_level {
            r.max_level = Some(cap);
        }
        if let Some(days) = self.train_travel_days {
            r.repeat_trip_travel_days = days;
        }
        r
    }
}

/// Validated pair of read-only original installs for Native TTW [design].
#[derive(Debug, Clone)]
pub struct DualWastelandInstalls {
    pub fallout3: GameInstall,
    pub fallout_nv: GameInstall,
    pub ruleset: DualRuleset,
    pub max_level: i32,
    pub train_travel_days: f32,
    pub rules: DualWastelandRules,
}

impl DualWastelandInstalls {
    pub fn for_kind(&self, kind: GameKind) -> &GameInstall {
        match kind {
            GameKind::Fallout3 => &self.fallout3,
            GameKind::FalloutNV => &self.fallout_nv,
        }
    }

    pub fn other(&self, kind: GameKind) -> &GameInstall {
        self.for_kind(kind.other())
    }

    pub fn check_all_files(&self) -> Result<(), InstallError> {
        self.fallout3.check_files()?;
        self.fallout_nv.check_files()?;
        Ok(())
    }

    pub fn check_separation(&self, home: &EngineHome, exe: Option<&Path>) -> Vec<Violation> {
        let mut v = check_separation(home, &self.fallout3, exe);
        for item in check_separation(home, &self.fallout_nv, exe) {
            if !v.contains(&item) {
                v.push(item);
            }
        }
        v
    }
}

fn parse_ini_bool(raw: &str) -> Option<bool> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

impl DualWastelandConfig {
    /// Parse `[DualWasteland]` (and `[Game] LinkedFallout3Path`/`LinkedFalloutNVPath`) keys.
    pub(crate) fn from_ini(text: &str) -> DualWastelandConfig {
        let trim_path = |raw: String| {
            let trimmed = raw.trim_matches('"').trim().to_owned();
            (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
        };
        let fallout3_dir = ini_get(text, "DualWasteland", "Fallout3Path")
            .and_then(trim_path)
            .or_else(|| ini_get(text, "Game", "LinkedFallout3Path").and_then(trim_path));
        let fallout_nv_dir = ini_get(text, "DualWasteland", "FalloutNVPath")
            .and_then(trim_path)
            .or_else(|| ini_get(text, "Game", "LinkedFalloutNVPath").and_then(trim_path));
        let enabled = ini_get(text, "DualWasteland", "Enabled").and_then(|v| parse_ini_bool(&v));
        let ruleset = ini_get(text, "DualWasteland", "Ruleset")
            .and_then(|v| DualRuleset::parse(&v))
            .unwrap_or(DualRuleset::Native);
        let max_level = ini_get(text, "DualWasteland", "MaxLevel")
            .and_then(|v| v.trim().parse::<i32>().ok())
            .filter(|&n| n > 0);
        let train_travel_days = ini_get(text, "DualWasteland", "TrainTravelDays")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|&d| d >= 0.0 && d.is_finite());
        let mut rules = DualWastelandRules::for_ruleset(ruleset);
        if let Some(cap) = max_level {
            rules.max_level = Some(cap);
        }
        if let Some(days) = train_travel_days {
            rules.repeat_trip_travel_days = days;
        }
        if let Some(v) = ini_get(text, "DualWasteland", "TrainFareCaps")
            .and_then(|s| s.trim().parse::<i32>().ok())
        {
            rules.train_fare_caps = clamp_train_fare_caps(v);
        }
        if let Some(v) = ini_get(text, "DualWasteland", "TrainScienceBypass")
            .and_then(|s| s.trim().parse::<u8>().ok())
        {
            rules.train_science_bypass = v.min(100);
        }
        if let Some(v) = ini_get(text, "DualWasteland", "FirstTripTimeSkipYears")
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|&y| y >= 0.0 && y.is_finite())
        {
            rules.first_trip_time_skip_years = v;
        }
        if let Some(v) = ini_get(text, "DualWasteland", "MojaveFirstArrival")
            .and_then(|s| MojaveFirstArrival::parse(&s))
        {
            rules.mojave_first_arrival = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "CompanionWheelInDC").and_then(|s| parse_ini_bool(&s))
        {
            rules.companion_wheel_in_dc = v;
        }
        if let Some(v) = ini_get(text, "DualWasteland", "CompanionPerksBothWastes")
            .and_then(|s| parse_ini_bool(&s))
        {
            rules.companion_perks_both_wastes = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "CompanionSlotLimit").and_then(|s| parse_ini_bool(&s))
        {
            rules.companion_slot_limit = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "UnifiedCrafting").and_then(|s| parse_ini_bool(&s))
        {
            rules.unified_crafting = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "TrueIronSightsFO3").and_then(|s| parse_ini_bool(&s))
        {
            rules.true_iron_sights_fo3 = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "ArmorFormula").and_then(|s| ArmorFormulaMode::parse(&s))
        {
            rules.armor_formula = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "HardcoreInDC").and_then(|s| parse_ini_bool(&s))
        {
            rules.hardcore_in_dc = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "BobbleheadMode").and_then(|s| BobbleheadMode::parse(&s))
        {
            rules.bobblehead_mode = v;
        }
        if let Some(v) = ini_get(text, "DualWasteland", "SpeechCheckMode")
            .and_then(|s| SpeechCheckMode::parse(&s))
        {
            rules.speech_check_mode = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "PerkRate").and_then(|s| PerkRateMode::parse(&s))
        {
            rules.perk_rate = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "UnifiedChallenges").and_then(|s| parse_ini_bool(&s))
        {
            rules.unified_challenges = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "DCGoatTraits").and_then(|s| parse_ini_bool(&s))
        {
            rules.dc_goat_traits = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "SharedDropboxes").and_then(|s| parse_ini_bool(&s))
        {
            rules.shared_dropboxes = v;
        }
        if let Some(v) =
            ini_get(text, "DualWasteland", "BigGunsMode").and_then(|s| BigGunsMode::parse(&s))
        {
            rules.big_guns_mode = v;
        }
        if let Some(v) = ini_get(text, "DualWasteland", "BrokenSteelBalance")
            .and_then(|s| parse_ini_bool(&s))
        {
            rules.broken_steel_balance = v;
        }
        if let Some(v) = ini_get(text, "DualWasteland", "XpScale")
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|x| x.is_finite())
        {
            rules.xp_scale = clamp_xp_scale(v);
        }
        if let Some(v) = ini_get(text, "DualWasteland", "Fo3WeaponDtBalance")
            .and_then(|s| parse_ini_bool(&s))
        {
            rules.fo3_weapon_dt_balance = v;
        }
        DualWastelandConfig {
            enabled,
            fallout3_dir,
            fallout_nv_dir,
            ruleset,
            max_level,
            train_travel_days,
            rules,
        }
    }

    /// Write any non-default `[DualWasteland]` keys to `t`, leaving single-game INIs untouched.
    pub(crate) fn write_to_ini(&self, mut t: String) -> String {
        if self.is_empty() {
            return t;
        }
        let rules = self.effective_rules();
        let preset = DualWastelandRules::for_ruleset(self.ruleset);
        let write_bool = |t: &mut String, key: &str, val: bool, def: bool| {
            if val != def || ini_get(t, "DualWasteland", key).is_some() {
                *t = ini_set(t, "DualWasteland", key, if val { "1" } else { "0" });
            }
        };
        let write_str = |t: &mut String, key: &str, val: &str, def: &str| {
            if val != def || ini_get(t, "DualWasteland", key).is_some() {
                *t = ini_set(t, "DualWasteland", key, val);
            }
        };
        if let Some(enabled) = self.enabled {
            t = ini_set(&t, "DualWasteland", "Enabled", if enabled { "1" } else { "0" });
        }
        if let Some(fo3) = &self.fallout3_dir {
            t = ini_set(&t, "DualWasteland", "Fallout3Path", &fo3.to_string_lossy());
        }
        if let Some(fnv) = &self.fallout_nv_dir {
            t = ini_set(&t, "DualWasteland", "FalloutNVPath", &fnv.to_string_lossy());
        }
        if self.ruleset != DualRuleset::Native || ini_get(&t, "DualWasteland", "Ruleset").is_some() {
            t = ini_set(&t, "DualWasteland", "Ruleset", self.ruleset.as_str());
        }
        if let Some(cap) = self.max_level.or_else(|| {
            (rules.max_level != preset.max_level
                || ini_get(&t, "DualWasteland", "MaxLevel").is_some())
            .then_some(rules.max_level)
            .flatten()
        }) {
            t = ini_set(&t, "DualWasteland", "MaxLevel", &cap.to_string());
        }
        if rules.train_fare_caps != preset.train_fare_caps
            || ini_get(&t, "DualWasteland", "TrainFareCaps").is_some()
        {
            t = ini_set(
                &t,
                "DualWasteland",
                "TrainFareCaps",
                &clamp_train_fare_caps(rules.train_fare_caps).to_string(),
            );
        }
        if rules.train_science_bypass != preset.train_science_bypass
            || ini_get(&t, "DualWasteland", "TrainScienceBypass").is_some()
        {
            t = ini_set(
                &t,
                "DualWasteland",
                "TrainScienceBypass",
                &rules.train_science_bypass.to_string(),
            );
        }
        if (rules.first_trip_time_skip_years - preset.first_trip_time_skip_years).abs()
            > f32::EPSILON
            || ini_get(&t, "DualWasteland", "FirstTripTimeSkipYears").is_some()
        {
            t = ini_set(
                &t,
                "DualWasteland",
                "FirstTripTimeSkipYears",
                &format!("{}", rules.first_trip_time_skip_years),
            );
        }
        if self.train_travel_days.is_some()
            || (rules.repeat_trip_travel_days - preset.repeat_trip_travel_days).abs()
                > f32::EPSILON
            || ini_get(&t, "DualWasteland", "TrainTravelDays").is_some()
        {
            t = ini_set(
                &t,
                "DualWasteland",
                "TrainTravelDays",
                &format!("{}", rules.repeat_trip_travel_days),
            );
        }
        write_str(
            &mut t,
            "MojaveFirstArrival",
            rules.mojave_first_arrival.as_str(),
            preset.mojave_first_arrival.as_str(),
        );
        write_bool(
            &mut t,
            "CompanionWheelInDC",
            rules.companion_wheel_in_dc,
            preset.companion_wheel_in_dc,
        );
        write_bool(
            &mut t,
            "CompanionPerksBothWastes",
            rules.companion_perks_both_wastes,
            preset.companion_perks_both_wastes,
        );
        write_bool(
            &mut t,
            "CompanionSlotLimit",
            rules.companion_slot_limit,
            preset.companion_slot_limit,
        );
        write_bool(&mut t, "UnifiedCrafting", rules.unified_crafting, preset.unified_crafting);
        write_bool(
            &mut t,
            "TrueIronSightsFO3",
            rules.true_iron_sights_fo3,
            preset.true_iron_sights_fo3,
        );
        write_str(
            &mut t,
            "ArmorFormula",
            rules.armor_formula.as_str(),
            preset.armor_formula.as_str(),
        );
        write_bool(&mut t, "HardcoreInDC", rules.hardcore_in_dc, preset.hardcore_in_dc);
        write_str(
            &mut t,
            "BobbleheadMode",
            rules.bobblehead_mode.as_str(),
            preset.bobblehead_mode.as_str(),
        );
        write_str(
            &mut t,
            "SpeechCheckMode",
            rules.speech_check_mode.as_str(),
            preset.speech_check_mode.as_str(),
        );
        write_str(&mut t, "PerkRate", rules.perk_rate.as_str(), preset.perk_rate.as_str());
        write_bool(
            &mut t,
            "UnifiedChallenges",
            rules.unified_challenges,
            preset.unified_challenges,
        );
        write_bool(&mut t, "DCGoatTraits", rules.dc_goat_traits, preset.dc_goat_traits);
        write_bool(&mut t, "SharedDropboxes", rules.shared_dropboxes, preset.shared_dropboxes);
        write_str(
            &mut t,
            "BigGunsMode",
            rules.big_guns_mode.as_str(),
            preset.big_guns_mode.as_str(),
        );
        write_bool(
            &mut t,
            "BrokenSteelBalance",
            rules.broken_steel_balance,
            preset.broken_steel_balance,
        );
        let xp_scale = clamp_xp_scale(rules.xp_scale);
        if (xp_scale - preset.xp_scale).abs() > f32::EPSILON
            || ini_get(&t, "DualWasteland", "XpScale").is_some()
        {
            t = ini_set(&t, "DualWasteland", "XpScale", &format!("{xp_scale}"));
        }
        write_bool(
            &mut t,
            "Fo3WeaponDtBalance",
            rules.fo3_weapon_dt_balance,
            preset.fo3_weapon_dt_balance,
        );
        t
    }
}

impl Config {
    /// Resolve a validated Fallout 3 + Fallout: New Vegas install pair for Native TTW.
    ///
    /// Returns `Ok(None)` when dual-wasteland mode is disabled or only one wasteland is
    /// configured (preserving 100% single-game and classic MPI TTW compatibility).
    pub fn resolve_dual_wasteland(&self, active: Option<&GameInstall>) -> Result<Option<DualWastelandInstalls>, InstallError> {
        if self.dual_wasteland.enabled == Some(false) {
            return Ok(None);
        }
        let primary = match active {
            Some(g) => Some(g.clone()),
            None => match &self.game_dir {
                Some(p) => GameInstall::open(p).ok(),
                None => None,
            },
        };
        let fo3_candidate = match &self.dual_wasteland.fallout3_dir {
            Some(p) => Some(GameInstall::open(p)?),
            None => primary.as_ref().filter(|g| g.kind == GameKind::Fallout3).cloned(),
        };
        let fnv_candidate = match &self.dual_wasteland.fallout_nv_dir {
            Some(p) => Some(GameInstall::open(p)?),
            None => primary.as_ref().filter(|g| g.kind == GameKind::FalloutNV).cloned(),
        };
        let (Some(fo3), Some(fnv)) = (fo3_candidate, fnv_candidate) else {
            return Ok(None);
        };
        if fo3.kind != GameKind::Fallout3 {
            return Err(InstallError::Config(format!(
                "DualWasteland Fallout3Path ({}) is {}, not a standalone Fallout 3 install",
                fo3.root.display(),
                fo3.kind.display_name()
            )));
        }
        if fnv.kind != GameKind::FalloutNV {
            return Err(InstallError::Config(format!(
                "DualWasteland FalloutNVPath ({}) is {}, not a Fallout: New Vegas install",
                fnv.root.display(),
                fnv.kind.display_name()
            )));
        }
        if key(&fo3.root) == key(&fnv.root) {
            return Ok(None);
        }
        let rules = self.dual_wasteland.effective_rules();
        Ok(Some(DualWastelandInstalls {
            fallout3: fo3,
            fallout_nv: fnv,
            ruleset: self.dual_wasteland.ruleset,
            max_level: rules.max_level.unwrap_or(50),
            train_travel_days: rules.repeat_trip_travel_days,
            rules,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(label: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fnv-install-dual-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn dual_wasteland_config_detection_and_isolation() {
        let t = tmp("dual-wasteland");
        let fo3 = t.join("FO3");
        let fnv = t.join("FNV");
        std::fs::create_dir_all(fo3.join("Data")).unwrap();
        std::fs::create_dir_all(fnv.join("Data")).unwrap();
        std::fs::write(fo3.join("Data").join("Fallout3.esm"), b"TES4").unwrap();
        std::fs::write(fnv.join("Data").join("FalloutNV.esm"), b"TES4").unwrap();

        // Single-game config resolves no dual-wasteland pair.
        let single = Config::from_ini(&format!("[Game]\nPath={}\n", fnv.display()));
        assert!(single.resolve_dual_wasteland(None).unwrap().is_none());

        // [Game] LinkedFallout3Path shorthand + [Game] Path=FNV resolves both.
        let linked = Config::from_ini(&format!(
            "[Game]\nPath={}\nLinkedFallout3Path={}\n",
            fnv.display(),
            fo3.display()
        ));
        let dual = linked.resolve_dual_wasteland(None).unwrap().expect("dual installs");
        assert_eq!(dual.fallout3.kind, GameKind::Fallout3);
        assert_eq!(dual.fallout_nv.kind, GameKind::FalloutNV);
        assert_eq!(dual.ruleset, DualRuleset::Native);
        assert_eq!(dual.other(GameKind::Fallout3).kind, GameKind::FalloutNV);
        assert_eq!(dual.other(GameKind::FalloutNV).kind, GameKind::Fallout3);

        // Explicit [DualWasteland] section with Ruleset=unified_fnv round-trips cleanly.
        let cfg = Config {
            game_dir: Some(fnv.clone()),
            dual_wasteland: DualWastelandConfig {
                enabled: Some(true),
                fallout3_dir: Some(fo3.clone()),
                fallout_nv_dir: Some(fnv.clone()),
                ruleset: DualRuleset::UnifiedFnv,
                max_level: Some(50),
                train_travel_days: Some(14.0),
                ..DualWastelandConfig::default()
            },
            ..Config::default()
        };
        let ini = cfg.to_ini("");
        let parsed = Config::from_ini(&ini);
        assert_eq!(parsed.dual_wasteland.enabled, Some(true));
        assert_eq!(parsed.dual_wasteland.ruleset, DualRuleset::UnifiedFnv);
        let dual2 = parsed.resolve_dual_wasteland(None).unwrap().unwrap();
        assert_eq!(dual2.ruleset, DualRuleset::UnifiedFnv);

        // Enabled=0 disables dual-wasteland even when both paths exist.
        let disabled = Config::from_ini(&format!(
            "[Game]\nPath={}\n[DualWasteland]\nEnabled=0\nFallout3Path={}\nFalloutNVPath={}\n",
            fnv.display(),
            fo3.display(),
            fnv.display()
        ));
        assert!(disabled.resolve_dual_wasteland(None).unwrap().is_none());

        // Classic MPI TTW folder passed as Fallout3Path is rejected cleanly.
        let ttw = t.join("ClassicTTW");
        std::fs::create_dir_all(ttw.join("Data")).unwrap();
        std::fs::write(ttw.join("Data").join("FalloutNV.esm"), b"TES4").unwrap();
        std::fs::write(ttw.join("Data").join("Fallout3.esm"), b"TES4").unwrap();
        let bad = Config::from_ini(&format!(
            "[DualWasteland]\nFallout3Path={}\nFalloutNVPath={}\n",
            ttw.display(),
            fnv.display()
        ));
        assert!(bad.resolve_dual_wasteland(None).is_err());

        // Scoped plugins file paths stay separate in dual mode and unchanged in single mode.
        let home = EngineHome::new(t.join("home"));
        assert_eq!(home.plugins_file_for(GameKind::Fallout3, false), home.root.join("plugins.txt"));
        assert_eq!(home.plugins_file_for(GameKind::FalloutNV, false), home.root.join("plugins.txt"));
        assert_eq!(home.plugins_file_for(GameKind::Fallout3, true), home.root.join("plugins-fo3.txt"));
        assert_eq!(home.plugins_file_for(GameKind::FalloutNV, true), home.root.join("plugins-fnv.txt"));

        // Wasteland argument parsing.
        assert_eq!(GameKind::from_wasteland_arg("dc"), Some(GameKind::Fallout3));
        assert_eq!(GameKind::from_wasteland_arg("FO3"), Some(GameKind::Fallout3));
        assert_eq!(GameKind::from_wasteland_arg("mojave"), Some(GameKind::FalloutNV));
        assert_eq!(GameKind::from_wasteland_arg("fnv"), Some(GameKind::FalloutNV));
        assert_eq!(GameKind::from_wasteland_arg("skyrim"), None);

        std::fs::remove_dir_all(&t).ok();
    }

    #[test]
    fn dual_wasteland_rules_presets_ini_overrides_and_default_omission() {
        let native = DualWastelandRules::for_ruleset(DualRuleset::Native);
        assert_eq!(native.ruleset, DualRuleset::Native);
        assert_eq!(native.max_level, Some(50));
        assert_eq!(native.train_fare_caps, 500);
        assert_eq!(native.train_science_bypass, 50);
        assert_eq!(native.first_trip_time_skip_years, 9.0);
        assert_eq!(native.repeat_trip_travel_days, 14.0);
        assert_eq!(native.mojave_first_arrival, MojaveFirstArrival::AskOnArrival);
        assert!(!native.companion_wheel_in_dc);
        assert!(native.companion_perks_both_wastes);
        assert!(native.companion_slot_limit);
        assert!(native.unified_crafting);
        assert!(native.true_iron_sights_fo3);
        assert_eq!(native.armor_formula, ArmorFormulaMode::Native);
        assert!(native.hardcore_in_dc);
        assert_eq!(native.bobblehead_mode, BobbleheadMode::Fallout3);
        assert_eq!(native.speech_check_mode, SpeechCheckMode::Native);
        assert_eq!(native.perk_rate, PerkRateMode::Native);
        assert!(native.unified_challenges);
        assert!(!native.dc_goat_traits);
        assert!(native.shared_dropboxes);
        assert_eq!(native.big_guns_mode, BigGunsMode::Keep);
        assert!(!native.broken_steel_balance);
        assert_eq!(native.xp_scale, 1.0);
        assert!(!native.fo3_weapon_dt_balance);

        let unified = DualWastelandRules::for_ruleset(DualRuleset::UnifiedFnv);
        assert_eq!(unified.ruleset, DualRuleset::UnifiedFnv);
        assert!(unified.companion_wheel_in_dc);
        assert_eq!(unified.armor_formula, ArmorFormulaMode::HybridDtDr);
        assert_eq!(unified.bobblehead_mode, BobbleheadMode::TtwPerks);
        assert_eq!(unified.speech_check_mode, SpeechCheckMode::FnvThreshold);
        assert_eq!(unified.perk_rate, PerkRateMode::TtwHardcoreSplit);
        assert!(unified.dc_goat_traits);
        assert_eq!(unified.big_guns_mode, BigGunsMode::Keep);
        assert!(unified.broken_steel_balance);
        assert_eq!(unified.xp_scale, 0.75);
        assert!(unified.fo3_weapon_dt_balance);

        // classic_ttw alias resolves to UnifiedFnv preset and default-omission keeps INI minimal.
        let alias = Config::from_ini("[DualWasteland]\nEnabled=1\nRuleset=classic_ttw\n");
        assert_eq!(alias.dual_wasteland.ruleset, DualRuleset::UnifiedFnv);
        assert_eq!(alias.dual_wasteland.effective_rules(), unified);
        let minimal_ini = alias.to_ini("");
        assert!(minimal_ini.contains("Ruleset=unified_fnv"));
        assert!(!minimal_ini.contains("BobbleheadMode="));
        assert!(!minimal_ini.contains("ArmorFormula="));
        assert!(!minimal_ini.contains("BigGunsMode="));
        assert!(!minimal_ini.contains("TrainFareCaps="));
        assert!(!minimal_ini.contains("BrokenSteelBalance="));
        assert!(!minimal_ini.contains("XpScale="));
        assert!(!minimal_ini.contains("Fo3WeaponDtBalance="));

        // Out-of-range numeric values clamp cleanly.
        let clamped = Config::from_ini(
            "[DualWasteland]\nEnabled=1\nTrainFareCaps=99999\nXpScale=0.05\n",
        );
        assert_eq!(clamped.dual_wasteland.rules.train_fare_caps, 5000);
        assert_eq!(clamped.dual_wasteland.rules.xp_scale, 0.25);
        let clamped_neg = Config::from_ini(
            "[DualWasteland]\nEnabled=1\nTrainFareCaps=-50\nXpScale=9.0\n",
        );
        assert_eq!(clamped_neg.dual_wasteland.rules.train_fare_caps, 0);
        assert_eq!(clamped_neg.dual_wasteland.rules.xp_scale, 2.0);
        assert_eq!(clamp_xp_scale(f32::NAN), 1.0);

        // Individual overrides parse, write, and round-trip cleanly.
        let mut custom = DualWastelandRules::for_ruleset(DualRuleset::UnifiedFnv);
        custom.max_level = Some(60);
        custom.train_fare_caps = 0;
        custom.train_science_bypass = 75;
        custom.first_trip_time_skip_years = 0.0;
        custom.repeat_trip_travel_days = 7.0;
        custom.mojave_first_arrival = MojaveFirstArrival::DirectTrain;
        custom.companion_wheel_in_dc = false;
        custom.companion_perks_both_wastes = false;
        custom.companion_slot_limit = false;
        custom.unified_crafting = false;
        custom.true_iron_sights_fo3 = false;
        custom.armor_formula = ArmorFormulaMode::Native;
        custom.hardcore_in_dc = false;
        custom.bobblehead_mode = BobbleheadMode::Fallout3;
        custom.speech_check_mode = SpeechCheckMode::Native;
        custom.perk_rate = PerkRateMode::EveryLevel;
        custom.unified_challenges = false;
        custom.dc_goat_traits = false;
        custom.shared_dropboxes = false;
        custom.big_guns_mode = BigGunsMode::MergeTtw;
        custom.broken_steel_balance = false;
        custom.xp_scale = 0.5;
        custom.fo3_weapon_dt_balance = false;

        let cfg = Config {
            dual_wasteland: DualWastelandConfig {
                enabled: Some(true),
                ruleset: DualRuleset::UnifiedFnv,
                max_level: Some(60),
                train_travel_days: Some(7.0),
                rules: custom,
                ..DualWastelandConfig::default()
            },
            ..Config::default()
        };
        let ini = cfg.to_ini("");
        let parsed = Config::from_ini(&ini);
        assert_eq!(parsed.dual_wasteland.effective_rules(), custom);
        assert_eq!(parsed.dual_wasteland.max_level, Some(60));
        assert_eq!(parsed.dual_wasteland.train_travel_days, Some(7.0));
        assert_eq!(parsed.dual_wasteland.rules.big_guns_mode, BigGunsMode::MergeTtw);

        // Single-game INI stays completely clean (no [DualWasteland] section emitted).
        let single = Config::from_ini("[Game]\nPath=FalloutNV\n");
        assert!(single.dual_wasteland.is_empty());
        assert!(!single.to_ini("").contains("[DualWasteland]"));

        // Existing Wave 1 struct-literal style (ruleset overridden without updating rules).
        let w1_style = DualWastelandConfig {
            enabled: Some(true),
            ruleset: DualRuleset::UnifiedFnv,
            ..DualWastelandConfig::default()
        };
        assert_eq!(w1_style.effective_rules(), unified);
    }
}
