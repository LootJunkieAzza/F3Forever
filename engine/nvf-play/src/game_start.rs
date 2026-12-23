//! What a new game starts with, kept in `[General]` of the home's `F3Forever.ini` under
//! the original's own key names, so a mod's INI lines can be copied in as they are (Tale
//! of Two Wastelands asks for `SCharGenQuest=001FFFF8` and an empty `SIntroMovie=`):
//!
//! - `sCharGenQuest=<FormID or Editor ID>`: the quest New Game starts
//!   (`crate::script::Runtime::start_opening`, `fnv_game::game::Game::start_chargen_quest`).
//!   Without the key, VCG00, as the original's defaults have it (`SCharGenQuest=00102037`
//!   [documented: Fallout_default.ini]). A FormID is the load-order one, eight hex digits
//!   with or without `0x` (a quest a mod adds into FalloutNV.esm's FormIDs, as TTW's
//!   `TTWStart` is, keeps its `00` [observed: TaleOfTwoWastelands.esm]). One that names no
//!   quest of the load order (TTW's lines left in after TTW is turned off) starts VCG00
//!   instead, with a warning in the log and a corner message naming the setting (#3229)
//!   [design: never a silent empty start].
//! - `sIntroMovie=<file>`: the film New Game plays before the opening (`crate::intro`), a
//!   loose file under `Data\Video`; empty: none. Without the key, `FNVIntro.bik` [owner,
//!   2026-10-15], not the original's default `Fallout INTRO Vsk.bik` (Fallout 3's film,
//!   which New Vegas does not ship [documented: Fallout_default.ini; observed: the owner's
//!   `Data\Video`, 2026-10-18]; TTW brings it). The opening's own call for `FNVIntro.bik`
//!   (VCG00 stage 0, a PlayBink) is a script's film and still plays when this names
//!   another film or none, as in the original [hypothesis].
//!
//! Both are read once as the game starts: a change counts from the next start. The
//! player's first place does not follow the quest: a new game starts at the opening's
//! marker in Doc Mitchell's house (`crate::script::new_game_start`) and a start quest
//! moves the player itself (TTW's MenuMode block moves the player to its own marker
//! [observed: TaleOfTwoWastelands.esm, SCPT 0x0C010FAD]). Unattended runs (test aids)
//! read the INI only under their own `F3FOREVER_HOME`, as `crate::settings` does.
//!
//! Log: `game start: sCharGenQuest=… sIntroMovie=… (<where from>)`.

use crate::settings::SettingsFile;
use bevy::prelude::*;
use fnv_game::game::Game;
use fnv_install::{ini_get, GameKind};
use fnv_sim::FormId;

/// The INI section, the original's.
pub const SECTION: &str = "General";
pub const CHARGEN_KEY: &str = "sCharGenQuest";
pub const INTRO_KEY: &str = "sIntroMovie";
/// The quest New Game starts without `sCharGenQuest` (the original's default names it by
/// FormID, `00102037`).
pub const DEFAULT_CHARGEN_QUEST: &str = "VCG00";
/// Test aid: `key=value` lines of `[General]`, `;`-separated, read in place of the INI's
/// in an unattended run (`sCharGenQuest=001FFFF8;sIntroMovie=`).
pub const TEST_AID_ENV: &str = "NVF_PLAY_TEST_GAME_START";
/// The intro film without `sIntroMovie` [owner, 2026-10-15].
pub const DEFAULT_INTRO: &str = "video\\fnvintro.bik";
/// The intro film for native Fallout 3 without `sIntroMovie` [observed: Fallout 3 GOTY
/// Fallout_default.ini, as the contributor states; edition and date not recorded; New
/// Vegas's own `Fallout_default.ini` names the same file, documented, module notes].
pub const FO3_DEFAULT_INTRO: &str = "video\\fallout intro vsk.bik";

/// The start quest for `kind` when `F3Forever.ini` names none. New Vegas: VCG00. Fallout
/// 3: the one the install's own `Fallout_default.ini` names, read as the game starts
/// ([`install_chargen_quest`]); the code holds no FormID or name for it [design, #50: the
/// project had two names for the quest and no record read behind either]. `None`: that
/// file is not there or names no quest.
pub fn default_chargen_quest_for(kind: GameKind) -> Option<String> {
    match kind {
        GameKind::FalloutNV => Some(DEFAULT_CHARGEN_QUEST.into()),
        GameKind::Fallout3 => install_chargen_quest(),
    }
}

/// `[General] sCharGenQuest` of a `Fallout_default.ini`'s text, when it names a quest.
pub fn chargen_quest_of(default_ini: &str) -> Option<String> {
    ini_get(default_ini, SECTION, CHARGEN_KEY).map(|v| unquote(&v).trim().to_string()).filter(|v| !v.is_empty())
}

/// The start quest the install's own `Fallout_default.ini` names (the file beside the
/// Data folder this run reads, opened read-only).
pub fn install_chargen_quest() -> Option<String> {
    let data = fnv_game::mod_files::data_dir()?;
    let path = fnv_install::child_ci(data.parent()?, "Fallout_default.ini")?;
    chargen_quest_of(&String::from_utf8_lossy(&std::fs::read(path).ok()?))
}

/// What the log and the warnings say when Fallout 3 has no start quest to fall back on.
pub const NO_INSTALL_QUEST: &str = "F3Forever.ini has no sCharGenQuest and the install's Fallout_default.ini \
    was not found or names none; set sCharGenQuest in F3Forever.ini's [General]";

/// The default intro movie for `kind`.
pub fn default_intro_for(kind: GameKind) -> &'static str {
    match kind {
        GameKind::FalloutNV => DEFAULT_INTRO,
        GameKind::Fallout3 => FO3_DEFAULT_INTRO,
    }
}

/// What a new game starts with (module notes).
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct GameStart {
    /// `sCharGenQuest` as written (a FormID or an Editor ID). Empty (native Fallout 3
    /// without the key): the install's own default, looked up when New Game starts
    /// ([`default_chargen_quest_for`]).
    pub chargen_quest: String,
    /// The intro film's path in the data (`video\…`, lower case); `None`: no film.
    pub intro: Option<String>,
}

impl Default for GameStart {
    fn default() -> GameStart {
        GameStart::default_for(GameKind::FalloutNV)
    }
}

impl GameStart {
    /// Default start quest and intro film for `kind`.
    pub fn default_for(kind: GameKind) -> GameStart {
        GameStart {
            chargen_quest: match kind {
                GameKind::FalloutNV => DEFAULT_CHARGEN_QUEST.into(),
                GameKind::Fallout3 => String::new(),
            },
            intro: Some(default_intro_for(kind).into()),
        }
    }

    /// The keys of an INI's text; a key not there keeps its default for `kind`.
    pub fn parse_for(text: &str, kind: GameKind) -> GameStart {
        let mut s = GameStart::default_for(kind);
        if let Some(q) = ini_get(text, SECTION, CHARGEN_KEY).map(|v| unquote(&v).to_string()).filter(|v| !v.is_empty()) {
            s.chargen_quest = q;
        }
        if let Some(v) = ini_get(text, SECTION, INTRO_KEY) {
            s.intro = film_path(unquote(&v));
        }
        s
    }

    /// The keys of an INI's text; a key not there keeps its Fallout: New Vegas default.
    pub fn parse(text: &str) -> GameStart {
        GameStart::parse_for(text, GameKind::FalloutNV)
    }

    /// The start-up's for `kind`: the INI this run reads ([`SettingsFile::for_run`]), else
    /// the defaults for `kind`.
    pub fn for_run_for(unattended: bool, kind: GameKind) -> GameStart {
        // A benchmark's play mode reads nothing of the player's INI (#5421).
        let file = if crate::benchmark_run() { None } else { SettingsFile::for_run(unattended).0 };
        let text = file.as_deref().and_then(|p| std::fs::read_to_string(p).ok());
        let mut s = text.as_deref().map(|t| GameStart::parse_for(t, kind)).unwrap_or_else(|| GameStart::default_for(kind));
        let mut from = match (&file, &text) {
            (Some(p), Some(_)) => p.display().to_string(),
            (Some(p), None) => format!("defaults, no {}", p.display()),
            (None, _) if crate::benchmark_run() => "defaults, benchmark run".into(),
            (None, _) => "defaults, unattended run".into(),
        };
        // Test aid: `[General]` lines in place of the INI's, for an unattended run (the
        // game writes its own rows into the home's INI, so a fixture INI would not stay
        // as committed).
        if let Some(lines) = unattended.then(|| std::env::var(TEST_AID_ENV).ok()).flatten() {
            s = GameStart::parse_for(&format!("[{SECTION}]\n{}\n", lines.replace(';', "\n")), kind);
            from = format!("test aid {TEST_AID_ENV}");
        }
        let quest = if s.chargen_quest.is_empty() { "(the install's Fallout_default.ini)" } else { s.chargen_quest.as_str() };
        info!("game start: {CHARGEN_KEY}={quest} {INTRO_KEY}={} ({from})", s.intro.as_deref().unwrap_or("(none)"));
        s
    }

    /// The start-up's: the INI this run reads ([`SettingsFile::for_run`]), else the
    /// defaults.
    pub fn for_run(unattended: bool) -> GameStart {
        GameStart::for_run_for(unattended, crate::interface::default_game_kind())
    }

    /// The run's for `kind`, read once: the resource when one is there (a test's), else
    /// [`GameStart::for_run_for`], inserted.
    pub fn of_app_for(app: &mut App, kind: GameKind) -> GameStart {
        if let Some(s) = app.world().get_resource::<GameStart>() {
            return s.clone();
        }
        let s = GameStart::for_run_for(crate::test_aid::Unattended::from_env().0, kind);
        app.insert_resource(s.clone());
        s
    }

    /// The run's, read once: the resource when one is there (a test's), else
    /// [`GameStart::for_run_for`] using the active [`PlayWorld`](crate::PlayWorld) game kind
    /// (falling back to [`crate::interface::default_game_kind`]), inserted.
    pub fn of_app(app: &mut App) -> GameStart {
        let kind = app
            .world()
            .get_resource::<crate::PlayWorld>()
            .map_or_else(crate::interface::default_game_kind, |pw| crate::game_files::game_kind_of_order(pw.0.lo));
        GameStart::of_app_for(app, kind)
    }

    /// The start quest in `g`'s data.
    pub fn quest(&self, g: &Game) -> Result<FormId, String> {
        let own = self.chargen_quest.trim();
        let installed = if own.is_empty() { Some(default_chargen_quest_for(g.game_kind()).ok_or_else(|| NO_INSTALL_QUEST.to_string())?) } else { None };
        let s = installed.as_deref().unwrap_or(own);
        let hex = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
        let q = if hex.len() == 8 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            FormId(u32::from_str_radix(hex, 16).map_err(|e| e.to_string())?)
        } else {
            g.data.by_edid(s).ok_or_else(|| format!("no form named {s:?} in the load order"))?
        };
        if g.data.is_quest(q) {
            Ok(q)
        } else {
            Err(not_a_quest_for(s, q, g.game_kind()))
        }
    }
}

/// The start's warning when `sCharGenQuest` names no quest the load order can start
/// (issue #1394) for `kind`: New Game then starts the game's own opening instead (#3229),
/// easy to mistake for the INI line being ignored.
pub fn not_a_quest_for(value: &str, resolved: FormId, kind: GameKind) -> String {
    let opening = match kind {
        GameKind::FalloutNV => "the New Vegas opening (VCG00)",
        GameKind::Fallout3 => "the Fallout 3 opening",
    };
    format!(
        "{value} ({resolved}) is not a quest in the load order; New Game starts {opening} \
         instead. If {value} names a mod's start quest, \
         enable that plugin in F3Forever's own plugins.txt (F3Forever reads only its own \
         F3Forever.ini, never the original's)"
    )
}

/// The start's warning when `sCharGenQuest` names no quest the load order can start
/// (issue #1394): New Game then starts the New Vegas opening instead (#3229), easy to
/// mistake for the INI line being ignored. A mod's start quest (Tale of Two Wastelands' `001FFFF8`) is
/// not a quest until its plugin is enabled in NVForever's own `plugins.txt`
/// [observed: `fnvtool esm decode`, FalloutNV.esm has no `001FFFF8`]; NVForever reads only
/// its own `F3Forever.ini`, never the original's `Fallout.ini` (docs/design/install-layout.md).
pub fn not_a_quest(value: &str, resolved: FormId) -> String {
    not_a_quest_for(value, resolved, GameKind::FalloutNV)
}

/// The corner message of a New Game that fell back to `kind`'s opening (#3229).
pub fn fallback_notice_for(value: &str, kind: GameKind) -> String {
    match kind {
        GameKind::FalloutNV => fallback_notice(value),
        GameKind::Fallout3 => format!(
            "The start quest {value} (sCharGenQuest in F3Forever.ini) is not in the load order: the Fallout 3 opening starts instead."
        ),
    }
}

/// The corner message of a New Game that fell back to the New Vegas opening (#3229).
pub fn fallback_notice(value: &str) -> String {
    fnv_util::words::trf(
        "The start quest {value} (sCharGenQuest in F3Forever.ini) is not in the load order: the New Vegas opening starts instead.",
        &[("value", &value)],
    )
}

/// The opening's notice goes to the corner messages, once.
pub(crate) fn notice(mut script: Option<ResMut<crate::script::ScriptState>>, mut corner: Option<ResMut<crate::corner_messages::CornerMessages>>) {
    let Some(rt) = script.as_deref_mut().and_then(|s| s.rt.as_mut()) else { return };
    let Some(c) = corner.as_deref_mut() else { return };
    let Some(text) = rt.opening_notice.take() else { return };
    info!("new game notice: {text}");
    c.push(crate::script_events::Note { text, seconds: Some(8.0), ..Default::default() });
}

/// A value without the quotes around it.
fn unquote(v: &str) -> &str {
    let v = v.trim();
    v.strip_prefix('"').and_then(|r| r.strip_suffix('"')).unwrap_or(v)
}

/// The data path of a film named in the INI: a file in `Data\Video` (`video\` added
/// unless given), lower case, backslashes; empty: none.
pub fn film_path(name: &str) -> Option<String> {
    let n = name.trim().replace('/', "\\").to_ascii_lowercase();
    let n = n.trim_start_matches('\\');
    if n.is_empty() {
        return None;
    }
    Some(if n.starts_with("video\\") { n.to_string() } else { format!("video\\{n}") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_the_keys_the_opening_and_its_film_are_the_defaults() {
        assert_eq!(GameStart::parse(""), GameStart::default());
        assert_eq!(GameStart::parse("[Settings]\ngrass=1\n").chargen_quest, "VCG00");
        assert_eq!(GameStart::default().intro.as_deref(), Some("video\\fnvintro.bik"));
    }

    #[test]
    fn ttws_lines_copied_in_name_its_quest_and_no_film() {
        let ini = "[Game]\nPath=F:\\FNV\n\n[General]\n; Tale of Two Wastelands specific\nSCharGenQuest=001FFFF8\nSIntroMovie=\n";
        let s = GameStart::parse(ini);
        assert_eq!(s.chargen_quest, "001FFFF8");
        assert_eq!(s.intro, None);
    }

    #[test]
    fn a_film_is_a_file_in_the_video_folder() {
        assert_eq!(film_path("Fallout INTRO Vsk.bik").as_deref(), Some("video\\fallout intro vsk.bik"));
        assert_eq!(film_path("Video/FNVIntro.bik").as_deref(), Some("video\\fnvintro.bik"));
        assert_eq!(film_path("  ").as_deref(), None);
        assert_eq!(GameStart::parse("[General]\nsIntroMovie=\"B01.bik\"\n").intro.as_deref(), Some("video\\b01.bik"));
        // An empty quest keeps the default rather than starting nothing.
        assert_eq!(GameStart::parse("[General]\nsCharGenQuest=\n").chargen_quest, "VCG00");
    }

    #[test]
    fn a_start_quest_not_in_the_load_order_names_the_plugin_to_enable() {
        let m = not_a_quest("001FFFF8", FormId(0x001FFFF8));
        assert!(m.contains("001FFFF8 (0x001FFFF8) is not a quest in the load order"), "{m}");
        assert!(m.contains("New Game starts the New Vegas opening (VCG00) instead"), "{m}");
        assert!(m.contains("enable that plugin in F3Forever's own plugins.txt"), "{m}");
        assert!(m.contains("F3Forever reads only its own F3Forever.ini, never the original's"), "{m}");
        let n = fallback_notice("001FFFF8");
        assert!(n.contains("001FFFF8") && n.contains("sCharGenQuest") && n.contains("New Vegas opening starts instead"), "{n}");
    }

    #[test]
    fn fallout3_takes_its_start_quest_from_the_install_while_ini_overrides_win() {
        let fo3 = GameStart::default_for(GameKind::Fallout3);
        assert_eq!(fo3.chargen_quest, "", "no quest in the code: the install's file names it");
        // Made-up values: the key in any case, quoted or not, empty is none.
        assert_eq!(chargen_quest_of("[General]\nSCharGenQuest=00ABCDEF\n").as_deref(), Some("00ABCDEF"));
        assert_eq!(chargen_quest_of("[general]\nscharGenQuest=\"MyStart\"\n").as_deref(), Some("MyStart"));
        assert_eq!(chargen_quest_of("[General]\nsCharGenQuest=\n"), None);
        assert_eq!(chargen_quest_of("[Other]\nsCharGenQuest=00ABCDEF\n"), None);
        assert_eq!(fo3.intro.as_deref(), Some("video\\fallout intro vsk.bik"));
        assert_eq!(GameStart::parse_for("", GameKind::Fallout3), fo3);

        let fnv = GameStart::default_for(GameKind::FalloutNV);
        assert_eq!(fnv.chargen_quest, "VCG00");
        assert_eq!(fnv.intro.as_deref(), Some("video\\fnvintro.bik"));
        assert_eq!(GameStart::parse_for("", GameKind::FalloutNV), fnv);

        let overridden = GameStart::parse_for("[General]\nsCharGenQuest=001FFFF8\nsIntroMovie=custom.bik\n", GameKind::Fallout3);
        assert_eq!(overridden.chargen_quest, "001FFFF8");
        assert_eq!(overridden.intro.as_deref(), Some("video\\custom.bik"));
        let silenced = GameStart::parse_for("[General]\nsIntroMovie=\n", GameKind::Fallout3);
        assert_eq!(silenced.chargen_quest, "");
        assert_eq!(silenced.intro, None);

        let m = not_a_quest_for("001FFFF8", FormId(0x001FFFF8), GameKind::Fallout3);
        assert!(m.contains("Fallout 3 opening instead"), "{m}");
        let n = fallback_notice_for("001FFFF8", GameKind::Fallout3);
        assert!(n.contains("Fallout 3 opening starts instead"), "{n}");
    }
}

/// The INI section and key of the base archive list, the original's (`[Archive]
/// SArchiveList` [documented: its `Fallout_default.ini`; observed: the owner's
/// `Fallout.ini`, docs/spec-notes/bsa.md]), read from NVForever's own INI, never the
/// game's (docs/design/install-layout.md).
pub const ARCHIVE_SECTION: &str = "Archive";
pub const ARCHIVE_LIST_KEY: &str = "SArchiveList";

/// The base archive list an INI's text sets, if it sets a non-empty one.
pub fn archive_list_of(text: &str) -> Option<Vec<String>> {
    let list = fnv_vfs::parse_archive_list(unquote(&ini_get(text, ARCHIVE_SECTION, ARCHIVE_LIST_KEY)?));
    (!list.is_empty()).then_some(list)
}

/// The base archive list F3Forever.ini sets for this run (issue #1142: a mod setup that
/// adds base archives), with the file it came from; `None` without the key, and in an
/// unattended run without its own home (as every INI key, `SettingsFile::for_run`).
pub fn archive_list_for_run() -> Option<(Vec<String>, String)> {
    let file = SettingsFile::for_run(crate::test_aid::Unattended::from_env().0).0?;
    let list = archive_list_of(&std::fs::read_to_string(&file).ok()?)?;
    Some((list, file.display().to_string()))
}

#[cfg(test)]
mod archive_list_tests {
    use super::*;

    #[test]
    fn the_inis_archive_list_replaces_the_default_only_when_set() {
        let text = "[Archive]\nSArchiveList=Fallout - Textures.bsa, Fallout - Textures2.bsa, Fallout - Meshes.bsa, MyBase.bsa\n";
        assert_eq!(archive_list_of(text).unwrap().last().map(String::as_str), Some("MyBase.bsa"));
        assert_eq!(archive_list_of(text).unwrap().len(), 4);
        assert_eq!(archive_list_of("[Archive]\nSArchiveList=\n"), None);
        assert_eq!(archive_list_of("[General]\nSArchiveList=a.bsa\n"), None);
    }
}
