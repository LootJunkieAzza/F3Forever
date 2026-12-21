//! Files the game's own data names and does not ship (#2757).
//!
//! FalloutNV.esm's records name sound and music files no base archive has: `UIVATSLoop`'s
//! `ui_vats_sfx_lpm.wav`, `AMBLimestoneLP`'s `amb_limestone_lp.wav`, the wood stairs'
//! footsteps, music types whose folders are Fallout 3's (`music\dungeon\`, `explore\`,
//! `public\`) [observed: player reports of build 0.7.0, 4 to 35 of 80 installs each,
//! checked against the owner's install; issue #2757]. Nothing is wrong with the player's
//! install, so such a file is said at debug level, not as a warning that fills every
//! session's report. A mod's record that names a missing file still warns: there the
//! file is missing from the mod. The same rule as the sky's cloud texture (#2408) and
//! the reports' model files (#3045).
//!
//! Whose record it is: the plugin of the form's winning record, so a mod that overrides
//! a sound of the game's answers for the file it names.

use fnv_esm::LoadOrder;
use fnv_install::GameKind;
use std::sync::OnceLock;

/// The base game's plugin and its add-ons' [documented: the file names of the game's
/// Data folder, as the examples' `MASTERS` lists have them].
pub const GAME_PLUGINS: [&str; 10] = [
    "FalloutNV.esm",
    "DeadMoney.esm",
    "HonestHearts.esm",
    "OldWorldBlues.esm",
    "LonesomeRoad.esm",
    "GunRunnersArsenal.esm",
    "ClassicPack.esm",
    "MercenaryPack.esm",
    "TribalPack.esm",
    "CaravanPack.esm",
];

/// Fallout 3's base plugin and its official add-ons.
pub const FO3_GAME_PLUGINS: [&str; 6] = fnv_vfs::FO3_DEFAULT_PLUGINS;

/// Which base game a plugin name list belongs to (`Fallout3.esm` at index 0 selects
/// [`GameKind::Fallout3`]; everything else, including TTW, selects [`GameKind::FalloutNV`]).
pub fn game_kind_of_plugins<S: AsRef<str>>(plugins: &[S]) -> GameKind {
    if plugins.first().is_some_and(|p| p.as_ref().eq_ignore_ascii_case(GameKind::Fallout3.base_master())) {
        GameKind::Fallout3
    } else {
        GameKind::FalloutNV
    }
}

/// Which base game a load order belongs to.
pub fn game_kind_of_order(lo: &LoadOrder) -> GameKind {
    if lo.plugins.first().is_some_and(|p| p.name.eq_ignore_ascii_case(GameKind::Fallout3.base_master())) {
        GameKind::Fallout3
    } else {
        GameKind::FalloutNV
    }
}

/// Whether `lo` is native Fallout 3 (`Fallout3.esm` at index 0).
pub fn is_fallout3_order(lo: &LoadOrder) -> bool {
    game_kind_of_order(lo) == GameKind::Fallout3
}

/// The official plugins for `kind`.
pub fn game_plugins_for(kind: GameKind) -> &'static [&'static str] {
    match kind {
        GameKind::FalloutNV => &GAME_PLUGINS,
        GameKind::Fallout3 => &FO3_GAME_PLUGINS,
    }
}

/// Whether a plugin is one of `kind`'s own official plugins, by file name whatever its case.
pub fn is_game_plugin_for(kind: GameKind, plugin: &str) -> bool {
    game_plugins_for(kind).iter().any(|g| g.eq_ignore_ascii_case(plugin))
}

/// Whether a plugin is one of Fallout: New Vegas's own, by file name whatever its case.
pub fn is_game_plugin(plugin: &str) -> bool {
    is_game_plugin_for(GameKind::FalloutNV, plugin)
}

/// The run's load order, told once by the play plugin.
static LOAD_ORDER: OnceLock<&'static LoadOrder<'static>> = OnceLock::new();

pub fn note_load_order(lo: &'static LoadOrder<'static>) {
    let _ = LOAD_ORDER.set(lo);
}

/// Whether form `form`'s winning record is in one of the game's own plugins. False
/// without a load order (a test) and for a form no plugin has (one made in the run).
pub fn games_own(form: u32) -> bool {
    LOAD_ORDER.get().is_some_and(|lo| winner_is_games(lo, form))
}

fn winner_is_games(lo: &LoadOrder, form: u32) -> bool {
    let kind = game_kind_of_order(lo);
    lo.index.get(&form).and_then(|defs| defs.last()).and_then(|d| lo.plugins.get(d.plugin as usize)).is_some_and(|p| is_game_plugin_for(kind, &p.name))
}

/// Say that a file a record names is not there: at debug level when the record is the
/// game's own (`own`), as a warning otherwise.
pub fn say_missing(own: bool, line: &str) {
    if own {
        bevy::log::debug!("{line} (named by the game's own data and not shipped: no fault)");
    } else {
        bevy::log::warn!("{line}");
    }
}

/// Whether the active load order uses native Fallout 3 layouts.
pub fn is_fallout3() -> bool {
    active_kind() == GameKind::Fallout3
}

/// Questline catalog for the loaded session, including NV-compatible TTW.
pub fn active_kind() -> GameKind {
    LOAD_ORDER.get().map_or(GameKind::FalloutNV, |lo| game_kind_of_order(lo))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_own_plugins_by_name() {
        for name in ["FalloutNV.esm", "falloutnv.ESM", "CaravanPack.esm", "DeadMoney.esm"] {
            assert!(is_game_plugin(name), "{name}");
        }
        for name in ["", "TaleOfTwoWastelands.esm", "FalloutNV.esm.bak", "MyMod.esp"] {
            assert!(!is_game_plugin(name), "{name}");
        }
        // Without a load order nothing is excused: a warning stays a warning.
        if LOAD_ORDER.get().is_none() {
            assert!(!games_own(0x0001_0000));
        }
        assert_eq!(game_kind_of_plugins(&["Fallout3.esm", "Anchorage.esm"]), GameKind::Fallout3);
        assert_eq!(game_kind_of_plugins(&["FalloutNV.esm", "Fallout3.esm"]), GameKind::FalloutNV);
        assert!(is_game_plugin_for(GameKind::Fallout3, "BrokenSteel.esm"));
        assert!(!is_game_plugin_for(GameKind::Fallout3, "DeadMoney.esm"));
        assert!(!is_game_plugin_for(GameKind::FalloutNV, "BrokenSteel.esm"));
    }
}
