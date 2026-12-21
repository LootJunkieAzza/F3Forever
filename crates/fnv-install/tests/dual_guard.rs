//! Separate test process because the install guards are process-wide OnceLocks.
use fnv_install::{DualWastelandInstalls, GameInstall, GameKind, guard_write, remember_game};

#[test]
fn fallout3_primary_with_new_vegas_active_protects_both_roots() {
    let root = std::env::temp_dir().join(format!("dual-guard-{}", std::process::id()));
    let install = |kind: GameKind| {
        let path = root.join(kind.wasteland_slug());
        std::fs::create_dir_all(path.join("Data")).unwrap();
        std::fs::write(path.join("Data").join(kind.base_master()), b"TES4").unwrap();
        GameInstall::open(&path).unwrap()
    };
    let pair = DualWastelandInstalls {
        active: GameKind::FalloutNV,
        fallout3: install(GameKind::Fallout3),
        fallout_nv: install(GameKind::FalloutNV),
    };
    remember_game(&pair.fallout3);
    pair.protect();
    for game in [&pair.fallout3, &pair.fallout_nv] {
        assert!(guard_write(&game.root.join("blocked"), None).is_err());
    }
    std::fs::remove_dir_all(root).unwrap();
}
