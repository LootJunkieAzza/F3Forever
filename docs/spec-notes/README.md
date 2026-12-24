# Spec notes

Plain-language descriptions of the games' file formats and behaviour. Code is written
from these notes (CONTRIBUTING.md, "Clean-room rules"). Every factual claim is tagged
`[documented]` (source cited), `[observed]` (how it was read or measured) or
`[hypothesis]`; a choice of our own is `[design]`.

## Where the notes come from

F3Forever starts from NVForever at commit `9483c5b0` (2026-12-18), and almost every note
here was written there, about *Fallout: New Vegas*.

- **An observation dated before 2026-12-19 was made with NVForever**, on New Vegas data
  (or New Vegas with Tale of Two Wastelands where the note says so), even where the text
  now reads "F3Forever" or `f3forever`: the program's name was changed throughout when the
  project was split off. The evidence is unchanged.
- **Issue numbers above #1000** are in
  [NVForever's tracker](https://github.com/LootJunkieAzza/NVForever/issues).
- **A note says "New Vegas" unless it says "Fallout 3".** A fact observed in New Vegas is
  not thereby a fact about Fallout 3. Fallout 3 facts are in sections headed "Fallout 3"
  and are indexed in [fallout3-support.md](fallout3-support.md).
- **There is no capture tool for the running Fallout 3 yet** (the capture plugin runs on
  xNVSE, in New Vegas only; the parity lab's goldens are New Vegas 1.4.0.525). A Fallout 3
  fact is `[documented]`, `[observed]` in the data files (say the tool, the edition and
  the record), or `[hypothesis]`.
- **Observations from a mod's data files are about that mod, not the base game (#51).**
  A player's lawfully installed mod (such as *Tale of Two Wastelands* 3.4) may be read as
  data to describe what that mod's load order does, tagged `[observed: <mod name and
  version>, <tool>, <date>]` with the record FormID/EditorID. Because mods edit records,
  add fixes and shift load-order indices, a mod-data observation is never taken as a fact
  about unmodified *Fallout 3* or *Fallout: New Vegas* masters without checking the
  unmodified base game's masters directly; until verified there, any claim about the
  original game stays `[hypothesis]`.
