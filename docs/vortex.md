# Playing F3Forever with mods set up by Vortex

F3Forever reads the game's `Data` folder as Vortex leaves it: hard-linked and
symbolic-linked files and folders load like any other file. Two things differ from the
original game:

- **Turn the mods' plugins on in F3Forever too.** F3Forever keeps its own load order and
  does not read Vortex's. A plugin turned on in Vortex (Tale of Two Wastelands, for one) is
  off in F3Forever until you turn it on in the launcher's **Mods** page. Until then its
  archives are not loaded either. At start, F3Forever lists the plugins Vortex deployed
  that are off (`vfs: warning: ... are off in F3Forever's own load order`).
- **A mod that replaces the game's own archives.** When Vortex deployed a mod's copy of a
  base archive (`Fallout - Meshes.bsa` and the like, for example rewritten by a BSA tool
  installed as a mod), F3Forever says so at start and names the archive. If base-game
  models then show as error markers, disable that mod in Vortex and deploy again, or verify
  the game files in Steam.

Known good until #7951 is settled: set the same mods up in Mod Organizer 2
(docs/mod-organizer-2.md); players with TTW have confirmed that loads everything.

Nothing F3Forever does writes into the game folder or `Documents\My Games\FalloutNV`.
