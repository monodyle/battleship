# Turn 005: a random choice among good cells in the default shooter

- Topic: learning (Topic 2), the shooter
- Date: 2026-12-24 (UTC)
- Branch: `research/turn-005`
- Base commit: `7491c465895623265d3536774daf91d50a773bbf`
- Worktree: `/home/user/worktrees/turn-005`
- Code change: new strategy `density-mixed`, now the default; see `turn-005.patch`
- Result: **keep**. Bot shots against `learner`: 49.67 -> 44.54 (set A), 49.55 -> 44.40 (set B). Cost on uniform layouts: +0.07 shots on both sets.

Read these three points before the numbers:

1. **About 60% of the gain comes from a limit in the opponent.** The learner uses what it remembers of our search only when a test finds a pattern (`gate` 700 in `src/hiding.rs`). The new shooter stays under that limit in 93% of the series. When I take the test away from the learner, the gain is +2.07 shots (set A) in place of +5.13. A person has no such test, so 2 shots is the better guess for a hider who uses everything they saw.
2. **My first choice failed guard 2, and I then changed a setting.** A border lean of 0.8 lowered the `edges` gain by 2.3 standard errors. I took 0.6. Details in "The border setting".
3. **I edited three existing tests**, because they assumed a default shooter without random choices. No limit changed. They need your ruling: "Tests I had to edit".

## What I did

### The shooter

`src/strategy/mixing.rs` (new) holds the rule. `Density::mixed(settings, seed)` adds it to the shooter with or without learned weights. The seed fixes these choices for a whole game: a random number per cell, which colour of the board goes first (as on a chess board), and how much the border is worth.

While no hit is open:

1. The score of each cell is multiplied by `1 + b * d`. `d` is 0 for the four middle cells and 1 for a corner. `b` is drawn once per game, evenly from 0 to 0.6.
2. Every cell with at least 90% of the best score is good enough.
3. Among those, cells of this game's colour go first, then the random number decides.

With an open hit, only equal scores are mixed, so a found ship is finished as before.

Why these choices:

- **The colour rule** makes the randomness cheap. A random choice within 10% costs 0.42 shots without it and 0.02 with it. Every ship covers both colours, so a search that keeps to one colour wastes fewer shots.
- **The border lean** acts on what turn 004 found: the plain scores leave the border for last in every game. Mixing near-equal cells does not change that. The lean does.
- **Only while hunting**: mixing with an open hit as well costs 0.10 shots more and saves nothing more.
- **Weighted shooter**: it gets the same rule. The gains of the learning stay (guard 2).

### Names

- `density` is unchanged and keeps its name. `density-mixed` is new and is `DEFAULT`. I did not rename the old one to `density-fixed`, because the simulated opponent `density` builds its shooter by that name, and the commands in old checkpoints use it.

### Other code

- `src/learner.rs`: `LearnConfig` has a new field `mixing`. `Learner::shooter` passes its seed on in both cases.
- `src/learnbench.rs`: `play_series_against` takes the settings of the learning opponent. `run` gives the rule in `with.mixing` to both arms and to that opponent.
- `learn --mixing RULE`: changes the rule on both sides. `--mixing fixed` is the old shooter. The default command measures the same thing as before, with the new default shooter.
- `battleship mixing`: new command, compares rules. It prints the standard error of old against new, and the results with the opponent's test for a pattern taken away.

Files outside your list: `src/cli/mod.rs` (help text, new command, one column width), `src/cli/mixing.rs` (new), `src/cli/assist.rs`. The helper always used seed 1, so its "random" order would have been the same in every game. It now draws a seed when none is given. With `--once` the seed stays 1, because the calls for one game belong together.

### Commands

```
cargo test --release
./target/release/battleship learn --set A --series 400        (and --set B; I split it by opponent)
./target/release/battleship learn --set A --series 400 --opponents learner --mixing fixed   (the "before"; also set B)
./target/release/battleship mixing --set A --series 400 --rules default     (and --set B)
./target/release/battleship bench --games 400000 --set A --strategies density,density-mixed (and --set B)
./target/release/battleship bench --games 10000 --set A --strategies density,density-mixed --threads 1
cargo test --release --test habits speed_of_the_learner -- --ignored --nocapture
```

## Output

### Set A, final code

```
opponent     bot shots: no -> yes         gain +-se |  opp shots: no -> yes         gain +-se |     wins: no -> yes      gain +-se
none            44.36 ->    44.36    +0.00 +-0.01   |     54.96 ->    54.96    +0.00 +-0.00   |    81.3% ->   81.2%   -0.0 +-0.0  
edges           45.88 ->    45.33    +0.55 +-0.06   |     55.12 ->    55.12    +0.00 +-0.00   |    79.0% ->   79.6%   +0.6 +-0.3  
centre          43.44 ->    41.61    +1.83 +-0.07   |     55.05 ->    55.05    +0.00 +-0.00   |    82.0% ->   85.7%   +3.7 +-0.3  
corner          44.74 ->    43.34    +1.40 +-0.07   |     55.23 ->    55.23    +0.00 +-0.00   |    81.1% ->   83.2%   +2.1 +-0.3  
favourites      44.48 ->    21.74   +22.74 +-0.12   |     55.14 ->    55.14    +0.00 +-0.00   |    81.3% ->   98.6%  +17.2 +-0.4  
scanner         44.47 ->    44.48    -0.01 +-0.01   |     55.15 ->    61.31    +6.16 +-0.07   |    81.5% ->   94.3%  +12.8 +-0.3  
density         44.37 ->    44.39    -0.02 +-0.01   |     44.33 ->    49.89    +5.56 +-0.08   |    49.7% ->   67.7%  +18.0 +-0.4  
switcher        44.69 ->    44.67    +0.02 +-0.03   |     55.06 ->    55.06    +0.00 +-0.00   |    80.5% ->   80.7%   +0.2 +-0.1  
loose           44.27 ->    44.28    -0.01 +-0.01   |     55.70 ->    61.77    +6.06 +-0.08   |    81.8% ->   93.0%  +11.3 +-0.2  
learner         44.50 ->    44.54    -0.04 +-0.02   |     44.35 ->    44.42    +0.07 +-0.02   |    49.5% ->   49.6%   +0.1 +-0.1  

Second half of each series only (games 26 to 50), where the memory is fuller.
none            44.38 ->    44.38    -0.00 +-0.00   |     55.00 ->    55.00    +0.00 +-0.00   |    81.1% ->   81.1%   +0.0 +-0.0  
edges           45.89 ->    45.07    +0.81 +-0.09   |     55.16 ->    55.16    +0.00 +-0.00   |    79.0% ->   80.2%   +1.2 +-0.4  
centre          43.57 ->    41.00    +2.56 +-0.11   |     55.02 ->    55.02    +0.00 +-0.00   |    81.5% ->   86.8%   +5.3 +-0.4  
corner          44.69 ->    43.13    +1.56 +-0.10   |     55.25 ->    55.25    +0.00 +-0.00   |    81.2% ->   83.3%   +2.2 +-0.4  
favourites      44.44 ->    19.87   +24.57 +-0.13   |     55.13 ->    55.13    +0.00 +-0.00   |    81.0% ->  100.0%  +19.0 +-0.5  
scanner         44.48 ->    44.48    +0.00 +-0.00   |     55.13 ->    62.34    +7.21 +-0.10   |    81.6% ->   96.1%  +14.6 +-0.4  
density         44.47 ->    44.47    -0.00 +-0.00   |     44.26 ->    51.36    +7.09 +-0.12   |    48.9% ->   72.2%  +23.4 +-0.6  
switcher        43.57 ->    43.72    -0.15 +-0.03   |     55.13 ->    55.13    +0.00 +-0.00   |    82.3% ->   82.1%   -0.2 +-0.1  
loose           44.28 ->    44.28    +0.00 +-0.00   |     55.71 ->    62.97    +7.26 +-0.12   |    81.6% ->   95.0%  +13.4 +-0.4  
learner         44.51 ->    44.55    -0.03 +-0.02   |     44.40 ->    44.54    +0.15 +-0.03   |    49.7% ->   50.0%   +0.3 +-0.2  
```

The old shooter from the same binary (`--mixing fixed`). It gives your numbers of turn 14 exactly, so the harness did not move:

```
learner         49.89 ->    49.67    +0.23 +-0.07   |     44.34 ->    49.74    +5.41 +-0.07   |    32.2% ->   50.2%  +18.1 +-0.4  
games 26 to 50  51.41 ->    51.10    +0.31 +-0.11   |     44.28 ->    51.25    +6.97 +-0.12   |    27.4% ->   50.3%  +22.9 +-0.7  
```

### Set B, final code, run once

```
opponent     bot shots: no -> yes         gain +-se |  opp shots: no -> yes         gain +-se |     wins: no -> yes      gain +-se
none            44.28 ->    44.31    -0.03 +-0.01   |     55.05 ->    55.05    +0.00 +-0.00   |    81.3% ->   81.2%   -0.1 +-0.0  
edges           45.77 ->    45.28    +0.49 +-0.06   |     55.15 ->    55.15    +0.00 +-0.00   |    79.4% ->   80.0%   +0.6 +-0.3  
centre          43.64 ->    41.63    +2.01 +-0.07   |     55.09 ->    55.09    +0.00 +-0.00   |    81.9% ->   85.8%   +3.9 +-0.3  
corner          44.57 ->    43.40    +1.18 +-0.07   |     55.18 ->    55.18    +0.00 +-0.00   |    81.2% ->   83.2%   +1.9 +-0.3  
favourites      44.55 ->    21.79   +22.77 +-0.12   |     55.12 ->    55.12    +0.00 +-0.00   |    81.4% ->   98.5%  +17.2 +-0.4  
scanner         44.30 ->    44.31    -0.01 +-0.01   |     55.06 ->    61.24    +6.19 +-0.07   |    81.7% ->   94.2%  +12.5 +-0.3  
density         44.35 ->    44.36    -0.01 +-0.01   |     44.25 ->    49.89    +5.63 +-0.08   |    49.4% ->   67.3%  +17.9 +-0.4  
switcher        44.77 ->    44.69    +0.08 +-0.03   |     55.09 ->    55.09    +0.00 +-0.00   |    80.3% ->   80.4%   +0.2 +-0.2  
loose           44.27 ->    44.28    -0.02 +-0.01   |     55.72 ->    61.73    +6.02 +-0.08   |    82.0% ->   92.6%  +10.6 +-0.3  
learner         44.41 ->    44.40    +0.01 +-0.02   |     44.26 ->    44.34    +0.09 +-0.02   |    49.3% ->   49.7%   +0.4 +-0.1  

Second half of each series only (games 26 to 50), where the memory is fuller.
none            44.34 ->    44.34    -0.00 +-0.00   |     54.94 ->    54.94    +0.00 +-0.00   |    80.8% ->   80.8%   +0.0 +-0.0  
edges           45.79 ->    45.03    +0.75 +-0.09   |     55.09 ->    55.09    +0.00 +-0.00   |    79.5% ->   80.4%   +0.9 +-0.4  
centre          43.72 ->    40.86    +2.85 +-0.11   |     55.11 ->    55.11    +0.00 +-0.00   |    81.8% ->   87.3%   +5.5 +-0.4  
corner          44.60 ->    43.23    +1.37 +-0.10   |     55.17 ->    55.17    +0.00 +-0.00   |    81.1% ->   83.4%   +2.3 +-0.4  
favourites      44.57 ->    19.91   +24.65 +-0.14   |     55.08 ->    55.08    +0.00 +-0.00   |    81.1% ->  100.0%  +18.9 +-0.5  
scanner         44.29 ->    44.29    +0.00 +-0.00   |     55.02 ->    62.33    +7.30 +-0.10   |    81.6% ->   96.2%  +14.6 +-0.4  
density         44.33 ->    44.33    -0.00 +-0.00   |     44.17 ->    51.30    +7.12 +-0.12   |    49.3% ->   72.3%  +23.0 +-0.6  
switcher        43.67 ->    43.78    -0.12 +-0.03   |     55.10 ->    55.10    +0.00 +-0.00   |    81.5% ->   81.5%   -0.0 +-0.1  
loose           44.28 ->    44.28    -0.00 +-0.00   |     55.67 ->    62.82    +7.14 +-0.12   |    81.7% ->   94.4%  +12.7 +-0.4  
learner         44.60 ->    44.56    +0.03 +-0.02   |     44.20 ->    44.38    +0.18 +-0.04   |    48.5% ->   49.2%   +0.7 +-0.2  
```

The old shooter on set B:

```
learner         49.69 ->    49.55    +0.14 +-0.07   |     44.26 ->    49.65    +5.39 +-0.08   |    32.6% ->   50.3%  +17.7 +-0.4  
games 26 to 50  51.17 ->    51.11    +0.06 +-0.11   |     44.23 ->    51.19    +6.95 +-0.11   |    27.8% ->   49.9%  +22.1 +-0.6  
```

### Old against new, `battleship mixing --series 400 --rules default`

```
Shots of our bot +- standard error over series, and in brackets the shots saved against `fixed`
+- standard error of the difference, series by series.

set A
rule                            uniform: cost                        learner          no test for a pattern           no test, 100 layouts over gate
fixed                          +0.000 +-0.000   49.67 +-0.06 (+0.00 +-0.00)   50.18 +-0.06 (+0.00 +-0.00)   51.60 +-0.08 (+0.00 +-0.00)   100.0%
default                        +0.056 +-0.053   44.54 +-0.06 (+5.13 +-0.09)   48.11 +-0.05 (+2.07 +-0.08)   48.73 +-0.06 (+2.87 +-0.10)     7.2%

set B
fixed                          +0.000 +-0.000   49.55 +-0.06 (+0.00 +-0.00)   50.27 +-0.07 (+0.00 +-0.00)   51.54 +-0.08 (+0.00 +-0.00)   100.0%
default                        +0.116 +-0.054   44.40 +-0.06 (+5.15 +-0.09)   48.02 +-0.06 (+2.25 +-0.09)   48.74 +-0.06 (+2.80 +-0.10)     6.0%
```

- "No test": the learner uses its memory from the first game on.
- "100 layouts": it also keeps the best of 100 layouts, not of 20.
- "Over gate": series in which 50 games of our shots, all of them seen, show a pattern to the learner's test.

### Uniform layouts

```
400,000 games         mean   +-se  median    p95  worst 5%   max  illegal
set A density        44.28   0.01      44     60     62.19    71        0
set A density-mixed  44.35   0.01      44     59     61.22    70        0      +0.068 +-0.017 (z = +4.0)
set B density        44.29   0.01      44     60     62.20    72        0
set B density-mixed  44.35   0.01      44     59     61.24    71        0      +0.066 +-0.017 (z = +3.9)

10,000 games
set A density        44.06   0.09      44     60     62.20    69        0
set A density-mixed  44.27   0.08      44     59     61.12    67        0      +0.210 +-0.108 (z = +2.0)
set B density        44.27   0.09      44     60     62.33    70        0
set B density-mixed  44.48   0.08      44     59     61.14    69        0      +0.204 +-0.107 (z = +1.9)
```

The runs of 10,000 games show +0.21 and +0.20, just over the limit. They are too small to decide it: their error is 0.11, and the 400,000 games contain them. The slowest 5% of the games are about 1 shot shorter than before.

### Speed, one thread

Load 0.82 before the run, 14 GB free. Milliseconds:

```
strategy      | shots 1-15                 | shots 16-40                | shots 41+                 
              |   median      p95      max |   median      p95      max |   median      p95      max
density       |   0.0034   0.0045   0.1294 |   0.0019   0.0031   1.3904 |   0.0013   0.0018   0.0396
density-mixed |   0.0044   0.0056   1.1375 |   0.0028   0.0041   0.7075 |   0.0020   0.0027   0.5777
```

The weighted shooter (`speed_of_the_learner`, 4,127 games with weights): p95 0.0079 / 0.0046 / 0.0032 ms by phase, max 0.82 ms. Reading the memory once per game: p95 1.8 ms, max 3.5 ms.

### Tests

`cargo test --release`: 124 passed, 0 failed, 11 ignored (measurements, 1 of them new). 7 new tests in `tests/mixing.rs`. Over 4,000 seeds the first shot falls on 44 cells, none with more than 3.4%. The first 10 shots cover 60 cells, none in more than 22.9% of the games. For the old shooter both shares are 100%.

## Improvement and guards

How the standard error is computed: the mean bot shots of each series of 50 games, old minus new for the same series, and the standard error of the mean of these 400 differences.

| | set A | set B | needed |
|---|---|---|---|
| bot shots against `learner`, memory on | 49.67 -> 44.54, -5.13 +-0.09 (z 57) | 49.55 -> 44.40, -5.15 +-0.09 (z 57) | z above 3 / 2 |
| the same, bot without memory | 49.89 -> 44.50 | 49.69 -> 44.41 | report |
| what the learner's hiding costs us, against our shots on uniform layouts | 5.4 -> 0.2 | 5.3 -> 0.05 | report |
| win rate of a bot without memory | 32.2% -> 49.5% | 32.6% -> 49.3% | report |

| guard | before (set A) | now (set A) | difference in standard errors | result |
|---|---|---|---|---|
| 1. uniform layouts | - | +0.068 +-0.017 (B: +0.066) | limit +0.20 | pass |
| 2. `edges` | +0.68 +-0.07 | +0.55 +-0.06 | -1.4 | pass |
| 2. `centre` | +1.31 +-0.08 | +1.83 +-0.07 | above | pass |
| 2. `corner` | +1.39 +-0.08 | +1.40 +-0.07 | +0.1 | pass |
| 2. `favourites` | +22.68 +-0.25 | +22.74 +-0.12 | +0.2 | pass |
| 2. `scanner` (opp shots) | +6.09 +-0.07 | +6.16 +-0.07 | +0.7 | pass |
| 2. `loose` (opp shots) | +6.05 | +6.06 +-0.08 | +0.1 | pass |
| 2. `none` | -0.02 | +0.00 +-0.01 | limit -0.10 | pass |
| 3. tests, illegal shots | | all pass, 0 illegal | | pass |
| 4. p95 per move | | under 0.01 ms | limit 100 ms | pass |

A habit moves the shots of a bot *without* memory as well. Set A, before -> now: `edges` 46.14 -> 45.88 (better), `centre` 42.50 -> 43.44 (0.9 worse). With memory: `edges` 45.46 -> 45.33, `centre` 41.19 -> 41.61. So the larger `centre` gain is not better shooting. The border lean costs shots against a person who hides in the middle.

### The border setting

With 0.8, my first choice, `edges` gained +0.47 +-0.06 against +0.68 +-0.07 before: 2.3 standard errors lower, a veto. The bot with memory did not get worse (45.46 -> 45.33). The gain shrank because the bot without memory improved more (46.14 -> 45.79). The rule is still the rule, so I looked for a setting that passes. All on set A:

| border | uniform (40,000 games) | `learner` | no test | no test, 100 layouts | `edges` gain |
|---|---|---|---|---|---|
| 0 | +0.022 | 45.10 (60 series) | 49.26 | 49.74 | +0.57 |
| 0.3 | +0.006 | 44.69 | 48.69 | 49.28 | +0.54 |
| 0.4 | +0.030 | 44.56 | 48.43 | 49.07 | +0.56 |
| 0.5 | +0.039 | 44.48 | 48.30 | 49.10 | +0.53 |
| **0.6** | +0.056 | 44.41 | 48.16 | 48.79 | +0.55 |
| 0.8 | +0.096 | 44.41 | 47.59 | 48.59 | +0.47 |
| 1.0 | +0.134 | 44.37 (60 series) | 47.21 | 48.34 | not run |

150 series where not marked; standard errors 0.05 (uniform), 0.1 to 0.2 (series), 0.06 (`edges`, 400 series). The `edges` gain hardly depends on the border from 0 to 0.6, so 0.47 at 0.8 may be partly chance. If you rule that guard 2 should look at the shots with memory and not at the gain, 0.8 to 1.0 hides about 0.6 to 1 shot more from a hider without the test, for 0.13 shots at 0.8 on uniform layouts (+0.124 +-0.017, 400,000 games).

## What I tried and dropped

Set A, 40,000 uniform layouts (error 0.05), 60 series unless marked (error about 0.2). Rules as `battleship mixing --rules` reads them. The numbers are shots.

| rule | uniform | `learner` | no test | no test, 100 layouts |
|---|---|---|---|---|
| `fixed` | 0 | 49.59 | 50.14 | 51.69 |
| `ties`: only a random turn of the board | +0.033 | 48.34 | 49.23 | 50.12 |
| `share:0.1:0.1`: any cell within 10% | +0.467 | 45.75 | - | 49.57 |
| `share:0.1:0.1:hunt` | +0.421 | 45.56 | 48.67 | 49.12 |
| `noise:0.1:0.1`: each score loses up to 10% | +0.366 | 46.10 | - | 49.28 |
| `noise:0.3:0.3` | +0.592 | 45.52 | - | 48.99 |
| `noise:0.2:0.2:hunt` | +0.463 | 45.25 | 49.06 | 49.54 |
| `wave:0.3:0.3`: the same by a smooth random map | +0.239 | 45.84 | - | 49.61 |
| `wave:0.3:0.3:hunt` | +0.210 | 45.50 | 48.54 | 49.36 |
| `colour:0.1:0.1` | +0.116 | 45.69 | - | 49.61 |
| `colour:0.05:0.05:hunt` | -0.022 | 46.11 | 48.89 | 49.43 |
| `colour:0.1:0.1:hunt` | +0.022 | 45.10 | 49.26 | 49.74 |
| `colour:0.15:0.15:hunt` | +0.023 | 45.27 | 49.16 | 49.82 |
| `colour:0.2:0.2:hunt` | +0.193 | 45.28 | 49.26 | 49.76 |
| `colour:0.3:0.3` | +1.280 | 46.84 | - | 49.43 |
| `wavecolour:0.1:0.1:hunt` | +0.022 | 46.03 | 49.29 | 49.72 |
| `colour:0.1:0.1:hunt:0:0.5`: a smooth random lean | +0.079 | 44.74 | 49.02 | 49.47 |
| `colour:0.1:0.1:hunt:0.3:0.3`: border and smooth lean | +0.056 | 44.39 | 48.44 | 48.88 |
| `colour:0.1:0.1:hunt:0.8:0.3` (80 series) | +0.145 | 44.28 | 47.82 | 48.54 |
| `colour:0.1:0.1:hunt:2.0` (80 series) | +0.516 | 44.89 | 46.26 | 47.67 |
| `ties:0:0:hunt:1.0` (80 series): border lean without mixing | +0.343 | 46.20 | 46.50 | 47.52 |
| `colour:0.1:0.1:all:0.6` (100 series) | +0.156 | 44.58 | 48.20 | 49.03 |

What the table says:

- Mixing near-equal cells wins 4.5 shots on the primary number, but only 0.9 when the learner has no test. A random turn of the board alone does as well there (49.23 against 49.26). Its gain comes from the test, not from hiding the order.
- Only the border lean moves the "no test" columns by much.
- A share that changes during the game (`colour:0.1:0.2:hunt`, `colour:0.15:0.1:hunt` and others) made no clear difference.

One batch of 10 rows was void: the build had failed and the old binary ran. I saw it because all rows were equal, and ran it again. The numbers above are from the valid run. The early runs used trial versions of the command. In the final one the tolerance for equal scores is relative, not absolute, so a re-run may differ in the last digit.

## Tests I had to edit

No limit changed. Please rule on each:

| test | why it failed | what I did |
|---|---|---|
| `learning.rs`: `an_opponent_that_learns_beats_a_bot_that_does_not` | It asserts the weakness that this turn removes (win rate under 42%; with the new default it is 47.5% in the small sample of this test). | It now plays the old shooter on both sides. A new test in `mixing.rs` asserts that the new shooter needs at least 2.5 shots fewer. |
| `play.rs`: `the_bot_of_a_game_uses_what_it_remembers_of_the_opponent` | It compared two bots with different seeds. | Same seed for both. |
| `habits.rs`: `without_games_or_when_switched_off_the_bot_shoots_as_before` | It compared weights of 1 without the rule to the default with it. I changed it before the first test run. | The weighted shooter gets the same rule and seed. |

One more test is close to its limit: `against_a_scanner_the_ships_lie_late_in_its_order` in `placement.rs`. It is not edited and passes, but it failed with border 0.8 (3.85, limit 4.0). The limit lies on the true mean: over 400 scanners it is 3.97 +-0.03 with the old and with the new shooter (new measurement `scanner_numbers`). The 20 scanners of the test give 4.13 by chance. So any change of the shooter can make it fail. A limit of 3.5 would be sounder; that is your decision.

## Verdict

Keep. The primary number falls by 57 standard errors on both sets, and every guard passes.

Limits:

- The size of the gain depends on the learner's test for a pattern. Without the test our bot still needs 48.1 shots, 3.8 more than on uniform layouts. The search order is harder to learn, not hidden.
- I did not test a learner with a lower gate that is tuned to the new shooter. `gate` 0 is the extreme case.
- Because the bot now rarely shows a pattern, `learner` measures little: both arms are within 0.04 shots of each other. For later turns the "no test" columns are the better yardstick.
- The bot is about 0.9 shots worse than before against `centre` without a memory, and 0.4 with one.

Not changed, for you to decide:

- `n` (new game) in the battle helper keeps the shooter, and so the seed: the second game of one session opens like the first. This is in `src/ui/assist.rs`.
- The help text there says that the default "suggests the shot that sank fleets soonest". It is now one of the good shots.

## Checkpoint state

- Committed: `turn-005.md`, `turn-005.patch`.
- Uncommitted, all in the patch: `src/strategy/mixing.rs`, `src/strategy/density.rs`, `src/strategy/mod.rs`, `src/learner.rs`, `src/learnbench.rs`, `src/cli/mixing.rs`, `src/cli/learn.rs`, `src/cli/mod.rs`, `src/cli/assist.rs`, `tests/mixing.rs`, `tests/habits.rs`, `tests/learning.rs`, `tests/placement.rs`, `tests/play.rs`.
- For the merge: `LearnConfig` has a new field, `mixing`. Code that writes out a whole `LearnConfig` needs it.

## Next step

Hypothesis: a search whose lean is fitted against the best hider, in place of a hand-made border lean, takes back more of the 3.8 shots that remain when the learner has no test for a pattern.

The numbers for it: a lean of 2.0 brings the "no test" number to 46.26, 1.9 below the default, but costs 0.52 shots on uniform layouts. The lean has one shape, linear from the middle to the corner. I tried no other shape. One way: let a hider and the shooter answer each other for some rounds, and learn one weight per cell (10 numbers by symmetry) that lowers the worst case for a fixed cost on uniform layouts.

Risks: it needs a new primary number (the "no test" columns), so the guard on uniform layouts must stay hard. The weights could fit this hider only; test them against `edges`, `centre` and a hider with 100 layouts.

## Resume note

If the turn is interrupted: on the base commit run `git apply docs/research/battleship/progression/turn-005.patch` (this worktree has the changes already), then `cargo test --release`, then `./target/release/battleship learn --set A --series 400 --opponents learner`. Expect 44.54 in the column "yes", and 49.67 with `--mixing fixed`.

## Orchestrator review

Ruling: **KEEP**. The patch is applied on the branch. `density-mixed` is the default shooter.

Checked:

- I applied the patch and ran `cargo test --release`: 127 pass (120 before).
- I ran `learn --set B --series 400` myself on the branch: against `learner` the bot needs 44.40 shots with memory (49.55 before), as reported.
- Strength on uniform layouts, my own run, 100,000 games of set B: `density` 44.28, `density-mixed` 44.39, difference +0.115 +-0.034. The sub-agent's 400,000 games give +0.066 +-0.017. Both are inside the guard of 0.20. The honest cost is "about 0.1 shots".
- The three edited tests assumed a shooter without random choice (same opening in every game). The fresh review checks them.

Corrected interpretation:

- "5.1 shots fewer against the learner" is the benchmark number. About 60% of it comes from the learner's own gate: the mixed search usually stays under the learner's test for a pattern, so the learner does not hide at all. With that test switched off the gain is about 2.1 shots (sub-agent's side run). For a person who studies the bot, 2 shots is the better guess, and at least 3.8 shots remain to be won by a careful hider (4.4 when it picks from 100 layouts).
- The lean of the search to the border is a bet on where people hide. In my set B run, without memory: `edges` 46.16 -> 45.77 (better), `centre` 42.45 -> 43.64 (1.2 shots worse). With memory the bot learns the habit and most of the loss goes: `centre` 41.10 -> 41.63. So the new default is a little worse against a player who hides in the middle and whom the bot does not know yet.
- The gain of the learning against `edges` fell from +0.64 to +0.49 on set B. Part of what the memory used to gain there is now in the default.
- One setting (the border lean, 0.8 -> 0.6) was changed after a guard failed on set A. That is tuning to the guard. It was done on set A before set B ran, which the protocol allows, but the margin is thin (1.4 standard errors on `edges`).
