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
