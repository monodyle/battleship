# Roadmap

Ranked list of pain points and missing parts. One item per turn, the top item first.
The four goals: (1) best strategy, proven with numbers; (2) fast answers for a live battle helper; (3) play a full game as a bot; (4) learn from the opponent.

## Open, ranked

1. **Probability strategy.** Count where the ships still afloat can lie, shoot the most likely cell. Known to be far better than hunt/target (Berry: median 42 against 64 for hunt/target with parity).
2. **Posterior over whole layouts.** Count or sample layouts that agree with every hit, miss, and sunk ship. C. Liam Brown's calculator does this.
3. **Battle helper.** The person enters each result and gets the next shot. (goal 2)
4. **Full game as a bot**: place ships, shoot, answer shots, in the terminal. (goal 3)
5. **Opponent memory**: where the opponent places ships and shoots, saved between games. (goal 4)
6. **Use the memory**: a prior for shooting, and ship placement away from the opponent's early shots. Measure the gain and the guards.
7. Speed of one move at p95, in each phase of the game.
8. Ship placement of the bot against a strong shooter.
- Later, for the battle helper: `Knowledge::record` catches plain slips only. An answer that no layout fits (found by the turn 2 review) must be caught by the layout search and reported to the person.

## Done

| Turn | Kind | Item | Result |
|------|------|------|--------|
| 1 | build | Game engine with rule tests; check of the random layouts | 17 tests pass. The old one-by-one placement was biased: a centre cell held a ship 1.0 point too often (22.35% against 21.36%), a corner 0.6 point too rarely (7.43% against 8.00%). New layouts are uniform. Command: `battleship heatmap --samples 20000000 --seed 5`. |
| 2 | build | Strategy interface, `random`, `hunt`, `hunt-parity`, arena, `bench` command | 33 tests pass. Set A, 20,000 games: random 95.43 shots (theory 95.39), hunt 66.08, hunt-parity 61.14 (median 62; Berry reports 64 for his hunt/target with parity). All moves under 0.01 ms at p95. Command: `battleship bench --games 20000`. |
| 3 | improve (research turn 000) | Baseline of the simple strategies, no code change | 10,000 games: `hunt-parity` 61.06 shots on set A, 61.16 on set B. The benchmark repeats exactly. Smallest gain that can be kept: about 0.4 shots. |

## Sources

- Nick Berry, DataGenetics, "Battleship" (2011), http://www.datagenetics.com/blog/december32011/ : random shots (median 97), hunt/target with a stack, parity, and the probability density method (median 42 over 100 million games).
- C. Liam Brown, "Battleship Probability Calculator: Methodology", https://cliambrown.com/battleship/methodology.php : count all layouts that agree with the board, or sample them when there are too many; 30,093,975,536 layouts on an empty board; a learning mode that uses where players put ships.
