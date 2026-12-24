# Spec note: native Fallout 3 (index, and the facts with no other home)

What F3Forever does differently when `Fallout3.esm` is the base master at load-order
index 0 (`Game::is_fallout3`, `fnv_install::GameKind::Fallout3`), and where each fact
about the original Fallout 3 is written down. Tale of Two Wastelands, where
`FalloutNV.esm` is at index 0, keeps New Vegas's rules throughout [design:
docs/design/fallout3-support.md].

**How strong this is.** The Fallout 3 work came in between 2026-12-16 and 2026-12-21
(the commits named in each section). This note and the sections it points to were
written on 2026-12-22 (#41, #42) with no Fallout 3 game data and no running Fallout 3 at
hand, from the code comments and commits alone. So:

- `[observed: …, as the contributor states; tool and date not recorded]` is an
  observation the contributor reports from their own Fallout 3 GOTY install for which no
  tool, committed probe, edition detail or date is given. It cannot be reproduced from
  the repository and counts as awaiting confirmation.
- `[hypothesis]` is everything about the original that has no source at all, and every
  built-in default (a value used when the masters set none): a master cannot show a
  default it does not carry.
- Nothing here has been checked against the running original, and there are no
  parity-lab goldens for Fallout 3.

Since **2026-12-24** the game's own data is in reach: §8 item 1's GMST scan was run with
`fnvtool esm decode` against Fallout 3 GOTY 1.7.0.4 (Steam), and the rows it settles carry
their FormID and raw `DATA` bytes so anyone with the game can read them back (#48). That
closes the *values* the masters carry, and nothing about a running game.

## 1. Where each fact is written

| Fact | Tag | Note |
|---|---|---|
| Skill points a level (11, 1: 10 + Intelligence) | observed (#48) | [levelup.md](levelup.md) §10 |
| A perk every level, Big Guns active and Survival hidden | hypothesis (`iLevelsPerPerk` absent from the masters, #48) | [levelup.md](levelup.md) §10 |
| Level cap 20 without Broken Steel | hypothesis (absent from the masters; Broken Steel sets 30, observed #48) | [experience.md](experience.md) §10 |
| Skill book points (1) | hypothesis (`fBookPerkBonus` absent from the masters, #48) | [skill-books.md](skill-books.md) §8 |
| Repair cap 0.40 + 0.60 × Repair / 100; vendors repair armour without DT | hypothesis | [repair.md](repair.md) §6 |
| The seven condition / V.A.T.S. GMST values, and the DR cap 85 | observed (#48) | [combat-rules.md](combat-rules.md) §20.1, §20.2 |
| That those settings drive linear condition curves and V.A.T.S. wear; no DT floor; reload jamming | hypothesis (the 0.35 jam chance: design) | [combat-rules.md](combat-rules.md) §20 |
| Sin 0x121C, Tan 0x121E, WhichServiceMenu (index 323), ClearActorsFactionsPlayerEnemyFlag with no argument, the five add-on start messages | documented, and observed as the contributor states | [scripts.md](scripts.md) "Fallout 3 (native)" |
| The 4-byte `ARMO.DNAM`; record sizes the fixtures assume | observed as the contributor states; hypothesis | [esm.md](esm.md) "Fallout 3 (native)" |
| `bhkConvexListShape`, 33 bytes after its sub-shapes | documented (nif.xml); observed as the contributor states | [collision.md](collision.md) §7 |
| The `.fos` layout: form version 15, 72 actor values, 217 entries, the header word | hypothesis; no shipped Fallout 3 save observed | [save-files.md](save-files.md) §9 |
| Steam app ids, required files, archive list, add-on order, the user folder's name, INI defaults | hypothesis, but the files and INI values observed as the contributor states | [layer0-install.md](layer0-install.md) "Fallout 3 (native: install detection)" |
| Start quest, cell and marker; default world and cell | observed as the contributor states (the INI's FormID); hypothesis (the rest) | §2 below |
| Companion wheel and Nerve off; main-story and questline lists | design; hypothesis; observed as the contributor states | §3 below |
| `*.postapocalypse.nif` and `_lod_pa.nif` distant models | observed as the contributor states | §4 below |
| Menu tiles Fallout 3's files lack; system colour 5; the green default; DR in place of DT | observed as the contributor states; design | §5 below |
| Disabled radio transmitters; `_mono.mp3` | observed as the contributor states; design; hypothesis | §6 below |
| Shipped-data quirks | observed as the contributor states | §7 below |

The design, by subsystem: [docs/design/fallout3-support.md](../design/fallout3-support.md).

## 2. Where a new game starts

- **The start quest** [observed: Fallout 3 GOTY Fallout_default.ini, as the contributor
  states; edition and date not recorded]. Without `sCharGenQuest` in `F3Forever.ini`, a
  new Fallout 3 game starts the quest with FormID `0001F388`, and without `sIntroMovie`
  it plays `Fallout INTRO Vsk.bik` (`nvf_play::game_start`, `nvf_launcher::start`;
  [layer0-install.md](layer0-install.md)).
- **What that quest is called** [hypothesis; open question, #50]. The code starts it by
  FormID and gives it no name (2026-12-23). Earlier comments and other notes call QUST
  0x0001F388 `CG00`, with no tool named.
  [appearance-changes.md](appearance-changes.md) §5 calls the same FormID `CG04`
  ("CG04 stage 65 (QUST 0x0001F388)") [observed there: the compiled script records in
  Tale of Two Wastelands 3.4's masters (data files), turned back into text privately]. The two disagree; which is right is not decided here.
  It needs a read of the record's EDID in Fallout3.esm (`fnvtool esm decode`). Nothing
  in the start depends on the name: the quest is started by FormID.
- **The cell and the marker** [hypothesis]. The player is put at the reference
  `CG00PlayerStartMarker` (0x00039562) in the interior `Vault101d` (0x00028138)
  (`nvf_play::script::FO3_NEW_GAME_CELL`, `FO3_NEW_GAME_START` and their FormIDs). The
  names and FormIDs are as the contributor states (commit 60c642d3, 2026-12-19); no
  record read is recorded. Confirmed by reading the CELL and the REFR in Fallout3.esm.
- **The opening's control lock** [hypothesis]. Player reports leave out locked-controls
  events while one of two quests runs in `Vault101d`: 0x0001F388 and 0x00014E83, which
  the code names by FormID only (`nvforever::reports::controls`). A quest at
  0x00014E83 that sets the player's childhood is [observed: Fallout3.esm QUST
  0x06014E83 in TTW's load order, `functions::fo3`]; its Editor ID and that it locks the
  controls are as the contributor states.
- **Default world and cell for a run that names none** [hypothesis]: the Editor IDs
  `Wasteland` and `MegatonTown` (`nvforever`'s `main.rs`), as the contributor states.

## 3. Rules with no other note

- **Companions** [design; hypothesis]. The Companion Wheel does not open and Companion
  Nerve gives nothing in native Fallout 3 (`Game::has_companion_wheel`,
  `Game::companion_nerve`; commit 02b24776). That the original's Fallout 3 has neither
  (followers are commanded through dialogue) is the contributor's statement, with no
  source recorded.
- **The main story's quests** [observed: Fallout 3 GOTY Fallout3.esm, read-only scan of
  the EDID, INDX and SCTX of its 192 QUST records, as the contributor states; tool and
  date not recorded]. Co-op, the logs and the tools take the list `FO3_MAIN_STORY`
  (`fnv_game::coop_joint`) as Fallout 3's main story: the opening's `CG` quests, `MQ01`
  to `MQ11`, `MQA`, `MQSearch` and `MQ11LD`. `MQ12` is left out because the scan found
  it without stages or objectives. Which quests count as the main story is [design].
- **The questlines** [observed: Fallout3.esm QUST EDIDs, as the contributor states;
  tool and date not recorded; design: the grouping]. `FO3_LINES`
  (`fnv_game::coop_questlines`): the main story, one line for each add-on by its master,
  and lines for settlements and followers by their root quests' Editor IDs.
- **Skills, levels, books, repair, combat**: §1's table.

## 4. Distant models after `TriggerLODApocalypse`

- [observed: Fallout 3 GOTY, Fallout - Meshes.bsa directory listing, as the contributor
  states; tool, edition detail and date not recorded]
  `wasteland.level4.x-4.y-8.postapocalypse.nif` and
  `wasteland.level4.x0.y-8.postapocalypse.nif` are present.
- [observed: the same listing, as the contributor states] Object LOD models named
  `<stem>_lod_pa.nif` are present: `megatonextwall01..05_lod_pa.nif` and
  `megatongatehouse01_lod_pa.nif`.
- [design] After the script function has run, a terrain block's
  `<world>.level4.x<X>.y<Y>.postapocalypse.nif` and an object's `<stem>_lod_pa.nif` are
  drawn in place of the ordinary ones when the archives have them, and the ordinary
  ones otherwise (`LodState`'s apocalypse state, `distant_objects::lod_model_for`).
  [hypothesis] That the original swaps exactly these files, and when.

## 5. Interface

- [observed: Fallout 3 GOTY, Fallout - Misc.bsa XML inspection, as the contributor
  states; tool, edition detail and date not recorded]
  `menus/main/inventory_menu.xml` lacks `IM_ModButton`. In
  `menus/prefabs/inventory/item_stats_display.xml`, `DPSInfo` carries damage
  and `DamageResistInfo` carries DR. There is no `DAMInfo` or `DamageThresholdInfo`.
  `menus/main/map_menu.xml` lacks `MM_ButtonY` and `MM_ChallengeList`.
  `menus/main/stats_menu.xml` omits `stats_drbag_button`, Hardcore needs and
  the New Vegas reputation tiles. The tile code that follows from this:
  `nvf_play::tiles::{inventory_menu, item_card, map_menu, stats_menu}`.
- **DR where New Vegas shows DT** [design, following the files above]: the Pip-Boy's
  item card, the Repair page and the vendor's repair menu show an armour's DR, at the
  condition share of [combat-rules.md](combat-rules.md) §20.1.
- **The default interface colour** [design]. Without a colour in the settings, the HUD
  and the Pip-Boy are green in native Fallout 3: the existing Green preset is reused
  (`nvf_play::interface`). It is F3Forever's choice of default; that it matches the
  original Fallout 3's default colour has not been observed and is not claimed.
- **System colour 5** [design; hypothesis]. A menu file's `<systemcolor>` 5 is a fixed
  amber in New Vegas [observed: menu-xml.md §3.1.2]. In native Fallout 3 it follows the
  HUD colour instead, so the menus are not amber (`nvf_play::tiles::draw`). What the
  original Fallout 3 draws for colour 5 has not been observed.
- [design] New Vegas-only warnings about missing tiles (`ItemModMenu`,
  `stats_H20_button`, `IM_ItemIconBadge`) are not logged in native Fallout 3.

## 6. Radio

- [observed: Fallout 3 GOTY, Anchorage.esm placed reference record, as the contributor
  states; tool and date not recorded]
  `DLC02OutcastRadioSignalREF` (0x010013FE with Anchorage in slot 01) starts disabled.
  [hypothesis] `DLC02OA1QuestScript` may request a conversation before Vault 101
  exit. The record does not establish runtime timing.
- [design] Both games discard new and pending StartRadioConversation requests
  on disabled transmitters. Continuous programmes retain their own broadcast flag
  ([combat-rules.md](combat-rules.md) §20.5, [radio.md](radio.md) §9).
- **`_mono.mp3`** [hypothesis]. A receiver in the world plays a song's `_mono` copy
  ([radio.md](radio.md) §3, where New Vegas's are `_mono.ogg` [observed]). Fallout 3's
  are taken to be `<name>_mono.mp3` beside the `.mp3` (`nvf_play::radio::receiver_file`
  tries `_mono.ogg`, then `_mono.mp3`, then the named file; commit 02b24776). No
  archive listing is recorded for it. The length of an `.mp3` is read from its frame
  headers [design: no decoder dependency] (`fnv-voice`'s `length`).

## 7. Known shipped-data quirks

[observed: Fallout 3 GOTY, as the contributor states in docs/design/fallout3-support.md;
no tool, method or date recorded, so each is awaiting confirmation]

- A small number of textures and ambient `.wav` files that records name are not in the
  archives.
- One reference into `Zeta.esm` (0x05003319) names no record.
- Two menu files have a `<hotrect>` closed by `</rect>`: `quest_added.xml` and
  `main_menu.xml`.

[design] F3Forever logs a warning for each and never changes the game's files.

## 8. What would settle the hypotheses

With a Fallout 3 GOTY install (read-only), in this order of value:

1. ~~`fnvtool esm decode` of Fallout3.esm's and BrokenSteel.esm's GMSTs: the condition
   settings, `fArmorRatingBase` / `Max`, `fMaxArmorRating`, `fVATSDamageToWeaponMult`,
   `iLevelUpSkillPointsBase` / `Interval`, `iLevelsPerPerk`, `iMaxCharacterLevel`,
   `fBookPerkBonus`.~~ **Done 2026-12-24 (#48)**: every EDID on this list, over both
   plugins, GOTY 1.7.0.4 (Steam). The values with their FormIDs and raw `DATA` bytes are in
   [combat-rules.md](combat-rules.md) §20.1 and §20.2. One correction came out of it —
   `fVATSDamageToWeaponMult` is **5.0**, not the 1.0 the code held.

   As this item says, it settles only what the masters set. Three of the list are **absent
   from both plugins**: `iLevelsPerPerk`, `fBookPerkBonus` and `iMaxCharacterLevel` (Broken
   Steel sets the last to 30, the base game nothing). For those the built-in default is what
   native Fallout 3 always uses, so they still need the running original or a documentation
   page — the scan sharpened that question rather than closing it.
2. The EDID of QUST 0x0001F388 and 0x00014E83, CELL 0x00028138 and REFR 0x00039562.
3. One save made by the original, for [save-files.md](save-files.md) §9.
4. The folders the game makes under `Documents\My Games` and `%LOCALAPPDATA%` (the write
   guard), and its `DLCList.txt` if it has one.
5. Archive listings (`fnvtool bsa list`) for the files of §4 to §6, with the date.
