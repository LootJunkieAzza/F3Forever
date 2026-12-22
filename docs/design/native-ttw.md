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
- [x] Select an installed wasteland at startup.
- [x] Save the departing world before travel and resume the destination's travel
  save for this playthrough. Covered by unit tests; not yet tried in a running game.

Stations, perks, dropboxes, follower limits and balance belong in a companion
Code Mod. The engine supplies no gameplay presets.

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

## Session handoff [design]

Desktop play resolves the enabled pair after standard game setup. Explicit
--data, Mod Organizer 2 and benchmark starts keep the selected single install.
With an invalid pair an ordinary start logs a warning and plays the primary game;
a start that names a game (--wasteland: travel, a chosen new game, a restart in
paired play) stops with the reason, so it never opens the other game. A home or
program folder that overlaps either install stops every start, and both installs
are registered as read-only as soon as the pair is known, used or not (#38). The
launcher registers every install its settings name the same way, so its own
writes (the home folder's move, updates, themes, downloads) are refused in both.
New game
offers both installs when pairing succeeds. A switch
starts the current executable with --wasteland and --playthrough. Travel also
passes --dual-passport for the checked passport in that playthrough. Import
restores progress and carries descriptor metadata forward. Ordinary restarts
(a load, the main menu, a setting) keep --wasteland and --playthrough, so they
come back in the same game, and drop only the passport and the one-shot banner.

Before travel the departing game is saved to its own travel save,
saves/dual/<id>/travel-fo3 or travel-fnv; the handoff waits until it is on disk,
and a save that cannot be made (not now, or failed) cancels the travel. The
destination goes on from its own travel save in that playthrough (--load), so its
world is kept; only its first visit starts a new game there.

The engine reserves the mod id engine-dual. Each mod may store 48 stash keys per
playthrough, keeping the complete listing below 4096 bytes [design].

API 0.3 mods with interop.call, game.read and save can call engine-dual through
mod_interop.call_mod during paired play. Empty travel queues a switch to the
other installation. Empty stash_open lists the caller's key=count lines.
stash_read takes a save-safe key and stash_write takes key=count (unsigned,
zero removes). Counts are mod-owned metadata in saves/dual/<id>/stash.json.
An invalid file blocks updates. The mod supplies inventory semantics and UI.
lookup accepts an EditorID and returns the current runtime form number as
decimal text. Never persist that number as a portable identifier.

## Launcher [design]

The launcher edits only the DualWasteland section in F3Forever.ini. Detection
fills candidate paths on request. Saving preserves Game / Path. Enabled stays
off until explicitly selected. The active choice selects the default game.
The plugin tabs operate independently of that choice and use per-game files
only when pairing is enabled. No in-game settings rows are registered.

Single-game FO3 now uses add_new_for with its own game kind during launcher
discovery so its master is activated when first listed. Optional plugins
remain inactive. Single-game lists still use plugins.txt.
