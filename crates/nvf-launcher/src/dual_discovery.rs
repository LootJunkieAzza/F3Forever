//! Read-only installation discovery on explicit request.
use std::path::{Path, PathBuf};
/// New Vegas's folder inside a Steam library [hypothesis: the folder name Steam gives the
/// game]. Fallout 3's are `launch::STEAM_GAMES`.
const STEAM_FNV_GAME: &str = "Fallout New Vegas";

/// [hypothesis] Extra Steam roots use the path key in the VDF.
/// Parse extra Steam library roots from `steamapps/libraryfolders.vdf` text.
pub fn parse_steam_library_folders(vdf: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for line in vdf.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("\"path\"") else {
            continue;
        };
        let path = rest.trim().trim_matches('"').replace(r"\\", r"\");
        if !path.is_empty() {
            let pb = PathBuf::from(path);
            if !out.contains(&pb) {
                out.push(pb);
            }
        }
    }
    out
}

/// [hypothesis] Store-specific spelling and nesting of the four install keys.
/// Extract install locations from Epic/Heroic/GOG JSON manifests (read-only).
fn install_paths_in_json(text: &str) -> Vec<PathBuf> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    fn walk(value: &serde_json::Value, out: &mut Vec<PathBuf>) {
        match value {
            serde_json::Value::Object(map) => {
                for key in [
                    "install_path",
                    "installPath",
                    "install_dir",
                    "InstallLocation",
                ] {
                    if let Some(serde_json::Value::String(path)) = map.get(key) {
                        if !path.is_empty() {
                            out.push(PathBuf::from(path));
                        }
                    }
                }
                for child in map.values() {
                    walk(child, out);
                }
            }
            serde_json::Value::Array(items) => {
                for child in items {
                    walk(child, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&value, &mut out);
    out
}

fn push_unique_path(out: &mut Vec<PathBuf>, path: PathBuf) {
    if !out.iter().any(|p| p == &path) {
        out.push(path);
    }
}

/// Collect candidate game directories from default Steam/GOG/Epic/Heroic paths plus
/// `libraryfolders.vdf` and store manifests (read-only). The stores' default folders and
/// manifest locations below (Steam's libraries, Epic's `Manifests\*.item`, the
/// legendary, Heroic and minigalaxy JSON files) are where those programs are commonly
/// found [hypothesis: not checked against each store's documentation]; a candidate is only
/// offered when it opens as a game install.
pub fn discover_game_candidates(home: Option<&Path>, windows: bool) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    // [hypothesis] Default Steam roots, library layout and game folder names.
    let mut steam_roots = Vec::new();
    if windows {
        for key in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(dir) = std::env::var_os(key) {
                push_unique_path(&mut steam_roots, PathBuf::from(dir).join("Steam"));
            }
        }
    } else if let Some(home) = home {
        for rel in [
            ".local/share/Steam",
            ".steam/steam",
            ".var/app/com.valvesoftware.Steam/data/Steam",
        ] {
            push_unique_path(&mut steam_roots, home.join(rel));
        }
    }
    let mut libs = steam_roots.clone();
    for root in &steam_roots {
        if let Ok(text) = std::fs::read_to_string(root.join("steamapps").join("libraryfolders.vdf"))
        {
            for lib in parse_steam_library_folders(&text) {
                push_unique_path(&mut libs, lib);
            }
        }
    }
    for lib in libs {
        let common = lib.join("steamapps").join("common");
        push_unique_path(&mut candidates, common.join(STEAM_FNV_GAME));
        for game in crate::launch::STEAM_GAMES {
            push_unique_path(&mut candidates, common.join(game));
        }
    }
    for p in crate::launch::usual_game_folders(home, windows) {
        push_unique_path(&mut candidates, p);
    }

    if windows {
        // [hypothesis] Epic launcher .item manifests and GOG Games directory.
        if let Some(program_data) = std::env::var_os("ProgramData").filter(|s| !s.is_empty()) {
            let manifests = PathBuf::from(program_data)
                .join("Epic")
                .join("EpicGamesLauncher")
                .join("Data")
                .join("Manifests");
            if let Ok(rd) = std::fs::read_dir(manifests) {
                for entry in rd.flatten() {
                    let path = entry.path();
                    if path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("item"))
                    {
                        if let Ok(text) = std::fs::read_to_string(&path) {
                            for dir in install_paths_in_json(&text) {
                                push_unique_path(&mut candidates, dir);
                            }
                        }
                    }
                }
            }
        }
        if let Ok(Some(rd)) = std::env::var_os("SystemRoot")
            .and_then(|dir| PathBuf::from(dir).parent().map(Path::to_owned))
            .map(|root| std::fs::read_dir(root.join("GOG Games")))
            .transpose()
        {
            for entry in rd.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    push_unique_path(&mut candidates, path);
                }
            }
        }
    } else if let Some(home) = home {
        // [hypothesis] Heroic, Legendary and Minigalaxy manifest locations.
        for rel in [
            ".config/legendary/installed.json",
            ".config/heroic/legendaryConfig/legendary/installed.json",
            ".var/app/com.heroicgameslauncher.hgl/config/heroic/legendaryConfig/legendary/installed.json",
            ".config/heroic/gog_store/installed.json",
            ".var/app/com.heroicgameslauncher.hgl/config/heroic/gog_store/installed.json",
            ".config/minigalaxy/config.json",
        ] {
            if let Ok(text) = std::fs::read_to_string(home.join(rel)) {
                for dir in install_paths_in_json(&text) {
                    push_unique_path(&mut candidates, dir);
                }
            }
        }
        for rel in ["Games", "Games/Heroic", "GOG Games"] {
            let root = home.join(rel);
            if let Ok(rd) = std::fs::read_dir(root) {
                for entry in rd.flatten() {
                    let child = entry.path();
                    if child.is_dir() {
                        push_unique_path(&mut candidates, child);
                    }
                }
            }
        }
    }
    candidates
}

/// Pick the first valid `(FalloutNV, Fallout3)` pair independently from `candidates`.
pub fn detect_dual_wasteland_pair_from(
    candidates: &[PathBuf],
    kind_of: impl Fn(&Path) -> Option<fnv_install::GameKind>,
) -> (Option<PathBuf>, Option<PathBuf>) {
    let mut fnv = None;
    let mut fo3 = None;
    for path in candidates {
        if fnv.is_some() && fo3.is_some() {
            break;
        }
        match kind_of(path) {
            Some(fnv_install::GameKind::FalloutNV) if fnv.is_none() => fnv = Some(path.clone()),
            Some(fnv_install::GameKind::Fallout3) if fo3.is_none() => fo3 = Some(path.clone()),
            _ => {}
        }
    }
    (fnv, fo3)
}

/// Detect `(FalloutNV, Fallout3)` install roots independently across Steam, GOG, Epic,
/// and Heroic library paths.
pub fn detect_dual_wasteland_pair(
    home: Option<&Path>,
    windows: bool,
) -> (Option<PathBuf>, Option<PathBuf>) {
    let candidates = discover_game_candidates(home, windows);
    detect_dual_wasteland_pair_from(&candidates, |p| {
        fnv_install::GameInstall::open(p).ok().map(|g| g.kind)
    })
}

#[test]
fn store_candidates_are_independent() {
    use fnv_install::GameKind;
    let mut roots = parse_steam_library_folders(r#""path" "sample-west""#);
    roots.extend(install_paths_in_json(
        r#"[{"InstallLocation":"sample-east"},{"install_path":"sample-extra"}]"#,
    ));
    assert_eq!(roots.len(), 3);
    let pair = detect_dual_wasteland_pair_from(&roots, |p| {
        if p == Path::new("sample-west") {
            Some(GameKind::FalloutNV)
        } else {
            Some(GameKind::Fallout3)
        }
    });
    assert_eq!(
        pair,
        (Some("sample-west".into()), Some("sample-east".into()))
    );
}
