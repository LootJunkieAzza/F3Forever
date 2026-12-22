use super::*;
use fnv_install::GameKind;

impl App {
    pub(super) fn reload_dual_wasteland_state(&mut self) {
        self.dual_installs_cache.take();
        let prev_tab = self.dual_wasteland.active_plugin_tab;
        self.dual_wasteland = crate::dual_wasteland::DualWastelandUiState::from_ini(&self.ini_text);
        self.dual_wasteland.active_plugin_tab = prev_tab;
        self.remember_guarded_games();
    }

    /// Tell the process-wide write guard of every install the settings name, the linked
    /// second game of a paired setup too, so the writes that pass no list of their own (the
    /// home folder's move, the updater, themes, downloads, code-mod installs) are refused
    /// inside each of them (#38). Installs are only ever added.
    pub(super) fn remember_guarded_games(&self) {
        for g in self.guarded_games() {
            fnv_install::remember_secondary_game(&g);
        }
    }

    pub(super) fn dual_installs(&self) -> Option<fnv_install::DualWastelandInstalls> {
        if let Some((text, pair)) = self.dual_installs_cache.borrow().as_ref() {
            if *text == self.ini_text {
                return pair.clone();
            }
        }
        let cfg = Config::from_ini(&self.ini_text);
        // Off (the usual case) needs no install opened.
        let pair = if cfg.dual_wasteland.enabled {
            let primary = self.game();
            cfg.resolve_dual_wasteland(primary.as_ref()).ok().flatten()
        } else {
            None
        };
        *self.dual_installs_cache.borrow_mut() = Some((self.ini_text.clone(), pair.clone()));
        pair
    }

    pub(super) fn dual_active(&self) -> bool {
        self.dual_installs().is_some()
    }

    pub(super) fn guarded_games(&self) -> Vec<GameInstall> {
        let mut games = crate::dual_launch::games_from_ini(&self.ini_text);
        for extra in self.dual_wasteland.configured_installs() {
            if !games
                .iter()
                .any(|g| g.contains(&extra.root) && extra.contains(&g.root))
            {
                games.push(extra);
            }
        }
        games
    }

    pub(super) fn active_plugin_game(&self) -> Option<GameInstall> {
        if let Some(dual) = self.dual_installs() {
            return Some(dual.for_kind(self.dual_wasteland.active_plugin_tab).clone());
        }
        self.game()
    }

    pub(super) fn active_plugin_kind(&self) -> fnv_install::GameKind {
        if self.dual_active() {
            self.dual_wasteland.active_plugin_tab
        } else {
            self.game()
                .map_or(fnv_install::GameKind::Fallout3, |g| g.kind)
        }
    }

    pub(super) fn active_plugins_file(&self, home: &EngineHome) -> PathBuf {
        home.plugins_file_for(self.active_plugin_kind(), self.dual_active())
    }

    pub(super) fn dual_new_game_menu_items(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if !self.dual_active() {
            return;
        }
        if ui.button("New game (Fallout 3)").clicked() {
            self.start(ctx, Start::NewGameIn(fnv_install::GameKind::Fallout3));
            ui.close();
        }
        if ui.button("New game (Fallout: New Vegas)").clicked() {
            self.start(ctx, Start::NewGameIn(fnv_install::GameKind::FalloutNV));
            ui.close();
        }
    }

    pub(super) fn dual_plugin_tabs(&mut self, ui: &mut egui::Ui) {
        if !self.dual_active() {
            return;
        }
        let mut next_tab = None;
        ui.horizontal(|ui| {
            for tab in [GameKind::FalloutNV, GameKind::Fallout3] {
                let selected = self.dual_wasteland.active_plugin_tab == tab;
                if ui
                    .selectable_label(selected, tab.display_name())
                    .clicked()
                    && !selected
                {
                    next_tab = Some(tab);
                }
            }
        });
        if let Some(tab) = next_tab {
            if self.mods_dirty {
                if let Err(e) = self.save_mods() {
                    self.message = Some((e, true));
                    return;
                }
            }
            self.dual_wasteland.active_plugin_tab = tab;
            self.load_mods();
        }
        ui.add_space(4.0);
    }

    pub(super) fn dual_wasteland_section(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("PAIRED GAMES").small().strong().color(theme::p().gold_text));
        card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add_enabled_ui(self.child.is_none(), |ui| {
            let state = &mut self.dual_wasteland;
            ui.checkbox(&mut state.enabled, "Enable paired play");
            for (label, path, target) in [
                (
                    "Fallout 3 folder",
                    &mut state.fallout3_path,
                    PathFor::DualFallout3Folder,
                ),
                (
                    "Fallout: New Vegas folder",
                    &mut state.fallout_nv_path,
                    PathFor::DualFalloutNVFolder,
                ),
            ] {
                ui.horizontal(|ui| {
                    ui.label(label);
                    ui.text_edit_singleline(path);
                    if ui.button("Browse…").clicked() {
                        if cfg!(windows) {
                            if let Some(d) = pick_folder(label) {
                                *path = d.display().to_string();
                            }
                        } else {
                            self.path_box = Some(PathBox::new(label, PathKind::Folder, target));
                        }
                    }
                });
            }
            if ui.button("Detect Steam, Epic and GOG installs").clicked() {
                let (nv, fo) = crate::dual_discovery::detect_dual_wasteland_pair(
                    launch::user_home().as_deref(),
                    cfg!(windows),
                );
                if let Some(p) = nv {
                    state.fallout_nv_path = p.display().to_string();
                }
                if let Some(p) = fo {
                    state.fallout3_path = p.display().to_string();
                }
            }
            ui.horizontal(|ui| {
                ui.label("Active wasteland");
                for kind in [GameKind::Fallout3, GameKind::FalloutNV] {
                    ui.selectable_value(&mut state.active, kind, kind.display_name());
                }
            });
            if ui.button("Save paired settings").clicked() {
                let next = state.clone();
                let result = (|| {
                    if self.mods_dirty {
                        self.save_mods()?;
                    }
                    let home = self.home.as_ref().ok_or("Missing home directory")?;
                    crate::dual_launch::guard_write_all(
                        &home.config_file(),
                        &self.guarded_games(),
                    )?;
                    let cfg = Config::from_ini(&next.apply_to_ini(self.ini_text.clone()));
                    cfg.resolve_dual_wasteland(None)
                        .map_err(|e| e.to_string())?;
                    self.write_ini(|text| next.apply_to_ini(text))
                })();
                let ok = result.is_ok();
                self.after_write(result, Some("Paired settings saved."));
                if ok {
                    self.load_mods();
                }
            }
        });
        });
        ui.add_space(12.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_game_fo3_discovery_activates_its_master() {
        let root = std::env::temp_dir().join(format!("adopt-fo3-{}", std::process::id()));
        let home = EngineHome::new(root.join("home"));
        let mut app = App::initial_state(Some(home.clone()));
        assert_eq!(app.base_master(), "Fallout3.esm");
        assert_eq!(app.dual_wasteland.active, GameKind::Fallout3);
        let game = root.join("game");
        let data = game.join("Data");
        std::fs::create_dir_all(&data).unwrap();
        for name in ["Fallout3.esm", "ExampleOptional.esp"] {
            std::fs::write(data.join(name), b"fixture").unwrap();
        }
        app.ini_text = format!("[Game]\nPath={}\n", game.display());
        app.reload_dual_wasteland_state();
        app.mods = Some(plugins::PluginList::default());
        app.adopt_listed_plugins(&home);
        let list = &app.mods.as_ref().unwrap().entries;
        assert!(list.iter().any(|p| p.name == "Fallout3.esm" && p.active));
        assert!(list.iter().any(|p| p.name == "ExampleOptional.esp" && !p.active));
        let nv = root.join("nv");
        std::fs::create_dir_all(nv.join("Data")).unwrap();
        std::fs::write(nv.join("Data/FalloutNV.esm"), b"fixture").unwrap();
        app.ini_text.push_str(&format!("[DualWasteland]\nEnabled=1\nFalloutNVPath={}\n", nv.display()));
        app.reload_dual_wasteland_state();
        app.dual_wasteland.active_plugin_tab = GameKind::FalloutNV;
        assert!(app.dual_active());
        assert_eq!(app.base_master(), "FalloutNV.esm");
        assert_eq!(app.active_plugin_game().unwrap().root, GameInstall::open(&nv).unwrap().root);
        std::fs::remove_dir_all(root).unwrap();
    }
}
