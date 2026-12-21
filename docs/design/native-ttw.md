# F3Forever dual-wasteland foundation

[design] These are opt-in library interfaces. Single-game sessions keep their
ordinary plugin list and literal asset paths.

- [x] Parse and persist [DualWasteland]. Enabled defaults to false. Fallout3Path
  and FalloutNVPath select read-only roots. ActiveWasteland accepts fo3 or fnv
  and defaults to the primary install when available.
- [x] Validate the pair, register write guards and isolate plugin synchronization
  in plugins-fo3.txt and plugins-fnv.txt.
- [x] Mount secondary archives below primary archives and loose files. Explicit
  crossgame paths are available only after a fallback archive mounts.
- [ ] Connect session selection to startup and travel.

Stations, perks, dropboxes, follower limits and balance belong in a companion
Code Mod. The engine supplies no gameplay presets or travel commands here.

## Paired saves [design]

- [x] CharacterPassport reads and writes saves/dual/<id>/passport.json under
  the engine home. It carries permanent attributes, skill point allocations,
  level, XP, item descriptors and companion metadata. The caller supplies
  portable keys and resolves them against the destination installation.
- [x] A paired player marker selects the half-open portable form range
  0xFE7D_0000..0xFE7D_F000 for remapping and temporary handle allocation.
  Ordinary saves omit the marker and retain the original allocation range.
- [x] A resolved transferred teammate can use a session-local wheel state.
  A missing aggression switch preserves combat behavior. A failed conversation
  does not open dialogue. The caller rebinds transfers after loading.
- [ ] Automatic traversal, record matching and item creation are outside this stage.
