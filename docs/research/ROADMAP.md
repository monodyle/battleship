# Roadmap

Ranked list of pain points and missing parts. One item per turn, the top item first.
The four goals: (1) best strategy, proven with numbers; (2) fast answers for a live battle helper; (3) play a full game as a bot; (4) learn from the opponent.

## Open, ranked

1. **Posterior over whole layouts.** Count or sample layouts that agree with every hit, miss, and sunk ship. C. Liam Brown's calculator does this.
2. **Use the memory**: a prior for shooting, and ship placement away from the opponent's early shots. Measure the gain and the guards.
3. Speed of one move at p95, in each phase of the game.
4. Ship placement of the bot against a strong shooter.
- From the review of turn 7: on paper the bot learns a layout only when it wins, so hard layouts are counted too rarely. When the person wins, offer to type the fleet in.
- From playing against the bot (turn 6): `density` has no random choice, so the bot opens every game with the same shots (F5, E6, ...). A person can learn that order and keep ships off it. The bot needs a random choice among near-equal cells in real games.
- From playing the helper as a user (turn 5): it shows one cell and no reason. Show the chance of a hit, and the next best cells for when the person wants another shot.
- From playing: the board marks the sinking shot only. Mark all cells of a sunk ship when they are clear.
- From playing: a fleet on the edges took `density` 60 shots. That is a habit the learning should catch.
- From the review of turn 4: `density` can advise a cell that no ship can hold late in a game. The full-layout strategy must replace it as the default of the helper.
- Later, for the battle helper: `Knowledge::record` catches plain slips only. An answer that no layout fits (found by the turn 2 review) must be caught by the layout search and reported to the person.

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

## Sources

- Nick Berry, DataGenetics, "Battleship" (2011), http://www.datagenetics.com/blog/december32011/ : random shots (median 97), hunt/target with a stack, parity, and the probability density method (median 42 over 100 million games).
- C. Liam Brown, "Battleship Probability Calculator: Methodology", https://cliambrown.com/battleship/methodology.php : count all layouts that agree with the board, or sample them when there are too many; 30,093,975,536 layouts on an empty board; a learning mode that uses where players put ships.
