# Turn 001: probability density, ship by ship

- Topic: strength of the shooting strategy
- Date: 2026-12-24 (UTC)
- Branch: `research/turn-001`
- Base commit: `a49b7e81300cb0fd39a7605335eca403e95d570f`
- Worktree: `/home/user/worktrees/turn-001`
- Code change: new strategy `density`, see `turn-001.patch`
- Result: **keep**. 61.06 -> 44.06 shots on set A, 61.16 -> 44.27 on set B

## What I did

The edit:

- `src/strategy/density.rs` (new): the strategy.
- `src/strategy/mod.rs`: the module and the entry `density` in `STRATEGIES`.
- `tests/strategies.rs`: four new tests and one helper. No existing test changed.

How one shot is chosen:

1. For each ship afloat, go through all its placements on the empty board. Drop those that cross a miss or a cell that surely belongs to a sunk ship.
2. A placement weighs 1, times 6 for each open hit it crosses (so 6, 36, 216 for one, two, three hits).
3. Add the weight to each open cell of the placement. Shoot the cell with the highest sum.
4. Ties go to cells where row + column is odd (zero-based), then to the first cell, row by row. Nothing is random, and the seed is not used.

Which hits belong to a sunk ship:

- The shot that sinks a ship is the last one on it. So the ship lies on that cell and on cells that were hit **before** it, and on no cell where another ship sank. This gives a list of candidate placements for each sunk ship.
- A cell that all candidates of one sunk ship share is closed to the other sunk ships. This repeats until nothing changes.
- A hit is closed when all candidates of some sunk ship cover it, and open when none does. In between, its weight is multiplied by the share of the candidates that leave it free.
- This looks only at the sunk ships and one ship at a time. It is not a search over layouts.

Final commands, all on the final code:

```
cargo build --release
cargo test --release --test layout --test rules
cargo test --release --test strategies
cargo test --release --lib --bins && cargo test --release --doc
./target/release/battleship bench --games 10000 --set A --strategies hunt-parity,density --dump logs/finalA.csv
./target/release/battleship bench --games 400000 --set A --strategies hunt-parity,density
./target/release/battleship bench --games 10000 --set B --strategies hunt-parity,density --dump logs/finalB.csv
./target/release/battleship bench --games 10000 --set A --threads 1 --strategies hunt-parity,density --dump logs/speed.csv
```

Set B ran once, after all choices were made.

## Output

### Set A, 10,000 games, 4 threads

```
Benchmark: 10000 games, seed set A, 4 threads
Every strategy shoots at the same 10000 hidden fleets.

hunt-parity: 0.1 s
density: 0.4 s
Strength: shots to sink the whole fleet (lower is better)
strategy      games    mean   +-se  median    p95  worst 5%   max  illegal
hunt-parity   10000   61.06   0.09      62     73     74.90    81        0
density       10000   44.06   0.09      44     60     62.20    69        0
  p95: at least 95% of the games took this many shots or fewer. worst 5%: mean of the slowest 5% of the games.

Same boards, game by game, against hunt-parity: mean difference in shots
density      -17.002 +-0.127 (z = -134.4)

Win rate in full games (row against column, own random fleet each, first move in turn)
            hunt-parity     density
hunt-parity           -        9.2%
density           90.4%           -
  standard error of a win rate: at most 0.5 points

Speed: time for one move in milliseconds (target: p95 under 100 in every phase)
strategy    | shots 1-15                 | shots 16-40                | shots 41+                 
            |   median      p95      max |   median      p95      max |   median      p95      max
hunt-parity |   0.0001   0.0009   1.1300 |   0.0001   0.0009   0.1064 |   0.0002   0.0008   0.9402
density     |   0.0037   0.0055   0.3186 |   0.0020   0.0033   1.2315 |   0.0015   0.0022   0.0479
```

SHA-256 of the dump: `542ac0c9e541285b8d9f7dc759301365ef7f150ea05241251aa09142247471c5`.

### Set B, 10,000 games, 4 threads

```
Benchmark: 10000 games, seed set B, 4 threads
Every strategy shoots at the same 10000 hidden fleets.

hunt-parity: 0.1 s
density: 0.5 s
Strength: shots to sink the whole fleet (lower is better)
strategy      games    mean   +-se  median    p95  worst 5%   max  illegal
hunt-parity   10000   61.16   0.09      62     73     74.93    80        0
density       10000   44.27   0.09      44     60     62.33    70        0
  p95: at least 95% of the games took this many shots or fewer. worst 5%: mean of the slowest 5% of the games.

Same boards, game by game, against hunt-parity: mean difference in shots
density      -16.890 +-0.127 (z = -133.0)

Win rate in full games (row against column, own random fleet each, first move in turn)
            hunt-parity     density
hunt-parity           -        9.5%
density           90.8%           -
  standard error of a win rate: at most 0.5 points

Speed: time for one move in milliseconds (target: p95 under 100 in every phase)
strategy    | shots 1-15                 | shots 16-40                | shots 41+                 
            |   median      p95      max |   median      p95      max |   median      p95      max
hunt-parity |   0.0001   0.0010   0.4532 |   0.0001   0.0010   0.1913 |   0.0002   0.0010   1.1163
density     |   0.0037   0.0059   1.4682 |   0.0022   0.0037   1.7175 |   0.0015   0.0024   0.3437
```

SHA-256 of the dump: `7ce95956b6bd7e2270a9782766f0acb035ff71d16cd4fc66fc5aeb36ed86bfbd`.

### Set A, 400,000 games, 4 threads (extra)

```
strategy      games    mean   +-se  median    p95  worst 5%   max  illegal
hunt-parity  400000   61.13   0.01      62     73     75.00    84        0
density      400000   44.28   0.01      44     60     62.19    71        0

density      -16.846 +-0.020 (z = -843.7)
```

So the long-run mean of `density` is 44.28. The first 10,000 games of set A are about 0.2 shots lucky for it.

### Speed, set A, 10,000 games, `--threads 1`

17:34:53 UTC. Load before the run 0.83 / 1.94 / 1.37, free memory 14.9 GB, no other work running.

```
strategy    | shots 1-15                 | shots 16-40                | shots 41+                 
            |   median      p95      max |   median      p95      max |   median      p95      max
hunt-parity |   0.0001   0.0009   0.0969 |   0.0001   0.0009   0.0482 |   0.0002   0.0008   0.0457
density     |   0.0036   0.0060   2.0452 |   0.0021   0.0036   1.5812 |   0.0015   0.0024   0.4726
```

The shot counts of this run have the same SHA-256 as the 4-thread run.
The time to build the placement lists (once per game) is outside the timed call.

### Tests

37 passed, 0 failed: layout 3, rules 14, strategies 20.

## Improvement vs the reference

| Set | Games | Mean difference | Paired SE | z | Needed |
|-----|-------|-----------------|-----------|---|--------|
| A | 10,000 | -17.002 | 0.127 | -134.4 | more than 3 SE |
| B | 10,000 | -16.890 | 0.127 | -133.0 | more than 2 SE, same sign |
| A | 400,000 | -16.846 | 0.020 | -843.7 | extra |

| Guard | Result |
|-------|--------|
| `cargo test --release` | pass, 37 of 37 |
| `illegal` column | 0 in every run |
| Only `Knowledge` is used | pass (`strategy_code_does_not_touch_the_hidden_side`, `a_strategy_decides_from_the_answers_alone`) |
| p95 under 100 ms in every phase | pass, highest p95 0.0060 ms, highest max 2.05 ms |

The result fits the source: Berry reports a median of 42, here it is 44. I did not look for the cause of the 2 shots; his rules and ship placement may differ from ours.

## What I tried and dropped

All on set A, with temporary entries in `STRATEGIES` that are now gone.

### Weight for open hits and tie-break, 400,000 games

Mean shots. Each row is one weight per crossed hit.

| Weight | First cell | More open neighbours | Row + column odd |
|--------|-----------|----------------------|------------------|
| 3 | 44.79 | 45.84 | 45.78 |
| 4 | 44.37 | 44.45 | 44.40 |
| 5 | 44.32 | 44.33 | 44.28 |
| **6** | 44.32 | 44.32 | **44.28** |
| 8 | 44.33 | 44.32 | 44.28 |
| 20 | 44.38 | 44.37 | 44.35 |

- Weights 5 to 8 are a plateau, so I took 6, inside it. Weight 2 (10,000 games, first cell) was much worse: 47.79 against 44.18 for weight 20.
- Two more tie-breaks at weight 5: nearest to the centre 44.27, highest count with weight 1 44.33.
- Centre and odd cells are equal on the mean (0.109 +-0.013 and 0.100 +-0.016 better than weight 20 with first cell). I chose odd cells for the slow games: the worst 5% take 62.18 shots, against 63.05 for centre. Nearest to the edge was the worst tie-break (10,000 games, weight 100: 44.45 against 44.18 for first cell).
- These steps are small next to the 17 shots of the method. With 10,000 games most of them cannot be told apart.

### Weight that grows linearly with the number of hits, 10,000 games

Weight times number of hits: 44.35 for 10, 44.39 for 100 and for 10,000. The product form had 44.17 for 10 and 44.18 for 100.

### Unclear hits of sunk ships, 10,000 games

- Three rules for unclear hits (treat as open, treat as closed, use the share) gave **the same shot count in every game**. This looked like a bug, so I counted the cases.
- With the rule "the ship was hit before the sinking shot", no position of the 10,000 games (50,000 sunk answers) was unclear, and no cell was called open or closed wrongly against the real fleet.
- Without that rule, 1,063 games had an unclear position, mostly because a later hit lay next to the sunk ship. The mean changed by only 0.005 shots (44.19 against 44.18).
- The count used weight 100 with the first-cell tie-break. I did not repeat it with the final weight.
- So the rule for unclear hits is not tested by the benchmark. It matters for the battle helper, where a person can enter any position. I kept the share rule, and a unit test covers one unclear case.

Large weights lose precision: 1,000,000 per hit gave 44.20 against 44.18 for 1,000. I think the sums then pass what an `f64` holds exactly, but I did not check this. With 6 the sums are small whole numbers.

## Verdict

**Keep.** The gain is 17 shots on both sets, more than 130 standard errors, and every guard passes.
The new reference would be `density`: 44.06 on set A, 44.27 on set B.

## Checkpoint state

Committed on `research/turn-001`:

- `docs/research/battleship/progression/turn-001.md`
- `docs/research/battleship/progression/turn-001.patch`

Uncommitted, all of it in the patch: `src/strategy/density.rs`, `src/strategy/mod.rs`, `tests/strategies.rs`.

Ignored by git: the dumps and my two diagnostic programs in `logs/` (`diag.rs.txt`, `diag2.rs.txt`). There is also an empty folder `examples/`, because this session may not delete files. The first diagnostic fits only the trial version of the code.

## Next step

Hypothesis for turn 002: shooting the cell that is most likely in the **full layouts** that agree with every answer needs fewer shots than `density`.

Where `density` loses its shots (final code, 10,000 games of set A, misses per game):

| Ships afloat | Hunting (no open hit) | Finishing (an open hit) |
|--------------|-----------------------|-------------------------|
| 5 | 3.21 | 1.49 |
| 4 | 2.70 | 1.21 |
| 3 | 3.24 | 1.12 |
| 2 | 4.45 | 0.96 |
| 1 | 7.97 | 0.71 |
| All | 21.57 | 5.49 |

What this says about the hypothesis:

- With one ship afloat and no open hit, the count per ship is already exact when the sunk ships are clear. So the full layouts cannot improve those choices, and that is 7.97 of the 27.06 misses.
- They can help where `density` is only approximate: with two or more ships afloat (the ships cannot overlap), and with open hits (every open hit must be covered, while `density` only gives a weight of 6). Those phases hold the other 19 misses.
- So expect a gain far smaller than this turn. My guess is 1 to 2 shots; I did not measure it. The need is about 3 paired standard errors.
- Both are fixed rules without luck, but their games part early, so read the paired error from the run.

Risks:

- Speed. The empty board has 30 billion layouts (Brown), so early positions need sampling or a clever count. With few ships afloat a full count is cheap.
- Sampling brings luck back. Use a fixed seed made from the position, so that the same position gives the same shot.
- Tie-breaks move the mean by up to 0.1 to 0.2 shots here. Use the odd-cell rule in both, so that only one thing changes.

After that: the hunt for the last ship. It is the destroyer in 49.6% of the games, and hunting with one ship afloat is the largest single row of the table. The best cell for the next shot is not always the best plan for the last ship, so looking more than one shot ahead there is a separate hypothesis.

## Resume note

If the turn is interrupted before the commit: run `cargo build --release` and the set A command above, and compare the SHA-256 of the dump. If it matches, the numbers here stand, and only the commit of the two files is missing.
If the commit exists, the turn is complete: review it, apply `turn-001.patch`, and start turn 002 from "Next step".

## Orchestrator review

Ruling: **KEEP**. The patch is applied on the branch.

Checked:

- I applied the patch to the branch and ran `cargo test --release`: 37 pass.
- I ran the set B command myself on the branch: 61.16 -> 44.27, difference -16.890 +-0.127, the same as reported. The gain is real work: the benchmark has no cache and every game is played.
- The choice of the weight (6) and of the tie-break was made on set A with 400,000 games. Set B was run once after that and agrees, so the choice does not only fit set A.
- Speed: the highest p95 is 0.006 ms. The guard of 100 ms is far away.

Corrected interpretation:

- "The result fits the source: Berry reports a median of 42, here it is 44." The two are not the same test. Berry's boards and his exact rule for hits are not ours (his boards are probably drawn one ship after another, and our turn 1 showed that this changes the layout odds). Read it as "the same range", not as a 2-shot gap to close.

Protocol changes:

- The long run (400,000 games) is now the number to quote for a strategy when it is fast enough: `density` 44.28 on set A. The 10,000-game set A figure (44.06) is 0.2 shots lucky.
- The sub-agent could not delete files and left an empty `examples/` folder. It is not in the patch.

Added after the fresh review of the kept change:

- The test `density_finds_the_hits_that_a_sunk_ship_leaves_open` did not test the order rule: its second case passes with the rule deleted. A mirror case was added that fails without the rule.
- `density` can shoot a cell that no ship can hold when one ship is left and must cover an open hit. The example is in the charter findings. It is left as it is: the benchmark numbers of this turn belong to this code, and turn 002 replaces the method.
