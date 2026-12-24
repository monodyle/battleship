# Roadmap

Ranked list of pain points and missing parts. One item per turn, the top item first.
The four goals: (1) best strategy, proven with numbers; (2) fast answers for a live battle helper; (3) play a full game as a bot; (4) learn from the opponent.

## Open, ranked

1. **Use the memory when placing ships**: keep the fleet off the cells the opponent searches first.
2. **Random choice among near-equal cells** in real games, so a person cannot learn the bot's opening.
3. **Playouts** (from turn 9): for the few best cells, play sampled layouts to the end with `density` and take the cell with the fewest shots. Assumed budget: 20 ms per move, not measured.
4. Ship placement of the bot against a strong shooter.
5. **Faster recovery after a change of habit** (from turn 11): a second count of layouts that fades fast. Today the bot is about 0.9 shots worse for the first 5 games after a switch, level to game 50, and gains again only later (+1.2 shots in games 51 to 100).
- From playing against the bot (turn 6): `density` has no random choice, so the bot opens every game with the same shots (F5, E6, ...). A person can learn that order and keep ships off it. The bot needs a random choice among near-equal cells in real games.
- From playing: a fleet on the edges took `density` 60 shots. That is a habit the learning should catch.
- From playing at turn 10: the helper suggests the `density` cell and shows hit chances next to it (estimated early in the game, exact later). Now and then another cell has a higher chance, which a person may find odd. The help text explains it in two lines.
- From playing at turn 10: when no fleet fits, the helper cannot say which answer is wrong. It could test which single answer, when taken back, makes the board fit again.
- From playing at turn 10: `play` gives the person no hint. A `hint` command could run the helper on the person's shots.

## Done

| Turn | Kind | Item | Result |
|------|------|------|--------|
| 1 | build | Game engine with rule tests; check of the random layouts | 17 tests pass. The old one-by-one placement was biased: a centre cell held a ship 1.0 point too often (22.35% against 21.36%), a corner 0.6 point too rarely (7.43% against 8.00%). New layouts are uniform. Command: `battleship heatmap --samples 20000000 --seed 5`. |
| 2 | build | Strategy interface, `random`, `hunt`, `hunt-parity`, arena, `bench` command | 33 tests pass. Set A, 20,000 games: random 95.43 shots (theory 95.39), hunt 66.08, hunt-parity 61.14 (median 62; Berry reports 64 for his hunt/target with parity). All moves under 0.01 ms at p95. Command: `battleship bench --games 20000`. |
| 3 | improve (research turn 000) | Baseline of the simple strategies, no code change | 10,000 games: `hunt-parity` 61.06 shots on set A, 61.16 on set B. The benchmark repeats exactly. Smallest gain that can be kept: about 0.4 shots. |
| 4 | improve (research turn 001) | `density`: count where each ship afloat can lie, shoot the most likely cell (Berry's method) | KEEP. 61.06 -> 44.06 shots on set A, 61.16 -> 44.27 on set B (10,000 games each). 44.28 over 400,000 games. p95 per move 0.006 ms. |
| 5 | build | Battle helper: `battleship assist`. The person enters m, h, or s <ship> and gets the next shot; undo, board, new game, start from a list of shots | 49 tests pass (12 new). A full game through the helper works; the helper prints the think time of each answer, under 0.05 ms with `density`. Played as a user: see the new pain points in the list above. |
| 6 | build | Full game as a bot: `battleship play`. The bot places its ships, shoots, and answers shots. The person's fleet is random, typed in, or kept on paper (`--paper`) | 62 tests pass (13 new). In a paper game a wrong answer can be taken back with `u`. Two bots play the same game through the bot interface and through the arena, with the same winner. |
| 7 | build | Opponent memory: counts of where the opponent's ships lay and of the opponent's search order, one text file per opponent; `play --opponent NAME` loads and saves it | 74 tests pass (12 new). The memory is recorded and saved, and not used yet. Only a fleet the person chose is remembered, not one the program drew. |
| 8 | build | Learning benchmark: `battleship learn`. Eight simulated opponents (no habits, edges, centre, corner, favourites, scanner, density, switcher), series of 50 games, each series played with and without the memory from the same seeds | 83 tests pass (9 new). With the memory recorded and not used, the gain is exactly 0. Without learning, `density` needs 46.14 shots against the edges habit and 42.50 against the centre habit (44.37 with no habit; 400 series of 50 games). The simulated searchers need about 55 shots; the bot wins about 81% of the games against them. Review fixes: `none` has no parity habit, `centre` means near the middle, each kind has seeds of its own. |
| 9 | improve (research turn 002) | `posterior`: shoot the cell with the highest share of the full layouts that fit all answers (the method of C. Liam Brown's calculator) | DISCARD. 44.06 -> 44.36 shots on set A, 44.27 -> 44.48 on set B: 0.2 to 0.3 shots worse than `density`. The shares are right; exact shares finish a ship sooner and hunt longer. p95 per move 1.7 ms. The code stays for the helper (`some_layout_fits`, true hit chances) and for the learning (placement weights). 88 tests pass. |
| 10 | build | Battle helper, from the pain points of turn 5: hit chance of the suggested cell, the three next best cells, `c` for the chance of every cell, all cells of a sunk ship marked `#` when they are clear, and a warning when no fleet fits the answers. Played as a user again | 95 tests pass (6 new). The helper never suggests a cell that no fitting fleet uses: it then takes the most likely cell. Early in a game the chances are estimates from 2,000 drawn fleets, later they are exact counts. Single answers in the helper took 1 to 9 ms (few runs by the reviewer; the `posterior` benchmark of turn 9 has p95 1.7 ms). |
| 11 | improve (research turn 003) | The bot uses its memory when shooting: a map of where this opponent puts ships, fitted to the remembered layouts, weighs the places of each ship in `density`. Old games fade (`keep` 0.98) | KEEP. Gain over series of 50 games (set A / set B, 400 series): `edges` +0.68 / +0.64 shots, `centre` +1.31 / +1.35, `corner` +1.39 / +1.22, `favourites` +22.68 / +23.09. No habit: -0.02 / 0.00. `switcher`: -0.01 / +0.02 over the whole series, but -0.19 / -0.18 in the 25 games after the switch (about -0.9 in the first 5 of them, then level). p95 per move under 0.01 ms. 103 tests pass. |
| 12 | build | `battleship play --opponent NAME` plays the learning bot: it loads the memory of that name and shoots by it. After a paper game the person won, the person can type the fleet in, and it is checked against the answers of the game | 109 tests pass (6 new). The bot uses the memory only when the person lays the fleet out (`--fleet` or `--paper`), not when the program draws it. Played as a user: the same fleet six times in a row took the bot 62 shots in the first game, then 18, 17, 17, 17, 17 (one fleet, one person; the benchmark number for fixed layouts is in turn 11). |

## Sources

- Nick Berry, DataGenetics, "Battleship" (2011), http://www.datagenetics.com/blog/december32011/ : random shots (median 97), hunt/target with a stack, parity, and the probability density method (median 42 over 100 million games).
- C. Liam Brown, "Battleship Probability Calculator: Methodology", https://cliambrown.com/battleship/methodology.php : count all layouts that agree with the board, or sample them when there are too many; 30,093,975,536 layouts on an empty board; a learning mode that uses where players put ships.
