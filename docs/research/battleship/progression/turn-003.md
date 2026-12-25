# Turn 003: shoot where this opponent put ships before

- Topic: learning (Topic 2), shooting only
- Date: 2026-12-24 (UTC)
- Branch: `research/turn-003`
- Base commit: `b79461a3c0127fbd98ea00f3a4bd8ef3631ec2d3`
- Worktree: `/home/user/worktrees/turn-003`
- Code change: `density` with a weight per placement, weights from the memory (`src/habits.rs`), see `turn-003.patch`
- Result: **keep**. Mean gain over `edges`, `centre`, `corner`, `favourites`: +6.52 shots on set A, +6.58 on set B. `none`: -0.02 / +0.00

`favourites` makes most of that mean. The mean over the three soft habits alone is +1.13 +-0.04 (set A) and +1.07 +-0.04 (set B).

## What I did

The edit:

- `src/habits.rs` (new): `placement_weights(&Memory) -> Option<[Vec<f64>; 5]>`.
- `src/strategy/density.rs`: `Density::with_weights`. A placement counts with its weight, times the old factor 6 per open hit. Without weights nothing changes.
- `src/learner.rs`: `Learner::shooter` uses the weights when `use_layouts` is on. `LearnConfig::ON.keep` goes from 1.0 to 0.98. `place` is untouched.
- `src/strategy/posterior.rs`: the fault of `with_weights` is fixed (below). The learner does not use this shooter.
- `src/lib.rs`: the new module.
- `tests/habits.rs` (new, 6 tests and one ignored speed measurement), two new unit tests in `posterior.rs`. No existing test changed.

How a memory becomes weights:

1. The start is the chance of each placement for an opponent without habits. It is not flat: ships of a uniform layout keep out of each other's way. It is approximated from the room that a placement leaves to each other ship.
2. **Taste.** A smooth map over the board (cosine waves, 0 to 4 half waves per side, 24 numbers) gives each cell a value. A placement gets `exp(sum over its cells)`. One map serves all ships, so 50 games give 250 ship places for 24 numbers. A prior pulls the numbers to 0, and harder for fine waves. The fit is Newton's method.
3. The map is fitted for three sizes of taste (0.05, 0.1, 0.2). The evidence of each against "no taste" (Laplace's method, first belief 0.5) says how much each counts. This is how the weight leans on "no habit" first and on the counts later.
4. **Favourites.** An opponent who repeats places uses an old one with chance `n / (n + alpha)`, for alpha 1, 4, 16, first belief 0.02 each. The repeats seen so far decide the belief.
5. **Gate.** If the belief in a taste and the belief in favourites are both under 0.35, the result is `None` and the bot plays plain `density`, shot for shot.
6. The weight is the learned chance divided by the start chance of step 1.

The code knows nothing of the names or rules of the simulated opponents. The model family (smooth taste, exact repeats) does suit them, so real people may give smaller gains.

`Posterior::with_weights`, the known fault: placements of weight 0 now leave the lists. When the draws overlap too often, a second way of drawing (`draw_in_order`) takes over in place of the full count: each ship is drawn from the places still free, with a factor that corrects the bias. It takes a fixed number of tries. The path without weights is the same as before.

Final commands:

```
cargo test --release
./target/release/battleship learn --set A --series 400 --no-shots
./target/release/battleship learn --set B --series 400 --no-shots
./target/release/battleship bench --games 10000 --set A --strategies density,posterior
cargo test --release --test habits speed_of_the_learner -- --ignored --nocapture --test-threads 1
```

Set B ran once. After it only a comment in a unit test of `posterior.rs` changed.

## Output

### Set A, 400 series

```
Learning benchmark: 400 series of 50 games per opponent, seed set A
opponent     bot shots: no -> yes         gain +-se |  opp shots: no -> yes         gain +-se |     wins: no -> yes      gain +-se
none            44.37 ->    44.39    -0.02 +-0.01   |     54.96 ->    54.96    +0.00 +-0.00   |    80.9% ->   80.8%   -0.1 +-0.1  
edges           46.14 ->    45.46    +0.68 +-0.07   |     55.12 ->    55.12    +0.00 +-0.00   |    77.8% ->   79.0%   +1.2 +-0.3  
centre          42.50 ->    41.19    +1.31 +-0.08   |     55.05 ->    55.05    +0.00 +-0.00   |    84.0% ->   86.1%   +2.1 +-0.3  
corner          44.65 ->    43.26    +1.39 +-0.08   |     55.23 ->    55.23    +0.00 +-0.00   |    81.3% ->   83.1%   +1.8 +-0.3  
favourites      44.39 ->    21.71   +22.68 +-0.25   |     55.14 ->    55.14    +0.00 +-0.00   |    80.7% ->   98.5%  +17.8 +-0.7  
scanner         44.34 ->    44.35    -0.00 +-0.01   |     55.15 ->    55.15    +0.00 +-0.00   |    81.2% ->   81.2%   -0.0 +-0.0  
density         44.26 ->    44.27    -0.01 +-0.01   |     44.33 ->    44.33    +0.00 +-0.00   |    50.4% ->   50.3%   -0.0 +-0.1  
switcher        44.27 ->    44.29    -0.01 +-0.04   |     55.06 ->    55.06    +0.00 +-0.00   |    80.9% ->   80.9%   -0.0 +-0.2  

Second half of each series only (games 26 to 50), where the memory is fuller.
none            44.47 ->    44.47    +0.00 +-0.00   |     55.00 ->    55.00    +0.00 +-0.00   |    80.7% ->   80.7%   +0.0 +-0.0  
edges           46.08 ->    45.06    +1.02 +-0.11   |     55.16 ->    55.16    +0.00 +-0.00   |    77.8% ->   79.5%   +1.7 +-0.4  
centre          42.53 ->    40.77    +1.76 +-0.12   |     55.02 ->    55.02    +0.00 +-0.00   |    84.0% ->   86.6%   +2.6 +-0.4  
corner          44.71 ->    43.07    +1.64 +-0.13   |     55.25 ->    55.25    +0.00 +-0.00   |    81.0% ->   83.2%   +2.2 +-0.4  
favourites      44.36 ->    19.88   +24.48 +-0.27   |     55.13 ->    55.13    +0.00 +-0.00   |    81.0% ->  100.0%  +19.0 +-0.7  
scanner         44.43 ->    44.43    +0.00 +-0.00   |     55.13 ->    55.13    +0.00 +-0.00   |    81.2% ->   81.2%   +0.0 +-0.0  
density         44.27 ->    44.27    +0.00 +-0.00   |     44.26 ->    44.26    +0.00 +-0.00   |    49.9% ->   49.9%   +0.0 +-0.0  
switcher        42.45 ->    42.64    -0.19 +-0.04   |     55.13 ->    55.13    +0.00 +-0.00   |    84.3% ->   84.0%   -0.3 +-0.1  
```

### Set B, 400 series

```
Learning benchmark: 400 series of 50 games per opponent, seed set B
opponent     bot shots: no -> yes         gain +-se |  opp shots: no -> yes         gain +-se |     wins: no -> yes      gain +-se
none            44.15 ->    44.15    +0.00 +-0.01   |     55.05 ->    55.05    +0.00 +-0.00   |    81.3% ->   81.3%   +0.0 +-0.1  
edges           46.16 ->    45.52    +0.64 +-0.07   |     55.15 ->    55.15    +0.00 +-0.00   |    77.9% ->   79.0%   +1.0 +-0.3  
centre          42.45 ->    41.10    +1.35 +-0.08   |     55.09 ->    55.09    +0.00 +-0.00   |    83.9% ->   86.2%   +2.3 +-0.3  
corner          44.48 ->    43.27    +1.22 +-0.08   |     55.18 ->    55.18    +0.00 +-0.00   |    81.2% ->   82.7%   +1.4 +-0.3  
favourites      44.87 ->    21.77   +23.09 +-0.24   |     55.12 ->    55.12    +0.00 +-0.00   |    80.3% ->   98.6%  +18.3 +-0.6  
scanner         44.33 ->    44.34    -0.01 +-0.01   |     55.06 ->    55.06    +0.00 +-0.00   |    81.1% ->   81.1%   +0.0 +-0.1  
density         44.32 ->    44.32    +0.00 +-0.01   |     44.25 ->    44.25    +0.00 +-0.00   |    50.0% ->   50.0%   +0.1 +-0.1  
switcher        44.31 ->    44.29    +0.02 +-0.04   |     55.09 ->    55.09    +0.00 +-0.00   |    80.7% ->   80.4%   -0.3 +-0.2  

Second half of each series only (games 26 to 50), where the memory is fuller.
none            44.11 ->    44.11    -0.00 +-0.00   |     54.94 ->    54.94    +0.00 +-0.00   |    81.2% ->   81.2%   +0.0 +-0.0  
edges           46.19 ->    45.18    +1.01 +-0.11   |     55.09 ->    55.09    +0.00 +-0.00   |    77.8% ->   79.4%   +1.6 +-0.4  
centre          42.50 ->    40.53    +1.97 +-0.12   |     55.11 ->    55.11    +0.00 +-0.00   |    84.4% ->   87.4%   +3.0 +-0.4  
corner          44.48 ->    43.13    +1.35 +-0.12   |     55.17 ->    55.17    +0.00 +-0.00   |    81.0% ->   82.5%   +1.4 +-0.4  
favourites      44.90 ->    19.92   +24.98 +-0.25   |     55.08 ->    55.08    +0.00 +-0.00   |    80.0% ->  100.0%  +19.9 +-0.7  
scanner         44.39 ->    44.38    +0.00 +-0.00   |     55.02 ->    55.02    +0.00 +-0.00   |    80.9% ->   80.8%   -0.0 +-0.0  
density         44.27 ->    44.28    -0.00 +-0.00   |     44.17 ->    44.17    +0.00 +-0.00   |    50.0% ->   49.9%   -0.0 +-0.0  
switcher        42.61 ->    42.79    -0.18 +-0.04   |     55.10 ->    55.10    +0.00 +-0.00   |    83.6% ->   83.1%   -0.5 +-0.1  
```

### Speed of the shooter with weights, one thread

Load 0.73 before the run, 15 GB free. 160 series of 50 games over all 8 opponents; the moves are those of the 3,981 games in which the bot had weights.

```
reading the memory   n    8000  p95      1.7ms  max      5.4ms
shots 1-15           n   59715  p95      4.7µs  max      1.9ms
shots 16-40          n   74671  p95      3.2µs  max    167.4µs
shots 41+            n   16848  p95      1.8µs  max     25.5µs
```

"Reading the memory" is `Learner::shooter`. It runs once per game, before the first shot.

`Posterior::with_weights` on an empty board (timed test, limit 100 ms in a release build):

```
packed, the rest 0: C5 after 5.14536ms
packed, the rest 1e-3: A3 after 9.352549ms
packed, the rest 1e-9: C5 after 9.996481ms
one place per ship: F5 after 43.915µs
every second place 0: E6 after 1.541992ms
all 0: F5 after 6.211µs
```

"Packed" means nearly all weight in the 5x5 corner at A1. In "one place per ship" the places overlap, so no layout has weight and `density` answers.

### Plain benchmark, 10,000 games, set A

```
strategy    games    mean   +-se  median    p95  worst 5%   max  illegal
density     10000   44.06   0.09      44     60     62.20    69        0
posterior   10000   44.36   0.09      44     61     63.14    70        0
posterior   +0.299 +-0.104 (z = +2.9)
```

Same as before the change.

### Tests

`cargo test --release`: 97 passed, 0 failed, 1 ignored (the speed measurement).

## Improvement and guards

| | set A | set B | needed |
|---|---|---|---|
| mean gain of the four | +6.52 +-0.07 (z 91) | +6.58 +-0.07 (z 96) | z above 3 / 2 |
| lowest of the four (`edges`) | +0.68 +-0.07 | +0.64 +-0.07 | not below -2 se |
| guard 1: `none` | -0.02 +-0.01 | +0.00 +-0.01 | -0.10 |
| guard 1: `scanner` | -0.00 +-0.01 | -0.01 +-0.01 | -0.10 |
| guard 1: `density` | -0.01 +-0.01 | +0.00 +-0.01 | -0.10 |
| guard 2: `switcher`, whole series | -0.01 +-0.04 | +0.02 +-0.04 | -0.10 |
| `switcher`, games 26 to 50 | -0.19 +-0.04 | -0.18 +-0.04 | report |

The standard error of a mean of four is computed from the four rounded errors in the tables; the opponents have independent seeds.

- Guard 3: tests pass. The benchmark `learn` has no `illegal` column; tests assert 0 illegal shots for the learner on all 8 opponents (960 games) and in the 8,000 games of the speed run.
- Guard 4: p95 under 0.01 ms per move, max 1.9 ms.
- Guard 5: 44.06 and 44.36, unchanged.
- "opp shots" are equal in both arms for all opponents on both sets.

Recovery after the switch, from the trial program with the final settings (200 series, set A), gain per 5 games:

| games 26-30 | 31-35 | 36-40 | 41-45 | 46-50 |
|---|---|---|---|---|
| -0.92 +-0.25 | +0.08 +-0.06 | +0.01 +-0.01 | -0.02 +-0.02 | -0.04 +-0.04 |

So the loss is over after about 5 games. The bot then plays as without a memory: old and new layouts cancel, and the gate is shut. It has not learned the new habit by game 50. In series of 100 games (200 series, set A) the gain in games 51 to 100 is +1.26 +-0.09.

## What I tried and dropped

All on set A with a trial program (bot shots only, same seeds as `learn`). It lies in the ignored `logs/` folder of the worktree and cannot be re-run from the repo. Unless noted: 100 series, standard error 0.13 to 0.18 per number where weights are in use. Differences under about 0.2 here are not proof; the final 400-series tables are.

| Variant | none | edges | centre | corner | switcher |
|---|---|---|---|---|---|
| taste always trusted, no evidence, size 0.3, 15 numbers | -0.62 | +0.73 | +1.13 | +1.02 | -1.57 |
| the same, size 0.1 | -0.38 | +1.17 | +1.51 | +1.43 | -1.31 |
| the same, size 0.1, `keep` 0.9 | -0.26 | +0.83 | +1.38 | +1.45 | +0.07 |
| evidence, no gate, 15 numbers, `keep` 1 | -0.00 | +0.89 | +1.56 | +1.58 | -0.15 |
| evidence and gate 0.5, 15 numbers, `keep` 1 | -0.02 | +0.69 | +1.45 | +1.32 | -0.11 |
| evidence and gate 0.35, 8 numbers, `keep` 1 | -0.02 | +0.57 | +1.63 | +1.39 | -0.10 |
| evidence and gate 0.35, 24 numbers, `keep` 1 | -0.03 | +1.06 | +1.51 | +1.47 | -0.27 |
| 24 numbers, gate 0.35, `keep` 0.98, 200 series (**final**) | -0.02 | +0.67 | +1.39 | +1.50 | -0.03 |
| 24 numbers, gate 0.35, `keep` 0.97, 200 series | -0.03 | +0.47 | +1.34 | +1.38 | +0.01 |
| 24 numbers, gate 0.5, `keep` 0.98, 200 series | -0.00 | +0.57 | +1.34 | +1.42 | -0.09 |

- **Trust without evidence** fails guards 1 and 2: weights from noise cost shots against `none`, and old counts mislead after a switch.
- **`keep`**: 1.0 is a little better for a steady `edges` but costs 0.27 on `switcher`; 0.97 and lower eat the gain on `edges`. 0.98 is the balance. An old game counts half after 34 games.
- **Forgetting when a layout contradicts the taste** (a chance of change per game, prior 0.01 / 0.03 / 0.1): `switcher` -0.18 / -0.03 / -0.00, `edges` +1.02 / +0.75 / +0.11. The same trade as `keep` with more code. One layout says too little about a soft habit.
- **`posterior` with the same weights** instead of `density`, 60 series, paired against weighted `density`: edges -0.16 +-0.17, centre -0.13 +-0.14, corner -0.12 +-0.13, favourites -0.01 +-0.05. No sign that it is better, it is never ahead, and the four opponents took 87 s against 5 s. `density` it is.

## Verdict

Keep. The gain is far above the bar on both sets, every single opponent with a placing habit gains, and all guards pass.

Points for the review:

- The mean of the four is mostly `favourites`. Judge the soft habits by their own +1.1.
- The gate (0.35) is under the first belief (0.5), so after one game the bot often has weights already. They are weak except on the spots just seen. The cost against `none` falls in games 2 to 10 (-0.14 +-0.10 per game there, 200 series) and is 0 later. My first version of the test wrongly expected no weights after one game, and a first cap of 5 on the highest weight was too tight (5.7 seen); the test now asks for no made-up habit from 20 games on, and for weights between 0.4 and 8 after one game.
- `keep` 0.98 also fades the memory of the opponent's shots. That has no effect today, but the placement turn should know it.
- `battleship play` does not use the `Learner`. The learning reaches a person only when the game and the helper take their shooter from it and fade the memory as `Learner::observe` does.

## Checkpoint state

- Committed: `turn-003.md`, `turn-003.patch`.
- Uncommitted: `src/habits.rs`, `src/learner.rs`, `src/lib.rs`, `src/strategy/density.rs`, `src/strategy/posterior.rs`, `tests/habits.rs` (all in the patch). Trial scripts in the ignored `logs/`.

## Next step

The placement of the bot's own ships (`use_shots`, `Learner::place`), as planned: `scanner` has the same search order in every game, and nothing uses it yet.

For the shooting, the best remaining lever is the recovery: a second set of layout counts that fades fast (for example `keep` 0.85), with the evidence deciding between the two. The numbers for it: `switcher` gains nothing from game 31 to 50, while a new opponent with the `centre` habit already gains about 1.3 shots in games 11 to 25. Its cost is a new version of the memory file.

## Resume note

If the turn is interrupted: `git apply docs/research/battleship/progression/turn-003.patch` on the base commit (the worktree has it applied already), `cargo test --release`, then the set A command.

## Orchestrator review

Ruling: **KEEP**. The patch is applied on the branch.

Checked:

- I applied the patch and ran `cargo test --release`: 103 pass (95 before).
- I ran the set B command myself on the branch (`learn --set B --series 400 --no-shots`): the same table as reported, number for number. The "opp shots" columns are equal in both arms, so only the shooting changed.
- The plain benchmark did not move: `density` 44.06, `posterior` 44.36 on set A.
- The choice of the parameters (24 numbers, gate 0.35, `keep` 0.98) was made on set A. Set B ran once and agrees.

Corrected interpretation:

- The headline "mean gain +6.5 shots" is carried by `favourites` (+23). That opponent repeats three exact layouts, which is the easiest habit there is. The honest summary is two numbers: about 1.1 shots against soft habits (0.6 to 1.4), and about 23 against exact repeats.
- Guard 2 passes as I wrote it (whole series of `switcher`: -0.01 and +0.02). But in the 25 games after the switch the bot is 0.18 to 0.19 shots worse than a bot without memory (4 standard errors, both sets), and by game 50 it has not learned the new habit. The loss sits in the first 5 games after the switch (about -0.9 shots per game); after that the bot plays level to game 50. In longer series it gains again: +1.26 +-0.09 in games 51 to 100 (above), and the fresh reviewer measured +1.16 +-0.07 (A) and +1.21 +-0.07 (B) with 400 series of 100 games. So against an opponent who changes habits the bot loses a little at first, plays level for some 20 games, and gains later. The slow recovery is a limit to report, and the next lever for the shooting (a fast-fading second count).
- The table "What I tried and dropped" comes from a trial program outside the repo, at 100 to 200 series. It guided the choice; it is not evidence for the final numbers.

Open: `battleship play` does not use the learner yet, so a person does not meet the learning bot. That is the next build item.
