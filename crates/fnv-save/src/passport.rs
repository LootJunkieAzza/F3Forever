//! [design] Portable character data. A Code Mod resolves opaque keys to local
//! records. No source FormID is interpreted as a destination record.
use crate::{check_name, PluginRemap};
use fnv_install::{EngineHome, GameKind};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

pub const CROSS_GAME_FORM_BASE: u32 = 0xFE7D_0000;
pub const CROSS_GAME_FORM_END: u32 = 0xFE7D_F000;

pub fn is_cross_game_form(id: u32) -> bool {
    (CROSS_GAME_FORM_BASE..CROSS_GAME_FORM_END).contains(&id)
}

/// [design] Per-session remapping, never a process-global exception to missing plugins.
impl PluginRemap {
    pub fn for_dual_wasteland(mut self) -> Self {
        self.dual_wasteland = true;
        self
    }

    pub fn is_gone(&self, id: u32) -> bool {
        crate::is_gone(id) && !(self.dual_wasteland && is_cross_game_form(id))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortableItem {
    pub origin: GameKind,
    pub key: String,
    pub count: u32,
    pub condition: Option<f32>,
    pub equipped: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PortableCompanion {
    pub origin: GameKind,
    pub key: String,
    pub waiting: bool,
    pub aggressive: Option<bool>,
    pub items: Vec<PortableItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterPassport {
    pub origin: GameKind,
    pub special: [i32; 7],
    pub skills: BTreeMap<u16, f64>,
    pub level: i32,
    pub xp: f64,
    pub items: Vec<PortableItem>,
    pub companions: Vec<PortableCompanion>,
}

impl CharacterPassport {
    pub fn validate(&self) -> Result<(), String> {
        if self.level < 1
            || self.level > i32::from(u16::MAX)
            || !self.xp.is_finite()
            || self.xp < 0.0
            // Base S.P.E.C.I.A.L. is 1-10 in both games; skill points spent on one skill
            // can never pass the skill's cap of 100. An edited file outside these is refused
            // rather than shifting the player's sheet by whatever it says.
            || self.special.iter().any(|v| !(1..=10).contains(v))
            || self.skills.values().any(|v| !v.is_finite() || !(0.0..=100.0).contains(v))
            || self.companions.iter().any(|c| c.key.trim().is_empty())
            || self
                .items
                .iter()
                .chain(self.companions.iter().flat_map(|c| &c.items))
                .any(|i| {
                    i.key.trim().is_empty()
                        || i.count == 0
                        || i.condition.is_some_and(|v| !(0.0..=1.0).contains(&v))
                })
        {
            return Err("invalid passport data".into());
        }
        Ok(())
    }

    pub fn path(home: &EngineHome, id: &str) -> Result<PathBuf, String> {
        paired_path(home, id, "passport.json")
    }

    pub fn write(&self, home: &EngineHome, id: &str) -> Result<(), String> {
        self.validate()?;
        let path = Self::path(home, id)?;
        fnv_install::guard_write(&path, None).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        if path.with_extension("json.tmp").is_symlink() {
            return Err("linked passport temporary file".into());
        }
        fnv_install::write_whole(&path, &bytes).map_err(|e| e.to_string())
    }

    pub fn read(home: &EngineHome, id: &str) -> Result<Self, String> {
        let bytes = std::fs::read(Self::path(home, id)?).map_err(|e| e.to_string())?;
        let passport: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        passport.validate()?;
        Ok(passport)
    }
}

/// Reject links in the home, saves, dual, playthrough, file and staging path.
/// The leaf comes only from this module, never from a guest.
fn paired_path(home: &EngineHome, id: &str, leaf: &str) -> Result<PathBuf, String> {
    let id = check_name(id).map_err(|e| e.to_string())?;
    let path = home.dual_saves().join(id).join(leaf);
    let tmp = path.with_extension("json.tmp");
    for part in path.ancestors().chain(std::iter::once(tmp.as_path())) {
        if part.as_os_str().is_empty() {
            continue;
        }
        match std::fs::symlink_metadata(part) {
            Ok(m) if m.is_symlink() => return Err("linked paired save path".into()),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
    }
    Ok(path)
}

/// The most keys one Code Mod keeps in the shared stash [design]: a whole listing
/// (`stash_open`, keys of up to 64 characters with their counts) then stays inside the
/// 8 KiB interop payload limit, so a mod can always read its stash back.
pub const MAX_STASH_KEYS: usize = 100;

/// [design] Per-Code-Mod portable counts. Only an absent file starts empty.
/// The game thread serializes edits. A malformed existing file is never replaced.
#[derive(Default, Serialize, Deserialize)]
pub struct SharedStash(BTreeMap<String, BTreeMap<String, u32>>);

impl SharedStash {
    pub fn open(home: &EngineHome, id: &str) -> Result<Self, String> {
        let path = paired_path(home, id, "stash.json")?;
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn entries(&self, owner: &str) -> impl Iterator<Item = (&String, &u32)> {
        self.0.get(owner).into_iter().flatten()
    }

    pub fn count(&self, owner: &str, key: &str) -> u32 {
        self.0
            .get(owner)
            .and_then(|m| m.get(key))
            .copied()
            .unwrap_or(0)
    }

    pub fn set(
        home: &EngineHome,
        id: &str,
        owner: &str,
        key: &str,
        count: u32,
    ) -> Result<(), String> {
        check_name(key).map_err(|e| e.to_string())?;
        let mut stash = Self::open(home, id)?;
        let entries = stash.0.entry(owner.into()).or_default();
        if count == 0 {
            entries.remove(key);
        } else if !entries.contains_key(key) && entries.len() >= MAX_STASH_KEYS {
            return Err(format!("the shared stash holds {MAX_STASH_KEYS} kinds of item for this mod already"));
        } else {
            entries.insert(key.into(), count);
        }
        let path = paired_path(home, id, "stash.json")?;
        fnv_install::guard_write(&path, None).map_err(|e| e.to_string())?;
        fnv_install::guard_write(&path.with_extension("json.tmp"), None)
            .map_err(|e| e.to_string())?;
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec(&stash).map_err(|e| e.to_string())?;
        fnv_install::write_whole(&path, &bytes).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod stash_tests {
    use super::*;

    #[test]
    fn corrupt_stash_survives_a_failed_update() {
        let home = EngineHome::new(
            std::env::temp_dir().join(format!("sample-stash-{}", std::process::id())),
        );
        assert!(SharedStash::open(&home, "../other").is_err());
        SharedStash::set(&home, "sample", "demo", "parcel", 17).unwrap();
        let stash = SharedStash::open(&home, "sample").unwrap();
        assert_eq!(stash.count("demo", "parcel"), 17);
        assert_eq!(stash.count("other", "parcel"), 0);
        let path = home.dual_saves().join("sample/stash.json");
        std::fs::write(&path, b"{damaged").unwrap();
        assert!(SharedStash::set(&home, "sample", "demo", "parcel", 9).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"{damaged");
        std::fs::remove_file(&path).unwrap();
        for n in 0..MAX_STASH_KEYS {
            SharedStash::set(&home, "sample", "demo", &format!("parcel-{n}"), 1).unwrap();
        }
        assert!(SharedStash::set(&home, "sample", "demo", "one-more", 1).is_err());
        SharedStash::set(&home, "sample", "demo", "parcel-0", 4).unwrap();
        SharedStash::set(&home, "sample", "other", "parcel", 1).unwrap();
        std::fs::remove_dir_all(home.root).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_game_remap_keeps_missing_plugin_semantics() {
        for kind in [GameKind::FalloutNV, GameKind::Fallout3] {
            let plugins = [crate::PluginEntry {
                name: kind.base_master().into(),
                size: 73,
            }];
            let single = PluginRemap::new(&plugins, &plugins);
            let dual = single.clone().for_dual_wasteland();
            for id in [CROSS_GAME_FORM_BASE, CROSS_GAME_FORM_END - 1] {
                assert!(crate::is_gone(id) && single.is_gone(id));
                assert_eq!(single.map(id), None);
                assert!(!dual.is_gone(id));
                assert_eq!(dual.map(id), Some(id));
            }
            for id in [CROSS_GAME_FORM_BASE - 1, CROSS_GAME_FORM_END, 8181] {
                assert_eq!(single.map(id), dual.map(id));
            }
        }
    }

    #[test]
    fn passport_round_trip_and_path_isolation() {
        let home = EngineHome::new(
            std::env::temp_dir().join(format!("sample-passport-{}", std::process::id())),
        );
        let origin = GameKind::Fallout3;
        let item = PortableItem {
            origin,
            key: "sample-widget".into(),
            count: 13,
            condition: Some(0.37),
            equipped: false,
        };
        let companion = PortableCompanion {
            origin,
            key: "sample-helper".into(),
            waiting: true,
            aggressive: None,
            items: vec![item.clone()],
        };
        let mut p = CharacterPassport {
            origin,
            special: [3, 6, 2, 8, 3, 4, 7],
            skills: BTreeMap::from([(17, 12.25)]),
            level: 7,
            xp: 83.5,
            items: vec![item],
            companions: vec![companion],
        };
        assert!(p.write(&home, "../escape").is_err());
        p.write(&home, "case-1").unwrap();
        assert!(home.dual_saves().join("case-1/passport.json").is_file());
        assert_eq!(CharacterPassport::read(&home, "case-1").unwrap(), p);
        p.xp = f64::NAN;
        assert!(p.write(&home, "case-1").is_err());
        p.xp = 83.5;
        for special in [[0, 6, 2, 8, 3, 4, 7], [3, 6, 2, 8, 3, 4, 11], [3, -1, 2, 8, 3, 4, 7]] {
            assert!(CharacterPassport { special, ..p.clone() }.validate().is_err(), "{special:?}");
        }
        for points in [-0.5, 100.5] {
            assert!(CharacterPassport { skills: BTreeMap::from([(17, points)]), ..p.clone() }.validate().is_err(), "{points}");
        }
        assert!(p.validate().is_ok());
        std::fs::remove_dir_all(home.root).unwrap();
    }
}
