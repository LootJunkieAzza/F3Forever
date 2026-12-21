//! Launcher-only pairing state. Saving edits just the DualWasteland section.
pub(crate) use crate::dual_launch::guard_write_all as guard_dual_write;
use fnv_install::{ini_set, plugins, write_whole, Config, EngineHome, GameInstall, GameKind};
use std::path::PathBuf;

#[derive(Clone)]
pub(crate) struct DualWastelandUiState {
    pub enabled: bool,
    pub fallout_nv_path: String,
    pub fallout3_path: String,
    pub active: GameKind,
    pub active_plugin_tab: GameKind,
}
impl Default for DualWastelandUiState {
    fn default() -> Self {
        Self::from_ini("")
    }
}
impl DualWastelandUiState {
    pub fn from_ini(s: &str) -> Self {
        let config = Config::from_ini(s);
        let mut pair = config.dual_wasteland;
        let primary = config.game_dir.and_then(|p| GameInstall::open(p).ok());
        if let Some(g) = &primary {
            let path = if g.kind == GameKind::Fallout3 {
                &mut pair.fallout3_dir
            } else {
                &mut pair.fallout_nv_dir
            };
            path.get_or_insert_with(|| g.root.clone());
        }
        let active = pair
            .active
            .or_else(|| primary.map(|g| g.kind))
            .unwrap_or(GameKind::FalloutNV);
        let display = |p: Option<PathBuf>| p.map(|p| p.display().to_string()).unwrap_or_default();
        Self {
            enabled: pair.enabled,
            active,
            active_plugin_tab: active,
            fallout_nv_path: display(pair.fallout_nv_dir),
            fallout3_path: display(pair.fallout3_dir),
        }
    }
    pub fn configured_installs(&self) -> Vec<GameInstall> {
        [&self.fallout_nv_path, &self.fallout3_path]
            .into_iter()
            .filter(|p| !p.trim().is_empty())
            .filter_map(|p| GameInstall::open(PathBuf::from(p.trim())).ok())
            .collect()
    }
    pub fn apply_to_ini(&self, mut text: String) -> String {
        for (key, value) in [
            ("Enabled", if self.enabled { "1" } else { "0" }),
            ("ActiveWasteland", self.active.wasteland_slug()),
            ("Fallout3Path", self.fallout3_path.trim()),
            ("FalloutNVPath", self.fallout_nv_path.trim()),
        ] {
            text = ini_set(&text, "DualWasteland", key, value);
        }
        text
    }
}
pub fn sync_plugin_tab(
    home: &EngineHome,
    install: &GameInstall,
    dual_active: bool,
    guarded_installs: &[GameInstall],
) -> Result<plugins::PluginSync, String> {
    let target = home.plugins_file_for(install.kind, dual_active);
    guard_dual_write(&target, guarded_installs)?;
    plugins::sync_for(home, install, dual_active).map_err(|e| e.to_string())
}

/// Save `list` to the active plugin tab's file without touching `<home>/plugins.txt` when
/// `dual_active` is `true`.
pub fn save_plugin_tab(
    home: &EngineHome,
    kind: GameKind,
    dual_active: bool,
    list: &plugins::PluginList,
    guarded_installs: &[GameInstall],
) -> Result<PathBuf, String> {
    let path = home.plugins_file_for(kind, dual_active);
    guard_dual_write(&path, guarded_installs)?;
    write_whole(&path, list.to_text().as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolved_pair_requires_opt_in_and_preserves_game_path() {
        let root = std::env::temp_dir().join(format!("pair-ui-{}", std::process::id()));
        for kind in [GameKind::Fallout3, GameKind::FalloutNV] {
            let data = root.join(kind.wasteland_slug()).join("Data");
            std::fs::create_dir_all(&data).unwrap();
            std::fs::write(data.join(kind.base_master()), b"synthetic").unwrap();
        }
        let text=format!("[Game]\nPath=sample-primary\n[DualWasteland]\nFallout3Path={}/fo3\nFalloutNVPath={}/fnv\n",root.display(),root.display());
        let mut state = DualWastelandUiState::from_ini(&text);
        assert_eq!(state.configured_installs().len(), 2);
        assert!(!state.enabled);
        state.enabled = true;
        state.active = GameKind::Fallout3;
        let next = Config::from_ini(&state.apply_to_ini(text));
        assert_eq!(next.game_dir, Some(PathBuf::from("sample-primary")));
        assert_eq!(
            next.resolve_dual_wasteland(None).unwrap().unwrap().active,
            GameKind::Fallout3
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    /// `add_new_for` (what `App::adopt_listed_plugins` calls for the tab's game) turns on
    /// the game's own master and leaves an optional plugin off.
    fn add_new_for_turns_on_the_games_master_only() {
        let kind = GameKind::Fallout3;
        let mut list = plugins::PluginList::default();
        list.add_new_for(
            kind,
            &[kind.base_master().into(), "ExampleOptional.esp".into()],
        );
        assert!(list.entries[0].active);
        assert!(!list.entries[1].active);
    }
}

#[test]
fn paired_tabs_leave_single_game_list_alone() {
    let root = std::env::temp_dir().join(format!("sample-tabs-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let home = EngineHome::new(root.clone());
    std::fs::write(home.plugins_file(), "sample").unwrap();
    for kind in [GameKind::FalloutNV, GameKind::Fallout3] {
        let list = plugins::PluginList::parse(&format!("sample-{}.esp\n", kind.wasteland_slug()));
        let path = save_plugin_tab(&home, kind, true, &list, &[]).unwrap();
        assert_eq!(
            path,
            root.join(format!("plugins-{}.txt", kind.wasteland_slug()))
        );
        assert_eq!(std::fs::read_to_string(path).unwrap(), list.to_text());
    }
    assert_eq!(
        std::fs::read_to_string(home.plugins_file()).unwrap(),
        "sample"
    );
    std::fs::remove_dir_all(root).unwrap();
}
