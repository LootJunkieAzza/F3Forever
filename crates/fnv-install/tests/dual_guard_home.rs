//! Separate test process because the install guards are process-wide.
//! #38: an install remembered beside the first one (a paired setup's second game) is
//! refused as a new home and as a place to write, with no install passed by the caller.
use fnv_install::home_location::check_new_home;
use fnv_install::{guard_write, protected_folders, remember_secondary_game, GameInstall, GameKind};

#[test]
fn a_remembered_second_install_is_refused_as_home_and_for_writes() {
    let root = std::env::temp_dir().join(format!("dual-guard-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let install = |name: &str, kind: GameKind| {
        let path = root.join(name);
        std::fs::create_dir_all(path.join("Data")).unwrap();
        std::fs::write(path.join("Data").join(kind.base_master()), b"TES4").unwrap();
        GameInstall::open(&path).unwrap()
    };
    let first = install("first", GameKind::Fallout3);
    let second = install("second", GameKind::FalloutNV);
    let current = root.join("home");
    std::fs::create_dir_all(&current).unwrap();

    // Not yet known: only the install the caller passes is refused.
    assert!(check_new_home(&second.root.join("F3Forever"), &current, Some(&first)).is_empty());

    remember_secondary_game(&second);
    for new in [second.root.join("F3Forever"), second.root.clone(), root.clone()] {
        assert!(!check_new_home(&new, &current, Some(&first)).is_empty(), "{} was allowed", new.display());
    }
    assert!(!check_new_home(&second.root.join("F3Forever"), &current, None).is_empty());
    assert!(check_new_home(&root.join("elsewhere"), &current, Some(&first)).is_empty());
    assert!(guard_write(&second.root.join("blocked"), None).is_err());

    // A later install is added beside it (the settings changed); nothing is forgotten,
    // and the same install is not listed twice.
    let third = install("third", GameKind::FalloutNV);
    remember_secondary_game(&third);
    remember_secondary_game(&second);
    for game in [&second, &third] {
        assert!(guard_write(&game.root.join("blocked"), None).is_err());
        assert_eq!(protected_folders().iter().filter(|p| **p == game.root).count(), 1);
    }
    std::fs::remove_dir_all(root).unwrap();
}
