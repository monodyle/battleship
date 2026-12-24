# Turn 002: full layouts, greedy

- Topic: strength of the shooting strategy
- Date: 2026-12-24 (UTC)
- Branch: `research/turn-002`
- Base commit: `33bb1c85f6847b6d05d9e6b8b1551faa34bd0717`
- Worktree: `/home/user/worktrees/turn-002`
- Code change: new strategy `posterior`, see `turn-002.patch`
- Result: **discard**. The exact chances are right, but shooting the highest one needs more shots than `density`: 44.06 -> 44.36 on set A, 44.27 -> 44.48 on set B

## What I did

The edit:

- `src/strategy/posterior.rs` (new): the strategy, `some_layout_fits`, and one unit test.
- `src/strategy/mod.rs`: the module, the exports, and the entry `posterior`.
- `tests/strategies.rs`: four new tests, one helper, two changed import lines. No existing test changed.

How the shares are found:

1. For each ship, list the placements that fit the answers on its own. A sunk ship lies on its sinking cell and on cells hit before it. A ship afloat has at least one cell that is not hit. The lists are bit sets, and a table made once per process says which placements of two ships overlap.
2. Cover the hits in every possible way: take the open hit with the fewest ways to cover it, try each ship and placement on it, repeat. Each way ("cover") leaves some ships that lie on open cells only. Every layout belongs to exactly one cover.
3. Estimate the steps of a full count. Up to 400,000 steps, count all layouts. The counts are whole numbers, so ties are exact.
4. Above that, draw 2,000 layouts, each with the same chance: draw a cover by its weight, draw the free ships one by one without looking at the others, and drop the draw if two ships overlap.
5. Each drawn layout is spread out: for each ship, all places it could take while the other four stay share its count. This is far less noisy than counting the drawn layouts themselves.
6. The seed is made from the placement lists and the hits, so the same position gives the same shot. The seed of the strategy is not used.
7. Tie rule of `density` (row + column odd, then first cell). On drawn shares, cells within 0.005 of the best count as tied. The reason is under "What I tried and dropped".

For the helper and for later turns:

- `some_layout_fits(&Knowledge) -> bool`: false means one of the answers must be wrong.
- `Posterior::chances(&Knowledge) -> Option<[f64; 100]>`: the chance of a ship in each cell, `None` if no layout fits.
- `Posterior::with_weights([Vec<f64>; 5])`: one weight per placement, in the order of `placements(10, 10, len)`. It costs nothing when unused. With weights the full count is slower, so its step estimate is multiplied by 10 and drawing starts sooner. I did not time it.
- If no layout fits, `density` picks the shot.

Final commands:

```
cargo test --release
./target/release/battleship bench --games 10000 --set A --strategies density,posterior --dump logs/finalA.csv
./target/release/battleship bench --games 10000 --set B --strategies density,posterior --dump logs/finalB.csv
./target/release/battleship bench --games 5000 --set A --threads 1 --strategies density,posterior --dump logs/speed.csv
```

Set B ran once, on the final code.

## Output

### Set A, 10,000 games, 4 threads

```
Benchmark: 10000 games, seed set A, 4 threads
Every strategy shoots at the same 10000 hidden fleets.

density: 0.4 s
posterior: 42.4 s
Strength: shots to sink the whole fleet (lower is better)
strategy    games    mean   +-se  median    p95  worst 5%   max  illegal
density     10000   44.06   0.09      44     60     62.20    69        0
posterior   10000   44.36   0.09      44     61     63.14    70        0
  p95: at least 95% of the games took this many shots or fewer. worst 5%: mean of the slowest 5% of the games.

Same boards, game by game, against density: mean difference in shots
posterior   +0.299 +-0.104 (z = +2.9)

Win rate in full games (row against column, own random fleet each, first move in turn)
            density posterior
density           -     50.5%
posterior     48.5%         -
  standard error of a win rate: at most 0.5 points

Speed: time for one move in milliseconds (target: p95 under 100 in every phase)
strategy  | shots 1-15                 | shots 16-40                | shots 41+                 
          |   median      p95      max |   median      p95      max |   median      p95      max
density   |   0.0040   0.0067   0.4127 |   0.0023   0.0041   0.7797 |   0.0016   0.0027   1.5047
posterior |   0.9309   1.5497  16.8797 |   0.0050   0.3228  14.3329 |   0.0032   0.0050   0.4658
```

SHA-256 of the dump: `04833b2b03c5ceffe38193520dfd1b3f4f187652d19aca92d4aa9f0f9005e3f6`.

### Set B, 10,000 games, 4 threads

```
Benchmark: 10000 games, seed set B, 4 threads
Every strategy shoots at the same 10000 hidden fleets.

density: 0.4 s
posterior: 44.6 s
Strength: shots to sink the whole fleet (lower is better)
strategy    games    mean   +-se  median    p95  worst 5%   max  illegal
density     10000   44.27   0.09      44     60     62.33    70        0
posterior   10000   44.48   0.09      44     61     63.39    70        0
  p95: at least 95% of the games took this many shots or fewer. worst 5%: mean of the slowest 5% of the games.

Same boards, game by game, against density: mean difference in shots
posterior   +0.203 +-0.103 (z = +2.0)

Win rate in full games (row against column, own random fleet each, first move in turn)
            density posterior
density           -     49.9%
posterior     49.7%         -
  standard error of a win rate: at most 0.5 points

Speed: time for one move in milliseconds (target: p95 under 100 in every phase)
strategy  | shots 1-15                 | shots 16-40                | shots 41+                 
          |   median      p95      max |   median      p95      max |   median      p95      max
density   |   0.0037   0.0056   2.0870 |   0.0021   0.0035   2.1207 |   0.0015   0.0024   0.9621
posterior |   0.9729   1.8069  25.5956 |   0.0050   0.3679  16.0950 |   0.0033   0.0049   4.0651
```

SHA-256 of the dump: `6af84ea2f30dce9d9c22975414e87bbaf94e831d1fa5b35e6bfc368082e9e75d`.

### Speed, set A, 5,000 games, `--threads 1`

18:02:46 UTC. Load before the run 0.69 / 2.46 / 2.70, free memory 14 GB, no other work running.

```
strategy  | shots 1-15                 | shots 16-40                | shots 41+
          |   median      p95      max |   median      p95      max |   median      p95      max
density   |   0.0038   0.0050   0.2209 |   0.0021   0.0032   0.1691 |   0.0015   0.0022   0.0614
posterior |   0.9816   1.6789   6.8447 |   0.0052   0.3541   4.0483 |   0.0033   0.0053   0.2294
```

I used 5,000 games in place of 10,000 to keep the run short. That is still more than 200,000 timed moves.
The higher maxima of the 4-thread runs (up to 25.6 ms) come with all 4 cores busy.

Positions made to be slow (up to five scattered open hits, and blocks of open hits, 26 in all): the slowest shot took 10.2 ms, and `some_layout_fits` took under 0.01 ms in each.

### Tests

42 passed, 0 failed: unit 1, layout 3, rules 14, strategies 24.

## Improvement vs the reference

| Set | Games | Mean difference | Paired SE | z | Needed for a keep |
|-----|-------|-----------------|-----------|---|-------------------|
| A | 10,000 | +0.299 (worse) | 0.104 | +2.9 | under -3 SE |
| B | 10,000 | +0.203 (worse) | 0.103 | +2.0 | under -2 SE |
| A | 40,000, with 500 draws in place of 2,000 | +0.213 (worse) | 0.052 | +4.1 | extra |

| Guard | Result |
|-------|--------|
| `cargo test --release` | pass, 42 of 42 |
| `illegal` column | 0 in every run |
| Only `Knowledge` is used | pass |
| p95 under 100 ms in every phase | pass, highest p95 1.68 ms, highest max 6.84 ms (one thread) |

## Why it does not win

**The shares are right.** I checked this first, because the result surprised me.

- Full counts against an independent brute force (plain loops, each layout replays the history): no difference in 841 late positions.
- 20,000 draws against the same brute force: largest error 0.006 in any cell.
- Calibration in 2,000 real games: cells with a share near 0.23 were hits in 22.6% of the shots, near 0.51 in 50.6%, near 0.82 in 80.7%. The other bins agree too.
- More draws do not help. With 8,000 draws and a tie width of 0.002 the difference is +0.401 +-0.142 (4,000 games).

**What it saves while finishing comes back while hunting.** Shots per game, 40,000 games of set A, 500 draws. "Finishing" means a hit is open.

| Hunts with | Finishes with | Hunting shots | Finishing shots | Mean | Against `density` |
|------------|---------------|---------------|-----------------|------|-------------------|
| `density` | `density` | 26.23 | 18.01 | 44.24 | |
| `posterior` | `posterior` | 27.22 | 17.23 | 44.45 | +0.213 +-0.052 |
| `density` | `posterior` | 27.15 | 17.23 | 44.38 | +0.142 +-0.035 |
| `posterior` | `density` | 26.37 | 17.97 | 44.34 | +0.099 +-0.052 |

- The exact chances finish a found ship 0.8 shots sooner per game. But the same hunter then needs 0.9 more hunting shots. So the extra finishing misses of `density` were not wasted: they also did some of the hunting.
- The last hunt shows it (4,000 games). `posterior` starts it 0.24 shots sooner (after 32.51 shots against 32.75). But it has to do it in more games (97.4% against 95.3%), with more places left for the ship (57.1 against 55.1), and needs 9.58 shots to the first hit against 9.37.

I did not find which property of the shots of `density` causes this. Two explanations failed when I tested them: the checkerboard and the weight of the ships, both below.

## What I tried and dropped

All on set A, against `density`. "Exact" ties are ties in positions that are counted in full.

| Variant | Games | Difference | z |
|---------|-------|------------|---|
| 2,000 draws, no tie width | 10,000 | +0.429 +-0.108 | +4.0 |
| 2,000 draws, tie width 0.005 (**final**) | 10,000 | +0.299 +-0.104 | +2.9 |
| 500 draws, tie width 0.005 | 10,000 | +0.275 +-0.104 | +2.6 |
| 500 draws, tie width 0.01 | 10,000 | +0.564 +-0.111 | +5.1 |
| 500 draws, tie width 0.02 | 10,000 | +0.395 +-0.112 | +3.5 |
| 500 draws, 0.005, also for exact | 10,000 | +0.338 +-0.101 | +3.3 |
| 500 draws, 0.01, also for exact | 10,000 | +0.583 +-0.107 | +5.4 |
| 500 draws, 0.02, also for exact | 10,000 | +0.579 +-0.108 | +5.4 |
| 500 draws, 0.04, also for exact | 10,000 | +1.437 +-0.099 | +14.5 |

- **Tie width.** Without it, noise broke the four-way tie of the first shot toward an even cell, and the exact ties later went to odd cells, so the hunt mixed both colours. That broke the tie rule of the brief. The width fixes it. Most rows differ by about as much as chance allows.
- **Checkerboard.** `density` keeps 75% of its hunting shots on odd cells with three ships afloat, `posterior` 53%. A tie width of 0.005 for exact counts brings it back to 74%, but the mean does not get better.

Probes for the next step. They change what is maximised, so they are not in the patch. 500 draws, tie width 0.005:

| Probe | Games | Difference |
|-------|-------|------------|
| Hunting: share of each ship times (its placements left)^0.5 | 10,000 | +0.254 +-0.104 |
| the same, power 1 (close to how `density` weighs the ships) | 40,000 | +0.220 +-0.052 |
| the same, power 2 | 10,000 | +0.371 +-0.103 |
| Share + 0.1 x entropy of the answer (miss, hit, sunk X) | 10,000 | +0.263 +-0.104 |
| Share + 0.3 x entropy | 10,000 | +0.461 +-0.109 |
| Share + 1 x entropy | 10,000 | +0.568 +-0.109 |

None beats `density`, and none is clearly better than the plain share.

## Verdict

**Discard.** `posterior` is worse than `density` on both sets, and over 40,000 games by 4 standard errors. More draws or another tie width will not turn +0.2 into the -0.3 or more that a keep needs.

The patch still holds parts worth taking on their own, if you want them: `some_layout_fits` (the roadmap asks for this check), `chances` (a true hit chance to show a person), and the weights hook. They need `posterior.rs`. The entry in `STRATEGIES` can be left out: the new tests build `Posterior` directly.

## Checkpoint state

Committed on `research/turn-002`:

- `docs/research/battleship/progression/turn-002.md`
- `docs/research/battleship/progression/turn-002.patch`

Uncommitted, all of it in the patch: `src/strategy/posterior.rs`, `src/strategy/mod.rs`, `tests/strategies.rs`.

Ignored by git, in `logs/`: the dumps, my diagnostic programs in `logs/examples/` (they need the trial version of the code), the trial version `posterior.before-probe.rs.txt`, and the scripts `probe.py` and `probe2.py` that add the probes to it. An empty folder `examples/` is left over, because this session may not remove folders.

## Next step

Hypothesis for turn 003: **playouts**. Draw layouts that fit the answers. For the few best cells, play the rest of the game on each layout with `density`, and shoot the cell with the lowest mean number of shots.

Why this one:

- This turn shows that the chance of a hit is the wrong target. Better chances saved shots in one phase and lost more in the next. Playouts measure the real target, the shots to the end of the game.
- Changing the score by hand did not work: six probes, no gain.
- One step of playouts improves on its base strategy in theory, as long as the noise does not pick the cell.

What it needs:

- The sampler of this turn, changed to hand out whole layouts. `Count::draw` makes them now, but only adds them up.
- Time. A move of `density` takes about 0.002 to 0.004 ms, so I estimate a playout at 0.05 to 0.15 ms. A budget of 20 ms then gives 130 to 400 playouts per move.

Risks:

- Noise. All cells must be tried on the same layouts, and the choice of `density` should stay unless another cell is better by about 2 standard errors.
- Benchmark time. At 20 ms per move, 10,000 games are about 40 minutes on 4 threads. Explore with 1,000 to 2,000 games, or use playouts in some phases only.
- The size of the gain is unknown. I did not measure it.

A plan for the last ship alone is **not** worth a turn. On the positions where `density` starts that hunt (384 games), the best order of cells from a beam search (width 60) reaches the first hit after 9.25 shots, and greedy after 9.34. The beam search is not proven to be optimal, but the gap is only 0.1 shots. This closes the idea from the end of turn 001.

## Resume note

If the turn is interrupted before the commit: run `cargo build --release` and the set A command above, and compare the SHA-256 of the dump. If it matches, only the commit is missing.
If the commit exists, the turn is complete: start turn 003 from "Next step".

## Orchestrator review

Ruling: **DISCARD** as a shooting strategy. `density` stays the reference and the default.

Checked:

- I applied the patch to the branch and ran `cargo test --release`: 88 pass (83 before, 5 from this turn).
- I ran the set B command myself on the branch: 44.27 -> 44.48, difference +0.203 +-0.103. The same as reported.
- The result is against the hypothesis, so I looked for a bug before a cause. The sub-agent's checks are the right ones: full counts against an independent brute force (841 positions, no difference) and the hit rates of real games against the shares. The shares are right; the greedy rule on them is what loses.
- The hunting/finishing table explains the sign: exact shares finish a found ship 0.8 shots sooner, and the hunt then takes 0.9 shots longer. The cause of the longer hunt is open. Two explanations were tested and failed.

Change to the skill's rule: a discard means "the patch is not applied". Here the code is applied all the same, as a build step, because other goals need parts of it:

- `some_layout_fits`: the helper must warn a person when the answers fit no layout (roadmap item from the reviews of turns 2 and 4).
- `Posterior::chances`: a true hit chance to show in the helper.
- `Posterior::with_weights`: the hook for the learned habits of an opponent.

`posterior` stays in the list of strategies so that the final table can show it. It is not the default. The ranking and the reference do not change, so the strength result of this turn is "no gain".

Corrected interpretation:

- "This turn shows that the chance of a hit is the wrong target." Too strong. Greedy shooting on exact shares was 0.2 to 0.3 shots worse than greedy shooting on the `density` counts. Both are greedy on a chance; `density` uses a cruder one that happens to hunt better. The cause is open.
- The 4-standard-error result (+0.213 +-0.052 over 40,000 games) and the hunting/finishing table belong to the variant with 500 draws, not to the final code with 2,000.
- The 40,000-game run, the calibration, the hunting/finishing table and the probes were made with trial programs in the ignored `logs/` folder of the worktree. They are not in the repo and cannot be re-run from it. The set A and set B tables can.

From the fresh review of this change (open, for the next turn): `Posterior::with_weights` can start a very long full count when weights are zero or packed into a small area, because zero-weight placements stay in the lists. Nothing calls the hook yet. It must be fixed, with a timed test, before the learning uses it.

Next: the strength route is not closed (playouts, as proposed), but goal 4 has no working part yet. Turn 003 is the learning: use the memory when shooting.
