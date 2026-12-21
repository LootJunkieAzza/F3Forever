# Native Fallout 3 Support

F3Forever supports standalone **Fallout 3** (including Game of the Year Edition) alongside
**Fallout: New Vegas** and **Tale of Two Wastelands (TTW)** without altering FNV or TTW
behaviour.

## Core Design: `GameKind` and the TTW Preservation Invariant

`fnv_install::GameKind` distinguishes the two supported base games:

- `GameKind::FalloutNV` — base master `FalloutNV.esm`, user/load-order dir `FalloutNV`,
  program names `FalloutNV.exe` / `FalloutNVLauncher.exe`.
- `GameKind::Fallout3` — base master `Fallout3.esm`, user/load-order dir `Fallout3`,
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
  directories (`original_user_dir_for`, `original_load_order_dir_for`).
- `fnv-vfs`: handles Fallout 3 BSA archive discovery/ordering (`FO3_DEFAULT_ARCHIVE_LIST`).
- `nvf-assets`: selects `FO3_DEFAULT_PLUGINS` and `FO3_DEFAULT_ARCHIVE_LIST` when the active
  load order starts with `Fallout3.esm`.
- `nvf-launcher`: `launch::find_game` / `in_game_folder` prevents launching `Fallout3.exe`
  or `FalloutLauncher.exe` (case-insensitively on Windows) from inside the game directory;
  `IniForm::read_for` applies Fallout 3 `sCharGenQuest` / `sIntroMovie` defaults when unset;
  UI labels reflect the detected game.

### 2. ESM v0.94, Havok, and NIF Schema Parity
- `fnv-esm` + `schemas/fnv/objects.json`: decodes Fallout 3's 4-byte `ARMO.DNAM` union
  alongside New Vegas's larger layout and guards sized-union encoding.
- `fnv-collide` + `schemas/nif/havok.json`: supports `bhkConvexListShape` (`33` trailing
  bytes matching all 71 instances observed in Fallout 3 BSAs).
- `fnv-sim`: preserves zero-override world/cell defaults observed in Fallout 3 worldspaces.

### 3. Gameplay Rules, Combat, and Co-op
- **Skills (`fnv-game::actor_values`, `chargen`, `levelup`):** `Big Guns` (`AV 33`) is active
  and `Survival` is hidden when `is_fallout3()`. Skill points per level default to
  `iLevelUpSkillPointsBase` (`11`) + `(INT - 1) * iLevelUpSkillPointsInterval` (`1`) =
  `10 + INT` [documented: GECK wiki "Derived Skill Settings"].
- **Leveling & perks (`fnv-game::experience`, `levelup`):** `DEFAULT_FO3_MAX_LEVEL = 20`
  (overridden to `30` by `BrokenSteel.esm`), `DEFAULT_FO3_LEVELS_PER_PERK = 1` (perk every
  level).
- **Armour & repair (`fnv-combat`, `fnv-game::repair`):** DR-only armour math (`DT == 0`),
  Fallout 3 vendor repair eligibility for positive-health damaged armour regardless of `DT`,
  and self-repair condition cap `0.40 + 0.60 * Repair / 100` [documented: Fallout 3 Item
  Repair Formula].
- **Companions (`fnv-game::companion_wheel`, `followers`):** disables New Vegas's Companion
  Wheel and Companion Nerve in native Fallout 3 mode `[design]`.
- **Co-op main story (`fnv-game::coop_joint`):** adds `FO3_MAIN_STORY` (`CG00`–`CG04`,
  `CG03Test`, `CGTutorial`, `MQ01`–`MQ11`, `MQA`, `MQSearch`, `MQ11LD`) selected by
  `main_story_for(GameKind)` only when `Fallout3.esm` is index `0`.

### 4. Script Engine, Conditions, and Quests
- `schemas/script/functions.json` + `fnv-game::functions::misc`: registers `Sin` (`0x121C`)
  and `Tan` (`0x121E`) opcodes used in Fallout 3 and Broken Steel bytecode.
- `fnv-game::cond`: registers `WhichServiceMenu` (`CTDA` index `323`, opcode `0x1143`)
  returning `0.0` so Oblivion service-menu codes are not invented `[design]`.
- `fnv-game::functions::fo3`: accepts 0-arg calling-reference form of
  `ClearActorsFactionsPlayerEnemyFlag` (`0x11CA`).
- `fnv-game::functions::misc::dlc_start_message`: recognizes all five Fallout 3 DLC start
  messages (`DLC01DownloadMessage`, `DLC02StartMessage`–`DLC05StartMessage`).

### 5. Engine Startup, UI, Lighting, Audio, Benchmark, and Consumers
- **Startup & HUD (`nvf-play`, `nvforever`):** starts new Fallout 3 games on `CG00` /
  `Vault101d`, defaults HUD and Pip-Boy tint to Vault-Tec Green, gates New Vegas-only UI
  warnings (`ItemModMenu`, `stats_H20_button`, `IM_ItemIconBadge`), and labels Fallout 3
  `RepairServicesMenu` / Pip-Boy Repair armour ratings as `DR` instead of `DT`.
- **Imagespace grade (`nvforever::imagespace`):** applies `FO3_MAX_CONTRAST_BLACK_SHIFT = 0.03`
  clamping stacked linear contrast black-point shifts that otherwise crushed `CG00` actors
  into solid silhouettes under F3Forever's linear grade curve `[hypothesis]`.
- **Audio (`fnv-voice::length`, `nvf-play::radio`, `sfx`):** adds `*_mono.mp3` receiver
  fallback and lightweight MPEG-1/2/2.5 Layer III duration parsing (`SoundFormat::Mp3`,
  ID3v2/ID3v1 handling, Xing/Info/VBRI VBR, CBR walk, truncated byte-rate fallback).
- **Engine script consumers:**
  - `SetPCToddler` (`0x1202`): toddler locomotion clips, speed scale, sprint block, and
    camera height.
  - `SetLocationSpecificLoadScreensOnly` (`0x1200`): `fnv-world::loadscreen::choose_location_only`
    wired into `nvf-play::loading::Loading::location_only`.
  - `TriggerLODApocalypse` (`0x11F3`): `LodState::apocalypse` prefers
    `<world>.level4.x<X>.y<Y>.postapocalypse.nif` when present, falling back to standard LOD blocks
    [observed] by listing Fallout 3 GOTY Fallout - Meshes.bsa entries for wasteland.level4.x-4.y-8.postapocalypse.nif and wasteland.level4.x0.y-8.postapocalypse.nif.
  - `TriggerHitShader` (`0x1144`): drains `ui.hit_shaders` into `HitShaderPulse` radial-blur
    pulse on `ScreenModifiers` `[design]`.
  - `FadeSFX` (`0x1227`): drives `SfxFade` multiplier across non-music SFX entities and
    restores after scripted video playback `[design]`.
- **Benchmark (`nvforever::benchmark`):** adds optional `base_master` on `benchmark::Job`
  so stock benchmark/sweep runs use `install.kind.base_master()` while defaulting absent
  fields in older serialized jobs to `FalloutNV.esm` `[design]`.
- **Mirrored reflection prepass fix (`engine/vendor/bevy_pbr/src/prepass/mod.rs`):**
  propagates `view.invert_culling` to `MeshPipelineKey::INVERT_CULLING` in
  `prepass_view_key`, fixing a regression from `3025d42032ba` that rejected opaque reflected
  geometry to `ClearColor` on both Fallout 3 (`MegatonWorld`, Potomac) and Fallout: New Vegas
  (Lake Mead) while keeping `DepthPrepass` enabled.

### 6. Saves (`.fos`)
- `fnv-save` + `fnv-game::fos_convert`: parses Fallout 3 `.fos` saves with Lone Wanderer
  fallback handling and round-trips native save/load sessions cleanly.

## Explicit `[design]` and `[hypothesis]` Decisions

| Area | Tag | Decision / Note |
| --- | --- | --- |
| TTW routing | `[design]` | `is_fallout3()` checks index-`0` base master so TTW keeps `FalloutNV` rules. |
| `WhichServiceMenu` (`0x1143`) | `[design]` | Returns `0.0` rather than inventing unverified Oblivion service-menu codes. |
| Companion Wheel & Nerve | `[design]` | Disabled when `is_fallout3()`. |
| `coop_joint::FO3_MAIN_STORY` | `[design]` | Mirrors `MAIN_STORY` scoping for native FO3; omits empty `MQ12`, includes `MQ11LD`. |
| `benchmark::Job::base_master` | `[design]` | Optional serialized field defaulting to `FalloutNV.esm` for backwards compatibility. |
| `imagespace` black-point clamp | `[hypothesis]` | `FO3_MAX_CONTRAST_BLACK_SHIFT = 0.03` prevents `CG00` linear black-point crush pending original-game calibration. |
| `TriggerLODApocalypse` | `[observed]` | The Fallout 3 GOTY Fallout - Meshes.bsa listing includes `*.postapocalypse.nif` blocks. [design] Fall back to standard blocks when absent. |
| `TriggerHitShader` & `FadeSFX` | `[design]` | Durations/clamps and SFX-only entity filter use F3Forever's existing radial-blur and audio-fade pipelines. |
| MP3 duration parsing | `[design]` | Header/frame-scan parser avoids adding external decoder dependencies. |
| `bevy_pbr` `prepass_view_key` | `[design]` | Mirrors `render/mesh.rs`'s `INVERT_CULLING` propagation in the depth prepass to keep `DepthPrepass` enabled on `ReflectionCamera`. |

## Known Shipped-Data Quirks & Limits

- Shipped Fallout 3 BSAs/ESMs contain a small number of missing textures/ambient `.wav`s,
  one dangling `Zeta.esm` reference (`0x05003319`), and two XML `<hotrect>`/`</rect>`
  mismatches (`quest_added.xml`, `main_menu.xml`); F3Forever logs warnings and leaves game
  files untouched.
- `vanilla.toml` benchmark scenes currently target New Vegas worldspaces (`WastelandNV`,
  `TheStripWorldNew`).
