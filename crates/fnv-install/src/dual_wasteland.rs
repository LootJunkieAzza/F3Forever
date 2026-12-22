//! Native TTW dual-wasteland configuration, and install guards
//! (`docs/design/native-ttw.md`) [design].
//!
//! Kept in a dedicated module so `lib.rs` carries only thin hooks and single-game
//! Fallout: New Vegas / Fallout 3 behavior stays unchanged when dual-wasteland mode is off.

use crate::{
    check_separation, ini_get, ini_set, key, Config, EngineHome, GameInstall, GameKind,
    InstallError, Violation,
};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The other original installs this process knows besides [`crate::GAME_IN_USE`]: the linked
/// second wasteland of a paired session, and in the launcher every install its settings
/// name. All strictly read-only. The list only grows, so a guard never loosens (#38).
static OTHER_GAMES_IN_USE: Mutex<Vec<&'static GameInstall>> = Mutex::new(Vec::new());

/// Remember another original install (the linked second wasteland, or any install the
/// settings name) so [`crate::guard_write`] and
/// [`crate::home_location::check_new_home`] refuse it as they refuse the first. Every
/// call adds its install; one already remembered is not added twice.
pub fn remember_secondary_game(game: &GameInstall) {
    let mut games = OTHER_GAMES_IN_USE.lock().unwrap_or_else(|e| e.into_inner());
    if !games.iter().any(|g| key(&g.root) == key(&game.root)) {
        // A handful per process (the installs a settings file can name), kept for its life.
        games.push(Box::leak(Box::new(game.clone())));
    }
}

/// The remembered other installs ([`remember_secondary_game`]).
pub(crate) fn secondary_games_in_use() -> Vec<&'static GameInstall> {
    OTHER_GAMES_IN_USE.lock().unwrap_or_else(|e| e.into_inner()).clone()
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
}

impl EngineHome {
    /// Paired dual-wasteland save directory (`<saves>/dual`).
    pub fn dual_saves(&self) -> PathBuf {
        self.saves().join("dual")
    }

    /// Per-wasteland plugin list file: `<home>/plugins.txt` in single-game or classic MPI
    /// TTW mode; `<home>/plugins-fo3.txt` or `<home>/plugins-fnv.txt` in Native TTW
    /// dual-wasteland mode so Fallout 3 and Fallout: New Vegas DLC lists never collide.
    pub fn plugins_file_for(&self, kind: GameKind, dual_wasteland: bool) -> PathBuf {
        if !dual_wasteland {
            return self.root.join(crate::plugins::PLUGINS_FILE);
        }
        match kind {
            GameKind::Fallout3 => self.root.join("plugins-fo3.txt"),
            GameKind::FalloutNV => self.root.join("plugins-fnv.txt"),
        }
    }
}

/// [design] Opt-in mount and plugin isolation. Paths alone never enable it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DualWastelandConfig {
    pub enabled: bool,
    pub active: Option<GameKind>,
    pub fallout3_dir: Option<PathBuf>,
    pub fallout_nv_dir: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct DualWastelandInstalls {
    pub active: GameKind,
    pub fallout3: GameInstall,
    pub fallout_nv: GameInstall,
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
    /// Parse the `[DualWasteland]` keys.
    pub(crate) fn from_ini(text: &str) -> DualWastelandConfig {
        let trim_path = |raw: String| {
            let trimmed = raw.trim_matches('"').trim().to_owned();
            (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
        };
        let fallout3_dir = ini_get(text, "DualWasteland", "Fallout3Path")
            .and_then(trim_path);
        let fallout_nv_dir = ini_get(text, "DualWasteland", "FalloutNVPath")
            .and_then(trim_path);
        let enabled = ini_get(text, "DualWasteland", "Enabled")
            .as_deref()
            .and_then(parse_ini_bool)
            .unwrap_or(false);
        let active = match ini_get(text, "DualWasteland", "ActiveWasteland")
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "fo3" => Some(GameKind::Fallout3),
            "fnv" => Some(GameKind::FalloutNV),
            _ => None,
        };
        Self {
            enabled,
            active,
            fallout3_dir,
            fallout_nv_dir,
        }
    }

    pub(crate) fn write_to_ini(&self, mut text: String) -> String {
        // [design] Nothing to say that the text does not say already: leave it as it is
        // rather than add a disabled section.
        if !self.enabled && self.active.is_none()
            && ini_get(&text, "DualWasteland", "Enabled").is_none()
            && self == &Self::from_ini(&text)
        {
            return text;
        }
        for (name, value) in [
            (
                "Enabled",
                if self.enabled { "1".into() } else { "0".into() },
            ),
            (
                "ActiveWasteland",
                self.active.map_or("", GameKind::wasteland_slug).to_owned(),
            ),
            (
                "Fallout3Path",
                self.fallout3_dir
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
            ),
            (
                "FalloutNVPath",
                self.fallout_nv_dir
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
            ),
        ] {
            text = ini_set(&text, "DualWasteland", name, &value);
        }
        text
    }
}

impl Config {
    /// Resolve both read-only inputs only after explicit opt-in.
    pub fn resolve_dual_wasteland(
        &self,
        active: Option<&GameInstall>,
    ) -> Result<Option<DualWastelandInstalls>, InstallError> {
        if !self.dual_wasteland.enabled {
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
            None => primary
                .as_ref()
                .filter(|g| g.kind == GameKind::Fallout3)
                .cloned(),
        };
        let fnv_candidate = match &self.dual_wasteland.fallout_nv_dir {
            Some(p) => Some(GameInstall::open(p)?),
            None => primary
                .as_ref()
                .filter(|g| g.kind == GameKind::FalloutNV)
                .cloned(),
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
        let active = self
            .dual_wasteland
            .active
            .or_else(|| primary.map(|game| game.kind))
            .unwrap_or_default();
        Ok(Some(DualWastelandInstalls {
            active,
            fallout3: fo3,
            fallout_nv: fnv,
        }))
    }
}

impl DualWastelandInstalls {
    /// Register both read-only roots when starting the selected session.
    pub fn protect(&self) {
        // Startup may already have registered the primary before the active wasteland was
        // selected; the first registration stays. Both roots are remembered whichever it
        // was, so neither depends on the other's kind.
        crate::GAME_IN_USE.get_or_init(|| self.for_kind(self.active).clone());
        remember_secondary_game(&self.fallout3);
        remember_secondary_game(&self.fallout_nv);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(label: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("fnv-install-dual-{label}-{}", std::process::id()));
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
        std::fs::write(fo3.join("Data").join(GameKind::Fallout3.base_master()), b"TES4").unwrap();
        std::fs::write(fnv.join("Data").join(GameKind::FalloutNV.base_master()), b"TES4").unwrap();

        // Single-game config resolves no dual-wasteland pair.
        let single = Config::from_ini(&format!("[Game]\nPath={}\n", fnv.display()));
        assert!(single.resolve_dual_wasteland(None).unwrap().is_none());

        let base = format!(
            "[Game]\nPath={}\n[DualWasteland]\nFallout3Path={}\nActiveWasteland=fo3\n",
            fnv.display(),
            fo3.display()
        );
        let mut cfg = Config::from_ini(&base);
        assert!(cfg.resolve_dual_wasteland(None).unwrap().is_none());
        cfg.dual_wasteland.enabled = true;
        let parsed = Config::from_ini(&cfg.to_ini(""));
        assert_eq!(cfg.dual_wasteland, parsed.dual_wasteland);
        let pair = parsed.resolve_dual_wasteland(None).unwrap().unwrap();
        assert_eq!(pair.active, GameKind::Fallout3);
        assert_eq!(pair.other(pair.active).kind, GameKind::FalloutNV);
        // Process-wide OnceLock registration is covered in tests/dual_guard_nv_primary.rs
        // so unit tests in --lib do not race with remembered_game_refuses_writes_without_a_game_at_hand.
        assert!(crate::guard_write(&fo3.join("blocked"), Some(&pair.fallout3)).is_err());
        assert!(crate::guard_write(&fnv.join("blocked"), Some(&pair.fallout_nv)).is_err());
        std::fs::remove_dir_all(t).unwrap();
    }
}
