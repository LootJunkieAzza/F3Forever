# Classic dialogue frame

`classic.png` is the project's own drawing: flat colours, lines and the word TRADE, made by
`make_classic.py` in this folder. It replaced an earlier, generated picture on 2026-12-22
(#45), which looked too much like the dialogue screen of the first Fallout games to ship.
Nothing in it is extracted or derived from a game or a mod. It is under the repository's
licence (`GPL-3.0-or-later`).

It is the bundled 1774×887 (2:1) blank frame; its openings are where
`dialogue_touch/classic.rs` (`WIDE`) expects them. Its SHA-256 is
`7ca7a7ef2c06be3bfd26bab0353009dadd2920beaf700c7c20e48de3fdde240b`
(CI checks it: `.github/workflows/game-data-guard.yml`).
The live world, text and controls are rendered separately by the Classic dialogue presenter.
A player's own picture can replace it: `Textures/Interface/F3Forever/Dialogue/classic.png`.
