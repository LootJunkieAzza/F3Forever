# Fallout 3 GOTY resource and radio evidence

- [observed: Fallout 3 GOTY, Fallout - Meshes.bsa directory listing]
  `wasteland.level4.x-4.y-8.postapocalypse.nif` and
  `wasteland.level4.x0.y-8.postapocalypse.nif` are present.
- [observed: Fallout 3 GOTY, Fallout - Misc.bsa XML inspection]
  `menus/main/inventory_menu.xml` lacks `IM_ModButton`. In
  `menus/prefabs/inventory/item_stats_display.xml`, `DPSInfo` carries damage
  and `DamageResistInfo` carries DR. There is no `DAMInfo` or `DamageThresholdInfo`.
  `menus/main/map_menu.xml` lacks `MM_ButtonY` and `MM_ChallengeList`.
  `menus/main/stats_menu.xml` omits `stats_drbag_button`, Hardcore needs and
  the New Vegas reputation tiles.
- [observed: Fallout 3 GOTY, Anchorage.esm placed reference record]
  `DLC02OutcastRadioSignalREF` (0x010013FE with Anchorage in slot 01) starts disabled.
  [hypothesis] `DLC02OA1QuestScript` may request a conversation before Vault 101
  exit. The record does not establish runtime timing.
- [design] Both games discard new and pending StartRadioConversation requests
  on disabled transmitters. Continuous programmes retain their own broadcast flag.
