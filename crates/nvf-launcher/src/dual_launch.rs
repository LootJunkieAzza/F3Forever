//! Native TTW dual-wasteland launch guards and install helpers
//! (`docs/design/native-ttw.md`) [design].
//!
//! Kept in a dedicated module so `launch.rs` stays minimal for periodic upstream merges.

use std::path::Path;

/// Primary and any linked Native TTW dual-wasteland installs configured in `F3Forever.ini`.
pub fn games_from_ini(text: &str) -> Vec<fnv_install::GameInstall> {
    let cfg = fnv_install::Config::from_ini(text);
    let mut games: Vec<fnv_install::GameInstall> = Vec::new();
    let push_unique = |list: &mut Vec<fnv_install::GameInstall>, install: fnv_install::GameInstall| {
        if !list.iter().any(|g| g.contains(&install.root) && install.contains(&g.root)) {
            list.push(install);
        }
    };
    if let Some(g) = cfg.game_dir.as_ref().and_then(|p| fnv_install::GameInstall::open(p).ok()) {
        push_unique(&mut games, g);
    }
    let primary = games.first().cloned();
    if let Ok(Some(dual)) = cfg.resolve_dual_wasteland(primary.as_ref()) {
        push_unique(&mut games, dual.fallout3);
        push_unique(&mut games, dual.fallout_nv);
    }
    games
}

/// Guard writes against every configured original game install (primary and linked secondary).
pub(crate) fn guard_write_all(path: &Path, games: &[fnv_install::GameInstall]) -> Result<(), String> {
    if games.is_empty() {
        return fnv_install::guard_write(path, None).map_err(|e| e.to_string());
    }
    for game in games {
        fnv_install::guard_write(path, Some(game)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Whether `program` is inside any of the configured game folders, so [`crate::launch::find_game_avoiding`]
/// passes over original game executables in both Fallout: New Vegas and Fallout 3 installs.
pub fn in_any_game_folder(program: &Path, games: &[fnv_install::GameInstall]) -> bool {
    games.iter().any(|g| g.contains(program))
}
