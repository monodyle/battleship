# Turn 006: playouts with `density` as the playout policy

- Topic: strength of the shooting strategy
- Date: 2026-12-24 (UTC)
- Branch: `research/turn-006`
- Base commit: `6ef5ef14bb84a09da4c94f898fcd472c3925e041`
- Worktree: `/home/user/worktrees/turn-006`
- Code change: new strategy `playout`, see `turn-006.patch`
- Result: **keep**. Set A 44.06 -> 43.72 (z = -5.0), set B 44.27 -> 43.92 (z = -5.3). All guards pass. Single moves can still take more than 100 ms, see "Speed"

## What I did

The edit:

- `src/strategy/playout.rs` (new): the strategy, its settings, the fast playouts, `shots_saved` (the judge, see below), two unit tests.
- `src/strategy/posterior.rs`: one new function, `fitting_layouts`. It hands out whole layouts: all of them when at most 2,048 fit (and at most 50,000 combinations have to be tried), otherwise random ones with equal chances. Nothing that was there changed.
- `src/strategy/density.rs`: `scores` is visible to the other strategies. No other change.
- `src/strategy/mod.rs`: the module, the exports, the entry `playout`. The default strategy is unchanged.
- `tests/strategies.rs`: one new test, one changed import. No existing test changed.
- **Outside `src/strategy/` and `tests/strategies.rs`:** `src/cli/playout.rs` (new) and 7 added lines in `src/cli/mod.rs`, for the trial command `battleship playout`.

How a shot is chosen:

1. Before 10 shots are fired, take the choice of `density`.
2. Get the layouts that fit the answers, at most 2,048. The seed comes from the position.
3. Candidates: the 6 best cells by the `density` score, and the 2 best by their share of the layouts. When all fitting layouts are known: the choice of `density` and the 16 best by share.
4. Shoot each candidate at each layout and let `density` play on to the end. All candidates meet the same layouts.
5. After 256 layouts, and each time the number has doubled, drop the candidates that are worse than the best by more than 1.5 standard errors of the paired difference. The choice of `density` is dropped only at 3.5.
6. Take the best mean. If the layouts were a sample, the choice of `density` stays unless the other cell is better by more than 1.5 standard errors. If all layouts were played, the means are exact and need no margin.
7. New layouts stop after 400,000 playout shots in one move. This is a count and not a clock, so the result does not depend on the machine or the threads.
8. If no layout fits, `density` picks.

Why it is fast enough. A playout with the real `density` takes about 0.1 ms. Two changes bring it to a few microseconds (about 2 microseconds in a rough estimate from the time per move):

- The scores are kept up to date shot by shot: only the placements over the shot cell change.
- Layouts that gave the same answers so far are in the same position, so `density` chooses once for all of them. The layouts are played as one tree.

The unit test `fast_playouts_are_games_of_density` checks that each playout has exactly the shot count of a game of the real `density`, from messy positions. When the cells of a sunk ship are unclear, the playout uses the real `density`.

### The judge: a measure with far less noise

The game-by-game difference has a standard error of about 0.4 shots at 300 games, which is as large as the effect. So the trial command also reports a "judged" difference. The gain of a shooter over `density` equals the sum, over its own moves, of what each move saves when `density` plays on (the policy difference lemma). Each term is estimated on 1,000 fresh layouts, not those that the shooter used. The standard error is about 0.02 at 300 games.

I checked it against played games before I relied on it: 3,000 games of set A (games 1000 to 3999), played -0.504 +-0.122, judged -0.365 +-0.006. They agree within 1.2 standard errors.

The keep rule uses the played games of the benchmark only.

Final commands (set B ran once, on the final code, with no change to the code after set A):

```
cargo test --release
./target/release/battleship bench --games 10000 --set A --strategies density,playout --dump target/finalA.csv
./target/release/battleship bench --games 10000 --set B --strategies density,playout --dump target/finalB.csv
./target/release/battleship bench --games 800 --set A --threads 1 --strategies density,playout
```

## Output

### Set A, 10,000 games, 4 threads

```
Benchmark: 10000 games, seed set A, 4 threads
Every strategy shoots at the same 10000 hidden fleets.

density: 0.4 s
playout: 999.5 s
Strength: shots to sink the whole fleet (lower is better)
strategy   games    mean   +-se  median    p95  worst 5%   max  illegal
density    10000   44.06   0.09      44     60     62.20    69        0
playout    10000   43.72   0.08      43     59     60.82    67        0
  p95: at least 95% of the games took this many shots or fewer. worst 5%: mean of the slowest 5% of the games.

Same boards, game by game, against density: mean difference in shots
playout    -0.338 +-0.068 (z = -5.0)

Win rate in full games (row against column, own random fleet each, first move in turn)
          density  playout
density         -    49.0%
playout     51.1%        -
  standard error of a win rate: at most 0.5 points

Speed: time for one move in milliseconds (target: p95 under 100 in every phase)
strategy | shots 1-15                 | shots 16-40                | shots 41+                 
         |   median      p95      max |   median      p95      max |   median      p95      max
density  |   0.0035   0.0047   2.3838 |   0.0019   0.0031  10.7572 |   0.0014   0.0018   0.0737
playout  |   0.0092  51.1119 217.0918 |   5.9509  30.9641 309.8418 |   0.0882   0.8801  20.0075
```

SHA-256 of the dump: `4e8dc4b7578ef9b4889b3bdd3691f588a716464e9b8f5d13391da0ee9b18cd39`.

### Set B, 10,000 games, 4 threads

```
Benchmark: 10000 games, seed set B, 4 threads
Every strategy shoots at the same 10000 hidden fleets.

density: 0.3 s
playout: 1013.9 s
Strength: shots to sink the whole fleet (lower is better)
strategy   games    mean   +-se  median    p95  worst 5%   max  illegal
density    10000   44.27   0.09      44     60     62.33    70        0
playout    10000   43.92   0.08      43     59     60.89    67        0
  p95: at least 95% of the games took this many shots or fewer. worst 5%: mean of the slowest 5% of the games.

Same boards, game by game, against density: mean difference in shots
playout    -0.353 +-0.067 (z = -5.3)

Win rate in full games (row against column, own random fleet each, first move in turn)
          density  playout
density         -    49.0%
playout     50.9%        -
  standard error of a win rate: at most 0.5 points

Speed: time for one move in milliseconds (target: p95 under 100 in every phase)
strategy | shots 1-15                 | shots 16-40                | shots 41+                 
         |   median      p95      max |   median      p95      max |   median      p95      max
density  |   0.0034   0.0044   1.3943 |   0.0019   0.0029   4.8961 |   0.0013   0.0017   0.2604
playout  |   0.0093  52.3474 151.5513 |   6.0969  31.8415 270.6749 |   0.0917   1.0038  15.4268
```

SHA-256 of the dump: `88fff19300190982b8d8aac3aca27b9184df162d0370decc943097eb9d213e24`.

### Speed, set A, 800 games, `--threads 1`

22:00:12 UTC. Load before the run 0.81 / 2.89 / 3.47, free memory 15 GB, no other work running.

```
strategy | shots 1-15                 | shots 16-40                | shots 41+                 
         |   median      p95      max |   median      p95      max |   median      p95      max
density  |   0.0037   0.0069   0.1068 |   0.0021   0.0040   0.0942 |   0.0015   0.0026   0.0446
playout  |   0.0089  48.7434 128.1795 |   5.8759  29.5082 184.1080 |   0.0864   0.6993   9.0048
```

I used 800 games and not 10,000, because one thread needs 300 s for them. That is about 35,000 timed moves. In these 800 games the shot counts are level (+0.028 +-0.230). That is within 1.6 standard errors of the full result.

Two things to know about these numbers:

- **The p95 of shots 1-15 looks better than the playouts are.** The first 10 of these 15 shots never use playouts and take no time. So 5% of this phase is about 15% of the shots 11 to 15: the slowest 15% of those take more than 49 ms.
- **The guard passes, but not every move is under 100 ms**, which is the aim of the loop. The benchmark does not print how many moves are over. Less work per move does not cure it: with an eighth of the work limit (`work=50`) the slowest move of 90 games still took 177 ms, against 195 ms. The likely cause is a position where the cells of a sunk ship are unclear. There the playouts must use the real `density`, and the first round of 256 layouts runs whatever the limit is. One position of this kind took 156 ms, a similar clear one 30 ms (whole program, one run each):

```
battleship assist --once --strategy playout --shots D5:h,E4:h,E5:s:destroyer,A1:m,J10:m,A10:m,J1:m,H8:m,B8:m,H2:m,B2:m
battleship assist --once --strategy playout --shots D5:h,E5:s:destroyer,A1:m,J10:m,A10:m,J1:m,H8:m,B8:m,H2:m,B2:m,G5:h
```

I did not trace the slow moves of the benchmark itself, so this cause is likely but not proven. I found it after the final runs and left the code alone, so that the patch is the code that was measured.

### Tests

131 passed, 0 failed, 11 ignored (they were ignored before): unit 5, assist 19, habits 6, layout 3, learning 11, memory 12, mixing 7, placement 5, play 23, rules 14, strategies 26.
`tests/strategies.rs` now takes 157 s, because four of its tests loop over every strategy.

## Improvement vs the reference

| Set | Games | Mean difference | Paired SE | z | Needed for a keep |
|-----|-------|-----------------|-----------|---|-------------------|
| A | 10,000 | -0.338 | 0.068 | -5.0 | under -3 SE |
| B | 10,000 | -0.353 | 0.067 | -5.3 | under -2 SE |

I chose the settings on games 0 to 4299 of set A, so set A is not a clean estimate of the size. Set B is.

| Guard | Result |
|-------|--------|
| `cargo test --release` | pass, 131 of 131 |
| `illegal` column | 0 in every run |
| Only `Knowledge` is used | pass |
| p95 under 100 ms in every phase | pass, highest p95 48.7 ms; highest max 184 ms (one thread) |

## What I tried and dropped

All on set A with `battleship playout --settings ... --games N --skip M`. Below 0 is better than `density`. "ms" is the mean time per move with 4 threads. The code of the trials differs from the final code in one place only: the row marked (a) was made before the limit `keep` existed, and rows marked (b) had the limit of `density` equal to `drop` (2.5).

| Settings | Games | Judged | ms |
|----------|-------|--------|----|
| 1,024 layouts, margin 1, from shot 0 (b) | 0-59 | -0.320 +-0.071 | 17.7 |
| the same, margin 1.5 (b) | 0-59 | -0.287 +-0.061 | 18.8 |
| the same, margin 2 (b) | 0-59 | -0.361 +-0.047 | 19.4 |
| the same, margin 3 (b) | 0-59 | -0.257 +-0.036 | 17.1 |
| 512 layouts, margin 2 (b) | 0-99 | -0.215 +-0.032 | 10.7 |
| 1,024 layouts, margin 2, 4 + 1 candidates (b) | 0-99 | -0.302 +-0.034 | 11.9 |
| 1,024 layouts, margin 2, 10 + 4 candidates (b) | 0-99 | -0.354 +-0.036 | 29.6 |
| 1,024 layouts, margin 2, drop 1.5 for all cells (a) | 0-99 | -0.166 +-0.064 | 13.1 |
| the same, but `density` dropped only at 3.5 | 0-99 | -0.312 +-0.034 | 11.8 |
| 4,096 layouts, margin 2, from shot 0 (b) | 0-59 | -0.349 +-0.055 | 50.3 |
| 4,096 layouts, margin 1, from shot 0 (b) | 0-59 | -0.534 +-0.067 | 57.0 |
| 1,024 layouts, margin 1.5, drop 1.5, from shot 0 | 0-99 | -0.336 +-0.046 | 12.4 |
| 1,024 layouts, margin 1, drop 1.5, from shot 0 | 0-99 | -0.252 +-0.059 | 14.3 |
| M: 2,048 layouts, margin 1.5, drop 1.5, from shot 10 | 0-99 | -0.407 +-0.042 | 7.8 |
| M, on fresh games | 1000-3999 | -0.365 +-0.006 | 8.1 |
| M with margin 1 | 0-199 | -0.351 +-0.027 | 8.0 |
| M with 10 + 4 candidates | 0-199 | -0.359 +-0.026 | 11.4 |
| M with 4 + 4 candidates | 0-199 | -0.394 +-0.027 | 7.9 |
| M with 4,096 layouts | 0-149 | -0.401 +-0.028 | 12.3 |
| M with 4,096 layouts, margin 1 | 0-149 | -0.428 +-0.034 | 12.8 |
| M with 4,096 layouts, from shot 14 | 0-149 | -0.309 +-0.023 | 8.3 |
| M from shot 7 | 4000-4299 | -0.395 +-0.021 | 12.9 |
| M with drop 2.5 | 4000-4299 | -0.411 +-0.022 | 11.3 |
| **M with the first drop after 256 layouts (final)** | 4000-4299 | -0.398 +-0.020 | 8.7 |
| the final settings with 4,096 layouts | 4000-4299 | -0.409 +-0.021 | 14.2 |
| the final settings with 4,096 layouts, margin 1, drop 2 | 4000-4299 | -0.440 +-0.020 | 18.1 |
| the final settings, one thread | 4000-4089 | -0.407 +-0.038 | 9.9 |
| the same with `work=100` | 4000-4089 | -0.424 +-0.049 | 7.9 |
| the same with `work=50` | 4000-4089 | -0.393 +-0.052 | 5.1 |

Where the table names no other value: 6 + 2 candidates, first drop after 128 layouts, drop 2.5. The defaults changed since, so a repeat must spell the settings out, for example `margin=2:layouts=1024:first=128:drop=2.5:keep=2.5:from=0` for the rows marked (b); the row marked (a) needs `keep=1.5`. (The reviewer found that the example lacked `keep`; with it the row of games 0-59 repeats exactly.) The played differences of these short runs went from -1.7 to +1.1 with standard errors of 0.4 to 1.4, so they say nothing.

What they say:

- **A margin is needed when the sample is small.** With 1,024 layouts and no margin, 97% of the hunting shots before shot 15 differed from `density` and the gain nearly vanished. That run, and two others of the first session of trials (100 games: 256 layouts, margin 1: +0.044; 1,024 layouts, margin 1: -0.681; 1,024 layouts, margin 0: -0.155), used the same judge layouts for the same opening position in every game. Their standard errors are too small, so I do not use them to choose.
- **`density` must not be dropped early.** If it is dropped by the first few layouts, the margin is never asked. The limit `keep` fixes this.
- **The opening is not worth the time.** Its playouts are the longest and gain little. Skipping 10 shots and using twice the layouts later gave more gain in less time.
- **The gain is flat** from about 8 to 18 ms per move: -0.40 to -0.44. I took the cheapest of these, so that both 10,000-game runs fit in the turn.

Where the gain is (3,000 games of the check run above, shots per game):

| | shots 1-15 | shots 16-40 | shots 41+ |
|---|---|---|---|
| no hit open | -0.051 | -0.155 | -0.003 |
| a hit open | -0.037 | -0.116 | -0.001 |

After shot 40 the layouts are few and all are played, and `density` is already nearly as good as one step of playouts can make it. So "only late in the game" would be the wrong place for playouts.

## Verdict

**Keep** `playout` as the strongest shooter on uniform layouts, for the record and for the battle helper. The gain is about 0.35 shots, clear on both sets, and the guards pass.

What this does not say:

- It is not a case for a new default. `playout` makes no random choices, and I did not measure it against an opponent who learns.
- In play the gain is small: about one point of win rate against `density`.
- A person may wait up to about 0.2 s for a rare move.

## Checkpoint state

Committed on `research/turn-006`:

- `docs/research/battleship/progression/turn-006.md`
- `docs/research/battleship/progression/turn-006.patch`

Uncommitted, all of it in the patch: `src/strategy/playout.rs`, `src/strategy/posterior.rs`, `src/strategy/density.rs`, `src/strategy/mod.rs`, `src/cli/playout.rs`, `src/cli/mod.rs`, `tests/strategies.rs`.

Ignored by git: the dumps `target/finalA.csv` and `target/finalB.csv`.

## Next step

Hypothesis: **a stronger playout policy**. Finish a found ship by the exact shares and hunt by `density`, inside the playouts only.

- More budget for the present policy is nearly used up: twice the layouts and a lower margin move the judged gain from -0.40 to -0.44 at twice the time. So the limit is now what one step on top of `density` can give, not the noise.
- The gain sits in shots 16 to 40, both while hunting (-0.16) and while finishing (-0.12). Turn 002 showed that exact shares finish a ship 0.8 shots sooner. Its hunt then got longer, but in playouts the choice of the cell is made by the shots to the end, which counts both.
- Risk: the exact shares cost far more than the fast scores, so a cheap stand-in is needed. A policy that is better on its own can still be a worse guide in playouts.

Before that, a small build step if the helper is to use `playout`: bound the slowest moves. Make the first round of layouts smaller when the start position is unclear, and re-run set A and set B, because it changes choices. `work=50` had the same judged gain at half the time in 90 games (within +-0.05), so a lower limit is worth a test in the same step.

Use the judged difference (`battleship playout`) to choose settings. It needs about a minute where the played difference needs 10,000 games.

## Resume note

The turn is complete when the commit exists. If it is missing: run `cargo test --release` and the set A command above, and compare the SHA-256 of the dump. If it matches, only the commit is missing.

## Orchestrator review

Ruling: **KEEP** as a strategy in the list. `playout` is the strongest shooter measured on uniform layouts. It is not the default of the bot or of the helper.

Checked:

- I applied the patch and ran `cargo test --release`: 131 pass (128 before).
- I ran `bench --games 10000 --set B --strategies density,playout` myself: 44.27 -> 43.92, difference -0.353 +-0.067 (z = -5.3), no illegal shot. The shot counts match the sub-agent's run exactly.
- Speed, my own run on one thread with the machine idle (800 games of set B): highest p95 59.5 ms (shots 1 to 15), slowest move 285 ms. The sub-agent measured 48.7 ms and 184 ms on set A. The load was 1.7 when my run began, so my numbers are the upper ones.
- My first set B run shared the machine with another job. There the p95 of shots 1 to 15 read 93 ms and one move took 1.2 s. So the speed numbers hold for an idle machine only.

Corrected interpretation:

- The guard is "p95 under 100 ms" and it passes at about half the limit (49 to 60 ms). Single moves reach 0.2 to 0.3 s. For a person in a live battle that is still an answer at once, but the margin is far smaller than for `density` (0.01 ms).
- The gain is 0.35 shots of 44, or one point of win rate against `density`. It costs 600 lines of code and makes `tests/strategies.rs` take 4 minutes. It is kept for the record of goal 1, "best strategy found and measured".
- Why it is not the default: it has no random choice. I expect that a learning opponent can hide from it as from `density`; that cost `density` about 5 shots (turn 004 and turn 14), against 0.35 gained here. This is expected, not measured: no run pits `playout` against `learner`. Playouts on top of `density-mixed`, or with remembered weights, are not measured either.
- Set A was used to choose the settings (games 0 to 4299). Set B is the clean number: -0.35.

Fresh review (after the ruling): changes needed, all made. The claim about the margin is now limited to the setting it was seen in; the repeat recipe has `keep`; the help text of `battleship playout` is right; "a learning opponent can hide from it" is marked as expected, not measured; a unit test compares the list of fitting layouts with the full count. The reviewer confirmed by reading and by tests that `playout` uses only `Knowledge`, that it cannot shoot an illegal cell, and that the fast playout is a game of `density`. So the code on the branch differs from `turn-006.patch` by the help text and that test.
