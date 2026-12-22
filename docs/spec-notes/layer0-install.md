# Spec note: Layer 0 — the user's install and the original executable

Ground truth comes from the user's own Steam copy at
`F:\SteamLibrary\steamapps\common\Fallout New Vegas` (inventory of 465 files, 9.9 GB,
kept privately as `install-inventory.json`; hashes of the staged files in
`staged-inventory.json`). Tags as in the other notes.

## Game build

- `FalloutNV.exe` version resource: FileVersion/ProductVersion **1.4.0.525**, PE
  timestamp 2011-07-01 [observed]. This is the final patch level; all goldens are for
  this build.
- Content present: base game, Dead Money, Honest Hearts, Old World Blues, Lonesome Road,
  Gun Runners' Arsenal, and the Caravan/Classic/Mercenary/Tribal packs [observed].

## Executable protection (constraint)

- The EXE has a `.bind` section and its `.text` section has Shannon entropy 8.000
  bits/byte (encrypted/compressed), consistent with a Steam DRM wrapper [observed].
- Per spec section 2 (no DRM circumvention) the code section is **not** unpacked or
  disassembled. Behavioural ground truth will come from public documentation, data
  observation, and runtime capture through the script-extender ecosystem (xNVSE) on the
  running game. Only unencrypted data (imports, `.rdata` strings, resources) was read.

## Third-party components (identify → replace with open equivalents)

Evidence from the import table and unencrypted strings [observed]:

| Component | Evidence | Open replacement direction |
|---|---|---|
| Direct3D 9 + D3DX 9 (d3dx9_38) | imports `d3d9.dll`, `d3dx9_38.dll` (shader assembly/compilation) | Vulkan/OpenGL via an abstraction; shaders rewritten |
| Havok physics | RTTI `hk*` classes, `Havok libs built with version`, `HavokStream.cpp` path | Open physics engine (e.g. Bullet/Jolt) driven by NIF `bhk*` collision data |
| SpeedTree RT | `CSpeedTreeRT::*` strings, `BSTreeManager.cpp` | Custom tree renderer from TREE/SPT data (only 3 TREE records in FalloutNV.esm) |
| FaceGen SDK | `SDK\FaceGen\algs.cpp`, `BSFaceGen*` classes, `.egm/.egt/.tri` patterns | Original morph implementation from documented EGM/EGT/TRI formats |
| Bink video | imports `binkw32.dll` (`_BinkOpen@8` …), `Data\Video\FNVIntro.bik` | An open Bink decoder (e.g. FFmpeg's) or skip intro videos |
| Ogg Vorbis | imports `libvorbisfile.dll` (`ov_open_callbacks` …) | libvorbis (already open) |
| Audio output | imports `DSOUND.dll`, `WINMM.dll`; no FMOD/Wwise strings; two Miles-related strings (`Enumerates Miles samples and streams`, `DebugMilesPS3`, near file offset 0xC408AB) but no Miles DLL import [observed] — likely leftover debug/console code [hypothesis] | OpenAL Soft / miniaudio |
| Input | `DINPUT8.dll`, `XINPUT1_3.dll` | SDL |
| Steam | `steam_api.dll` | Not needed |
| Networking | `WSOCK32.dll` (21 ordinal imports) | purpose unknown [hypothesis: debug/remote tools]; not needed |

**UI is not Flash.** The spec's hypothesis of a Flash/Scaleform UI is not supported:
there are no Scaleform/GFx strings, and the EXE references XML menu definitions
(`Data\Menus\Main\hud_main_menu.xml`, `inventory_menu.xml`, `dialog_menu.xml`,
`Data\Menus\CharGen\*.xml`) which ship in `Fallout - Misc.bsa` under `menus\` [observed].
The UI layer must reimplement Bethesda's XML menu system (tile/layout definitions +
DDS textures + fonts).

Other observations:
- Shader packages: `Data\Shaders\*.sdp` (16 files) [observed]; precompiled D3D9 shaders,
  to be replaced, not ported.
- `Fallout_default.ini` `[Archive]` lists the base archives (see `bsa.md`).
- 247 loose MP3 files: 199 under `Data\Music\`, 48 radio songs under
  `Data\Sound\songs\` [observed].

## Tooling decisions

- Static analysis of the EXE is blocked (above). Ghidra remains useful for the
  unprotected DLLs only if ever needed; none are engine code.
- Corpus ground truth for Layer 1 is produced by two independent readers written from
  the spec notes (Rust candidate, Python oracle) plus, on the user's machine, FNVEdit
  exports. The HEDR record count provides a third, Bethesda-authored check.

## Fallout 3: the program file `Fallout3.exe`

What this repository can and cannot say (2026-12-22, #40):

- **Nothing in the code opens `Fallout3.exe` or `FalloutLauncher.exe`.** The launcher only
  declines to start a program that sits inside the game folder
  (`crates/nvf-launcher/src/launch.rs`); install detection reads `Data\Fallout3.esm`,
  Steam's manifests and the shipped ini. [observed: this repository's source, 2026-12-22]
- **No fact in the notes or the code is attributed to the program file**: no address, no
  layout, no string, no built-in setting value. The level 1 to 20 karma titles, which the
  masters do not hold, are deliberately not transcribed
  (`crates/fnv-game/src/karma_titles.rs`).
- **The build the Fallout 3 observations name is "Fallout 3 GOTY 1.7.0.3".** How that
  version was read (the version resource, a store page, the launcher's window) and which
  edition it was (Steam, GOG, retail) are **not recorded**. [hypothesis] until the
  contributor of the native Fallout 3 work says; nothing else may be read from the file
  to find out. The New Vegas section above read `FalloutNV.exe`'s version resource, import
  table and plain strings; no such reading of `Fallout3.exe` is recorded or needed.
- **The rule** (LEGAL.md, CONTRIBUTING.md rule 2): the file is never disassembled,
  decompiled, unpacked or searched for strings, whether or not that edition's copy is
  protected.
- **There are no goldens and no capture tool for Fallout 3.** Everything above in this
  note about ground truth and runtime capture is New Vegas 1.4.0.525.

## Fallout 3 (native: install detection)

How F3Forever recognises a Fallout 3 install and what it expects in it
(`fnv_install::GameKind::Fallout3`, `fnv-vfs`, `nvf-launcher`). No Fallout 3 install is
recorded as looked at in this repository; "as the contributor states" marks a value
whose tool and date are not recorded (written up 2026-12-22, #41, #42). The program
file `Fallout3.exe` is not covered here. Index of the Fallout 3 facts:
[fallout3-support.md](fallout3-support.md).

- **Which game a folder is** [design]. `Data\Fallout3.esm` without `Data\FalloutNV.esm`
  is Fallout 3; with both (Tale of Two Wastelands) the folder is New Vegas
  (`fnv_install`'s `detect_game_kind`).
- **Steam app ids** [hypothesis]. 22300 for the first release and 22370 for the Game of
  the Year edition (`steam::FO3_APP_IDS`), used to find `appmanifest_<id>.acf` for the
  install's language. As the contributor states; no manifest or store page is named.
  Confirmed by the manifest's name beside an install of each edition.
- **Folder names** [hypothesis]. In a Steam library `Fallout 3 goty`, then `Fallout 3`;
  GOG's default `C:\GOG Games\Fallout 3 GOTY` (`nvf_launcher::launch::STEAM_GAMES`,
  `usual_game_folders`). They only fill the Game folder box; none is recorded as seen.
- **Required files** [observed: Fallout 3 GOTY Fallout_default.ini, as the contributor
  states; edition and date not recorded]. `Fallout3.esm` and the six archives of that
  file's `[Archive] SArchiveList`: `Fallout - Textures.bsa`, `Fallout - Meshes.bsa`,
  `Fallout - Voices.bsa`, `Fallout - Sound.bsa`, `Fallout - MenuVoices.bsa`,
  `Fallout - Misc.bsa` (`fnv_install::FO3_REQUIRED_DATA_FILES`,
  `fnv_vfs::FO3_DEFAULT_ARCHIVE_LIST`, mounted in that order). That a Fallout 3 `Data`
  folder has no `Update.bsa`, `Fallout - Textures2.bsa` or `Fallout - Voices1.bsa` is
  [hypothesis: no listing of the folder is recorded].
- **Add-ons and their order** [hypothesis]. `Anchorage.esm`, `ThePitt.esm`,
  `BrokenSteel.esm`, `PointLookout.esm`, `Zeta.esm`, loaded in that order after
  `Fallout3.esm` when present (`fnv_install::FO3_ADDON_MASTERS`,
  `fnv_vfs::FO3_DEFAULT_PLUGINS`). The code calls it the canonical `DLCList.txt` order;
  no read of such a file and no documentation is recorded.
- **The user folder's name** [hypothesis]. `Fallout3`: `Documents\My Games\Fallout3`
  and `%LOCALAPPDATA%\Fallout3` (`GameKind::user_dir_name`, `original_user_dir_for`,
  `original_load_order_dir_for`), by analogy with New Vegas's `FalloutNV` [documented:
  community/xEdit docs]. **The write guard rests on this name**: F3Forever refuses to
  write into those two folders by this name, so a wrong name would leave the original's
  real folder unguarded. As the contributor states; it needs the folders an install of
  Fallout 3 makes, seen on a PC.
- **INI defaults** [observed: Fallout 3 GOTY Fallout_default.ini, as the contributor
  states; edition and date not recorded]. `sCharGenQuest=0001F388` and
  `sIntroMovie=Fallout INTRO Vsk.bik`, used when `F3Forever.ini` has neither key
  (`nvf_launcher::start::FO3_DEFAULT_QUEST`, `FO3_DEFAULT_FILM`;
  `nvf_play::game_start::FO3_DEFAULT_CHARGEN_QUEST`, `FO3_DEFAULT_INTRO`). New Vegas's
  own `Fallout_default.ini` names the same film [documented, `nvf_play::game_start`].
  What the quest is called: [fallout3-support.md](fallout3-support.md) §2.
