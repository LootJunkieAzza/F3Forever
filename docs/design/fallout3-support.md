# Native Fallout 3 Support

F3Forever supports standalone **Fallout 3** (including Game of the Year Edition) alongside
**Fallout: New Vegas** and **Tale of Two Wastelands (TTW)** without altering FNV or TTW
behaviour.

**Where the facts are and how strong they are.** This document says how the support is
built. Every fact about the original Fallout 3 that it rests on is written down, with
its tag, in the spec notes: the index is
[docs/spec-notes/fallout3-support.md](../spec-notes/fallout3-support.md). The support
was built from documentation, from data-file observations the contributor reports (most
with no tool or date recorded) and from hypotheses; it has not been checked against the
running original and has no parity-lab goldens. Where this document and a spec note
differ on how sure something is, the spec note holds (#41, #42, 2026-12-22).

## Core Design: `GameKind` and the TTW Preservation Invariant

`fnv_install::GameKind` distinguishes the two supported base games:

- `GameKind::FalloutNV` — base master `FalloutNV.esm`, user/load-order dir `FalloutNV`,
  program names `FalloutNV.exe` / `FalloutNVLauncher.exe`.
- `GameKind::Fallout3` — base master `Fallout3.esm`, user/load-order dir `Fallout3`
  `[hypothesis]` (the write guard rests on this name;
  [layer0-install.md](../spec-notes/layer0-install.md) "Fallout 3"),
  program names `Fallout3.exe` / `FalloutLauncher.exe`.

**TTW preservation invariant `[design]`:** TTW places `FalloutNV.esm` at load-order index
`0` and loads `Fallout3.esm` as an additional master after it. Every runtime rule switch
(`Game::is_fallout3()`, `asset_sources`, `sky`, `coop_joint`, `load_order`) checks whether
the **base master at load-order index `0`** is `Fallout3.esm`. As a result:

- Standalone **Fallout 3** (`Fallout3.esm` at index `0`) activates Fallout 3 rules, defaults,
  HUD palette, menus, scripts, and save conventions.
- **Fallout: New Vegas** and **TTW** (`FalloutNV.esm` at index `0`) keep 100% of New Vegas
  behaviour unchanged.

## Subsystem Summary

### 1. Install Detection, VFS, Asset Defaults, and Launcher
- `fnv-install`: detects `GameKind::Fallout3` across Steam, GOG/Epic/MO2/custom installs,
  defines `FO3_OFFICIAL_PLUGINS` (`Fallout3.esm` + `Anchorage.esm`, `ThePitt.esm`,
  `BrokenSteel.esm`, `PointLookout.esm`, `Zeta.esm`), and resolves per-game user/load-order
  directories (`original_user_dir_for`, `original_load_order_dir_for`). The Steam app
  ids, the add-on order and the user folder's name are `[hypothesis]`; the required
  files are `[observed: Fallout 3 GOTY Fallout_default.ini, as the contributor states;
  edition and date not recorded]`
  ([layer0-install.md](../spec-notes/layer0-install.md) "Fallout 3").
- `fnv-vfs`: handles Fallout 3 BSA archive discovery/ordering (`FO3_DEFAULT_ARCHIVE_LIST`,
  the same INI's `SArchiveList`).
- `nvf-assets`: selects `FO3_DEFAULT_PLUGINS` and `FO3_DEFAULT_ARCHIVE_LIST` when the active
  load order starts with `Fallout3.esm`.
- `nvf-launcher`: `launch::find_game` / `in_game_folder` prevents launching `Fallout3.exe`
  or `FalloutLauncher.exe` (case-insensitively on Windows) from inside the game directory;
  `IniForm::read_for` applies Fallout 3 `sCharGenQuest` / `sIntroMovie` defaults when unset
  (the same INI's values); UI labels reflect the detected game.

### 2. ESM v0.94, Havok, and NIF Schema Parity
- `fnv-esm` + `schemas/fnv/objects.json`: decodes Fallout 3's 4-byte `ARMO.DNAM` union
  alongside New Vegas's larger layout and guards sized-union encoding
  ([esm.md](../spec-notes/esm.md) "Fallout 3").
- `fnv-collide` + `schemas/nif/havok.json`: supports `bhkConvexListShape` (`33` trailing
  bytes matching all 71 instances observed in Fallout 3 BSAs, as the contributor states;
  tool and date not recorded; [collision.md](../spec-notes/collision.md) §7).
- `fnv-sim`: preserves zero-override world/cell defaults observed in Fallout 3 worldspaces
  (as the contributor states; tool and date not recorded; not yet in a spec note).

### 3. Gameplay Rules, Combat, and Co-op
- **Skills (`fnv-game::actor_values`, `chargen`, `levelup`):** `Big Guns` (`AV 33`) is active
  and `Survival` is hidden when `is_fallout3()`. Skill points per level default to
  `iLevelUpSkillPointsBase` (`11`) + `(INT - 1) * iLevelUpSkillPointsInterval` (`1`) =
  `10 + INT` `[hypothesis]`: said to be documented at GECK wiki "Derived Skill Settings";
  page not located ([levelup.md](../spec-notes/levelup.md) §10).
- **Leveling & perks (`fnv-game::experience`, `levelup`):** `DEFAULT_FO3_MAX_LEVEL = 20`
  (a master that sets `iMaxCharacterLevel`, as `BrokenSteel.esm` is said to, is read as
  it is), `DEFAULT_FO3_LEVELS_PER_PERK = 1` (perk every level). Both defaults are
  `[hypothesis]` ([experience.md](../spec-notes/experience.md) §10,
  [levelup.md](../spec-notes/levelup.md) §10). Skill books give 1 point where the load
  order sets no `fBookPerkBonus` `[hypothesis]`
  ([skill-books.md](../spec-notes/skill-books.md) §8).
- **Armour & repair (`fnv-combat`, `fnv-game::repair`):** DR-only armour math (`DT == 0`),
  linear condition curves and reload-only jamming, all `[hypothesis]`
  ([combat-rules.md](../spec-notes/combat-rules.md) §20);
  Fallout 3 vendor repair eligibility for positive-health damaged armour regardless of `DT`,
  and self-repair condition cap `0.40 + 0.60 * Repair / 100` `[hypothesis]`: said to be
  documented at Fallout Wiki "Fallout 3 Item Repair Formula"; site not given, page not
  located ([repair.md](../spec-notes/repair.md) §6).
- **Companions (`fnv-game::companion_wheel`, `followers`):** disables New Vegas's Companion
  Wheel and Companion Nerve in native Fallout 3 mode `[design]`; that the original has
  neither is `[hypothesis]` ([fallout3-support.md](../spec-notes/fallout3-support.md) §3).
- **Co-op main story (`fnv-game::coop_joint`):** adds `FO3_MAIN_STORY` (`CG00`–`CG04`,
  `CG03Test`, `CGTutorial`, `MQ01`–`MQ11`, `MQA`, `MQSearch`, `MQ11LD`) selected by
  `main_story_for(GameKind)` only when `Fallout3.esm` is index `0`
  ([fallout3-support.md](../spec-notes/fallout3-support.md) §3).

### 4. Script Engine, Conditions, and Quests
- `schemas/script/functions.json` + `fnv-game::functions::misc`: registers `Sin` (`0x121C`)
  and `Tan` (`0x121E`) opcodes used in Fallout 3 and Broken Steel bytecode.
- `fnv-game::cond`: registers `WhichServiceMenu` (`CTDA` index `323`, opcode `0x1143`)
  returning `0.0` so Oblivion service-menu codes are not invented `[design]`.
- `fnv-game::functions::fo3`: accepts 0-arg calling-reference form of
  `ClearActorsFactionsPlayerEnemyFlag` (`0x11CA`).
- `fnv-game::functions::misc::dlc_start_message`: recognizes all five Fallout 3 DLC start
  messages (`DLC01DownloadMessage`, `DLC02StartMessage`–`DLC05StartMessage`).

The opcodes, the condition's one use, the 0-argument calls and the message names are
`[observed: Fallout 3 GOTY 1.7.0.3, as the contributor states; tool and date not
recorded]`: [scripts.md](../spec-notes/scripts.md) "Fallout 3 (native)".

### 5. Engine Startup, UI, Lighting, Audio, Benchmark, and Consumers
- **Startup & HUD (`nvf-play`, `nvforever`):** starts new Fallout 3 games on quest
  `0001F388` (kept as a FormID; its Editor ID has not been read from the data, #50) in
  `Vault101d` `[hypothesis]`, defaults HUD and Pip-Boy tint to green `[design]` (the
  existing Green preset, reused; not a claim about the original's default), gates New
  Vegas-only UI warnings (`ItemModMenu`, `stats_H20_button`, `IM_ItemIconBadge`), and
  labels Fallout 3 `RepairServicesMenu` / Pip-Boy Repair armour ratings as `DR` instead
  of `DT` ([fallout3-support.md](../spec-notes/fallout3-support.md) §2, §5).
- **Imagespace grade (`nvforever::imagespace`):** applies `FO3_MAX_CONTRAST_BLACK_SHIFT = 0.03`
  clamping stacked linear contrast black-point shifts that otherwise crushed `CG00` actors
  into solid silhouettes under F3Forever's linear grade curve `[hypothesis]`.
- **Audio (`fnv-voice::length`, `nvf-play::radio`, `sfx`):** adds `*_mono.mp3` receiver
  fallback `[hypothesis]` ([fallout3-support.md](../spec-notes/fallout3-support.md) §6)
  and lightweight MPEG-1/2/2.5 Layer III duration parsing (`SoundFormat::Mp3`,
  ID3v2/ID3v1 handling, Xing/Info/VBRI VBR, CBR walk, truncated byte-rate fallback).
- **Engine script consumers:**
  - `SetPCToddler` (`0x1202`): toddler locomotion clips, speed scale, sprint block, and
    camera height.
  - `SetLocationSpecificLoadScreensOnly` (`0x1200`): `fnv-world::loadscreen::choose_location_only`
    wired into `nvf-play::loading::Loading::location_only`.
  - `TriggerLODApocalypse` (`0x11F3`): `LodState::apocalypse` prefers
    `<world>.level4.x<X>.y<Y>.postapocalypse.nif` when present, falling back to standard LOD blocks
    [observed] by listing Fallout 3 GOTY Fallout - Meshes.bsa entries for wasteland.level4.x-4.y-8.postapocalypse.nif and wasteland.level4.x0.y-8.postapocalypse.nif
    (as the contributor states; tool and date not recorded;
    [fallout3-support.md](../spec-notes/fallout3-support.md) §4).
  - `TriggerHitShader` (`0x1144`): drains `ui.hit_shaders` into `HitShaderPulse` radial-blur
    pulse on `ScreenModifiers` `[design]`.
  - `FadeSFX` (`0x1227`): drives `SfxFade` multiplier across non-music SFX entities and
    restores after scripted video playback `[design]` (that the original restores it
    then is `[hypothesis]`: the catalogue says only "useful around video playback").
- **Benchmark (`nvforever::benchmark`):** adds optional `base_master` on `benchmark::Job`
  so stock benchmark/sweep runs use `install.kind.base_master()` while defaulting absent
  fields in older serialized jobs to `FalloutNV.esm` `[design]`.
- **Mirrored reflection prepass fix (`engine/vendor/bevy_pbr/src/prepass/mod.rs`):**
  propagates `view.invert_culling` to `MeshPipelineKey::INVERT_CULLING` in
  `prepass_view_key`, fixing a regression from `3025d42032ba` that rejected opaque reflected
  geometry to `ClearColor` on both Fallout 3 (`MegatonWorld`, Potomac) and Fallout: New Vegas
  (Lake Mead) while keeping `DepthPrepass` enabled.

### 6. Saves (`.fos`)
- `fnv-save` + `fnv-game::fos_convert`: reads a `.fos` layout assumed for Fallout 3
  (form version 15, 72 actor values in a 217-entry block) `[hypothesis]`. **No shipped
  Fallout 3 save has been observed.** The layout is tested only against synthetic
  fixtures the code itself builds, so the tests show that the reader and its fixtures
  agree, not that an original Fallout 3 save parses. The reader falls back to New
  Vegas's 232-entry block and, failing that, still returns the player's place,
  S.P.E.C.I.A.L. and tag skills `[design]`
  ([save-files.md](../spec-notes/save-files.md) §9).
- F3Forever's own saves (`.nvfsave`) of a native Fallout 3 session save and load in
  tests on synthetic plugins `[design]`; this is F3Forever's format and says nothing
  about the original's.

## Explicit `[design]` and `[hypothesis]` Decisions

| Area | Tag | Decision / Note |
| --- | --- | --- |
| TTW routing | `[design]` | `is_fallout3()` checks index-`0` base master so TTW keeps `FalloutNV` rules. |
| `WhichServiceMenu` (`0x1143`) | `[design]` | Returns `0.0` rather than inventing unverified Oblivion service-menu codes. |
| Companion Wheel & Nerve | `[design]` | Disabled when `is_fallout3()`. |
| `coop_joint::FO3_MAIN_STORY` | `[design]` | Mirrors `MAIN_STORY` scoping for native FO3; omits empty `MQ12`, includes `MQ11LD`. |
| `benchmark::Job::base_master` | `[design]` | Optional serialized field defaulting to `FalloutNV.esm` for backwards compatibility. |
| `imagespace` black-point clamp | `[hypothesis]` | `FO3_MAX_CONTRAST_BLACK_SHIFT = 0.03` prevents `CG00` linear black-point crush pending original-game calibration. |
| `TriggerLODApocalypse` | `[observed]` | The Fallout 3 GOTY Fallout - Meshes.bsa listing includes `*.postapocalypse.nif` blocks (as the contributor states; tool and date not recorded). [design] Fall back to standard blocks when absent. |
| Gameplay defaults (level cap 20, a perk every level, skill points 11 and 1, book points 1, repair cap) | `[hypothesis]` | No checkable source; the spec notes say what would confirm each. |
| Condition curves, no DT floor, reload jamming | `[hypothesis]` | combat-rules.md §20; the 0.35 reload-jam chance is `[design]`. |
| `.fos` layout for Fallout 3 | `[hypothesis]` | Synthetic fixtures only; no shipped Fallout 3 save observed (save-files.md §9). |
| Default interface colour | `[design]` | Reuses the existing Green preset. |
| System colour 5 | `[design]` | Follows the HUD colour in native Fallout 3; the original's is not observed. |
| User folder name `Fallout3` | `[hypothesis]` | The write guard rests on it (layer0-install.md "Fallout 3"). |
| `TriggerHitShader` & `FadeSFX` | `[design]` | Durations/clamps and SFX-only entity filter use F3Forever's existing radial-blur and audio-fade pipelines. |
| MP3 duration parsing | `[design]` | Header/frame-scan parser avoids adding external decoder dependencies. |
| `bevy_pbr` `prepass_view_key` | `[design]` | Mirrors `render/mesh.rs`'s `INVERT_CULLING` propagation in the depth prepass to keep `DepthPrepass` enabled on `ReflectionCamera`. |

## Known Shipped-Data Quirks & Limits

- Shipped Fallout 3 BSAs/ESMs contain a small number of missing textures/ambient `.wav`s,
  one dangling `Zeta.esm` reference (`0x05003319`), and two XML `<hotrect>`/`</rect>`
  mismatches (`quest_added.xml`, `main_menu.xml`); F3Forever logs warnings and leaves game
  files untouched. `[observed: Fallout 3 GOTY, as the contributor states; no tool, method
  or date recorded]` ([fallout3-support.md](../spec-notes/fallout3-support.md) §7).
- Not checked against the running original; no parity-lab scenario or golden, and no
  smoke scenario, for a native Fallout 3 install ([docs/status.md](../status.md),
  "Native Fallout 3").
- `vanilla.toml` benchmark scenes currently target New Vegas worldspaces (`WastelandNV`,
  `TheStripWorldNew`).
