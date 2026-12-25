# Turn 008: the recent layouts do not fade any more

- Topic: learning (Topic 2), shooting only
- Date: 2026-12-24 to 2026-12-25 (UTC)
- Branch: `research/turn-008`
- Base commit: `49196bbd91e02d46949c2ab594eed2ce13c28d07`
- Worktree: `/home/user/worktrees/turn-008`
- Result: **keep**. Mean gain against `edges`, `centre`, `corner`: +1.257 -> +1.392 (set A, z +5.0), +1.225 -> +1.336 (set B, z +4.4). All guards pass.
- **Part of the hypothesis failed.** "Loses nothing against a change of habit" is wrong for the first 5 games after the change: -0.56 -> -1.19 against `switcher` (set A, z -4.3). Games 41 to 50 earn it back on set A (not on set B, see the Orchestrator review).
- **One guard passed narrowly.** `switcher`, games 26 to 50, set B: -0.109 +-0.060, z -1.8 (limit -2). Set A: +0.078 +-0.065.

## What I did

1. **No fading within the last 100 layouts** (`keep_layouts` 1). The test for a change of turn 007 watches these.
2. **Layouts that left that window fade by 2% per game** (`keep_older` 0.98). This is the fix for long series.
3. **The opponent's shots fade as before** (`keep` 0.98). I did not test other values for the shots.

Series of 50 games never fill the window, so they measure edit 1 only. Edit 2 acts from game 102 on.

### Edits (files touched)

- `src/memory.rs`: `fade_older_layouts`; the counting moved into `count`, used by it and by `record`; comment of `RECENT`. File format unchanged.
- `src/learner.rs`: `LearnConfig::keep_layouts`, `keep_older`, and `LearnConfig::fade_layouts`. `keep` now means the shots only.
- `src/ui/play.rs`: the three places that fade layouts call `LearnConfig::ON.fade_layouts`, the same function as the benchmark.
- `src/cli/learn.rs`: `--keep-layouts`, `--keep-shots`, `--keep-older`, `--versus-keep X`; `--keep X` sets layouts and shots, as before. The comparison also prints the mean of the three steady habits and the opponent shots.
- `src/cli/mod.rs`: help text.
- `tests/changes.rs`: 2 new tests, 5 new ignored measurements (`long_*`); the helper `changed_memory` and one test now fade as the bot does.
- `tests/play.rs`: **one expected value changed, please rule on it.** `each_part_of_the_memory_fades_only_when_a_game_adds_to_it` had the old setting written in as 1.98 layouts. It now expects `1 + LearnConfig::ON.keep_layouts`. The shots still expect 1.98.

### Commands

Each set was run in four parts, one thread each:

```
learn --set A|B --series 400 --opponents edges,centre,corner --versus-keep 0.98 --no-shots --threads 1
learn --set A|B --series 400 --opponents switcher,favourites,none --versus-keep 0.98 --no-shots --threads 1
learn --set A|B --series 400 --opponents scanner,loose --versus-keep 0.98 --threads 1
learn --set A|B --series 400 --opponents density,learner --versus-keep 0.98 --threads 1
learn --set A --series 200 --games 200 --opponents switcher --versus-keep 0.98 --blocks 25 --no-shots
cargo test --release --test changes long_ -- --ignored --nocapture
```

Set B ran once, on the final code. Nothing under `src/` changed after it; `tests/changes.rs` did.
`--versus-keep 0.98` is the old bot. On set A its gains equal those of the unmodified build for `switcher`, `edges`, `centre`, `corner`, `scanner` (the five I checked, to 2 decimals).

## Improvement and guards

Differences are taken series by series, 400 series of 50 games.

| | set A before -> after | difference | z | set B before -> after | difference | z |
|---|---|---|---|---|---|---|
| **mean of the three** | +1.257 -> +1.392 | +0.134 +-0.027 | **+5.0** | +1.225 -> +1.336 | +0.112 +-0.025 | **+4.4** |
| `edges` | +0.546 -> +0.729 | +0.183 +-0.052 | +3.5 | +0.485 -> +0.647 | +0.162 +-0.049 | +3.3 |
| `centre` | +1.832 -> +2.000 | +0.168 +-0.040 | +4.2 | +2.011 -> +2.140 | +0.129 +-0.040 | +3.2 |
| `corner` | +1.394 -> +1.447 | +0.052 +-0.042 | +1.2 | +1.179 -> +1.223 | +0.044 +-0.041 | +1.1 |
| 1. `switcher` 26 to 50 | +0.939 -> +1.017 | +0.078 +-0.065 | +1.2 | +0.979 -> +0.871 | -0.109 +-0.060 | **-1.8** |
| 1. `switcher` 1 to 50 | +0.565 -> +0.605 | +0.040 +-0.042 | +0.9 | +0.612 -> +0.593 | -0.019 +-0.040 | -0.5 |
| 3. `favourites` | +22.738 -> +22.751 | +0.013 +-0.006 | +2.0 | +22.764 -> +22.760 | -0.004 +-0.006 | -0.6 |

| guard 2 | bot shots, gain after: A / B (limit -0.10) | opponent shots, difference: A / B |
|---|---|---|
| `none` | -0.003 / -0.026 | not measured (`--no-shots`) |
| `scanner` | -0.001 / -0.019 | +0.004 (z +0.2) / -0.001 (z -0.1) |
| `loose` | -0.017 / -0.016 | -0.009 (z -0.4) / -0.001 (z -0.0) |
| `density` | -0.025 / -0.008 | -0.005 (z -0.2) / -0.027 (z -0.8) |
| `learner` | -0.020 / -0.020 | +0.003 (z +1.1) / +0.000 (z +0.1) |

- Guard 1, long series: no block of 25 games is lower by more than 2 standard errors (lowest z -1.7, games 1 to 25). Table below.
- Guard 4: 140 tests pass, 0 fail, 18 ignored measurements. I ran them by test file. After the last edit, which was in `tests/changes.rs` only, I re-ran `changes`, `memory` and `play`. Version 1 and version 2 files load and play on (tests).
- Speed is no guard this turn. Making the weights from a full window: p95 2.3 ms, max 3.3 ms, at a load above 1.0. I did not run the `--threads 1` speed table.

## The cost after a change

`switcher`, set A, 400 series, blocks of 5 games (run after set B, as a diagnosis):

```
switcher    games   1 to   5   -0.052 ->   -0.055  difference  -0.003 +-0.049  z   -0.1
switcher    games   6 to  10   -0.002 ->   -0.098  difference  -0.096 +-0.099  z   -1.0
switcher    games  11 to  15   +0.366 ->   +0.237  difference  -0.130 +-0.114  z   -1.1
switcher    games  16 to  20   +0.340 ->   +0.302  difference  -0.038 +-0.151  z   -0.3
switcher    games  21 to  25   +0.308 ->   +0.582  difference  +0.274 +-0.171  z   +1.6
switcher    games  26 to  30   -0.560 ->   -1.190  difference  -0.630 +-0.147  z   -4.3
switcher    games  31 to  35   +0.204 ->   +0.175  difference  -0.029 +-0.079  z   -0.4
switcher    games  36 to  40   +1.290 ->   +1.438  difference  +0.148 +-0.133  z   +1.1
switcher    games  41 to  45   +1.468 ->   +1.912  difference  +0.444 +-0.151  z   +2.9
switcher    games  46 to  50   +2.290 ->   +2.749  difference  +0.458 +-0.145  z   +3.2
```

Likely cause: without fading the old habit is learned more firmly, and the test has not yet seen the change. Later the new habit is learned more firmly too. So an opponent who changes habits often would lose us more than `switcher` shows. That case was not measured.

## Long series

Set A, 200 series of 200 games, `switcher`, difference to the old bot:

| games | old bot | no fading at all (`--keep-older 1`) | final (`--keep-older 0.98`) |
|---|---|---|---|
| 1 to 25 | +0.270 | -0.146 +-0.085 | -0.146 +-0.085 |
| 26 to 50 | +1.027 | +0.080 +-0.089 | +0.080 +-0.089 |
| 51 to 75 | +2.450 | +0.103 +-0.079 | +0.103 +-0.079 |
| 76 to 100 | +2.840 | +0.067 +-0.090 | +0.067 +-0.090 |
| 101 to 125 | +2.812 | +0.282 +-0.081 | +0.284 +-0.082 |
| 126 to 150 | +2.550 | +0.239 +-0.102 | +0.138 +-0.100 |
| 151 to 175 | +2.769 | +0.123 +-0.102 | +0.023 +-0.096 |
| 176 to 200 | +2.418 | -0.098 +-0.102 | +0.029 +-0.094 |
| 1 to 200 | +2.142 | +0.081 +-0.032 | +0.072 +-0.031 |

**The shots do not prove that the fix helps.** No fading at all passes the guard too, and over 200 games the two are level. The case for the fix is the log score of the next layout (how well the weights foretell it; higher is better), which has much less noise. 48 series; the standard error of each number is 0.012 to 0.024, unpaired; all rows share the same layouts. `fresh` starts an empty memory at game 26, or at game 76 in the third group: no player can do that, it is the bound.

| change | fading | 126-150 | 151-175 | 176-200 | 201-225 | 226-250 |
|---|---|---|---|---|---|---|
| edges to centre at 26 | all 0.98 (old) | +0.524 | +0.574 | +0.585 | +0.592 | +0.568 |
| | none | +0.563 | +0.579 | +0.559 | +0.576 | +0.569 |
| | **older 0.98** | +0.552 | +0.587 | +0.602 | +0.620 | +0.597 |
| | older 0.95 | +0.554 | +0.608 | +0.607 | +0.620 | +0.591 |
| | older 0.9 | +0.562 | +0.610 | +0.604 | +0.616 | +0.587 |
| | fresh | +0.564 | +0.617 | +0.617 | +0.632 | +0.606 |
| centre to edges at 26 | all 0.98 (old) | +0.361 | +0.388 | +0.404 | +0.416 | +0.394 |
| | none | +0.437 | +0.432 | +0.432 | +0.450 | +0.440 |
| | **older 0.98** | +0.433 | +0.439 | +0.454 | +0.475 | +0.453 |
| | older 0.95 | +0.432 | +0.448 | +0.458 | +0.472 | +0.443 |
| | older 0.9 | +0.434 | +0.447 | +0.455 | +0.467 | +0.436 |
| | fresh | +0.438 | +0.453 | +0.458 | +0.482 | +0.458 |
| corner to edges at 76 | all 0.98 (old) | +0.341 | +0.370 | +0.375 | +0.399 | +0.384 |
| | none | +0.398 | +0.433 | +0.447 | +0.456 | +0.410 |
| | **older 0.98** | +0.398 | +0.433 | +0.442 | +0.447 | +0.436 |
| | older 0.95 | +0.398 | +0.433 | +0.444 | +0.466 | +0.441 |
| | older 0.9 | +0.398 | +0.431 | +0.450 | +0.467 | +0.436 |
| | fresh | +0.394 | +0.432 | +0.454 | +0.467 | +0.454 |
| steady edges | all 0.98 (old) | +0.396 | +0.406 | +0.413 | +0.422 | +0.397 |
| | none | +0.446 | +0.459 | +0.461 | +0.483 | +0.459 |
| | **older 0.98** | +0.446 | +0.458 | +0.462 | +0.479 | +0.454 |
| | older 0.95 | +0.444 | +0.451 | +0.459 | +0.472 | +0.443 |
| | older 0.9 | +0.442 | +0.447 | +0.455 | +0.467 | +0.436 |

For steady `corner` the final setting is +0.012 to +0.016 above the old bot in these blocks.

Other opponents, set A, 100 series of 200 games, whole series: `edges` +0.061 +-0.054, `centre` +0.153 +-0.042, `none` +0.004 +-0.006.
`corner` looked worse in games 101 to 200 (-0.134 +-0.066, z -2.0). With 200 series it is -0.034 +-0.053 (z -0.7), so I take the first number for chance. In long series I see no gain in shots for `corner` (+0.005 +-0.036).

## What I tried and dropped

No setting failed a guard. All settings tried:

| setting (layouts / older / shots) | result |
|---|---|
| 1 / 1 / 0.98 | same as the final one for 50 games; old habit comes back from about game 151 (log score) |
| 1 / 0.95 / 0.98 | log score only: level after a change, up to 0.011 lower for steady edges |
| 1 / 0.90 / 0.98 | log score only: level after a change, up to 0.018 lower for steady edges |
| **1 / 0.98 / 0.98** | final |

I did not build "drop the old counts when a change is certain": the fading of the older layouts comes close to `fresh` and is smaller. I tried no `keep_layouts` between 0.98 and 1.

## Output

### Set A, 400 series, final code

```
opponent     bot shots: no -> yes         gain +-se |  opp shots: no -> yes         gain +-se |     wins: no -> yes      gain +-se
edges           45.88 ->    45.15    +0.73 +-0.07   |     55.12 ->    55.12    +0.00 +-0.00   |    79.0% ->   79.8%   +0.8 +-0.3
centre          43.44 ->    41.44    +2.00 +-0.07   |     55.05 ->    55.05    +0.00 +-0.00   |    82.0% ->   86.2%   +4.2 +-0.3
corner          44.74 ->    43.29    +1.45 +-0.07   |     55.23 ->    55.23    +0.00 +-0.00   |    81.1% ->   83.1%   +2.0 +-0.3
switcher        44.69 ->    44.09    +0.61 +-0.05   |     55.06 ->    55.06    +0.00 +-0.00   |    80.5% ->   81.4%   +0.9 +-0.2
favourites      44.48 ->    21.73   +22.75 +-0.12   |     55.14 ->    55.14    +0.00 +-0.00   |    81.3% ->   98.6%  +17.2 +-0.4
none            44.36 ->    44.37    -0.00 +-0.01   |     54.96 ->    54.96    +0.00 +-0.00   |    81.3% ->   81.2%   -0.0 +-0.1
scanner         44.47 ->    44.47    -0.00 +-0.01   |     55.15 ->    61.32    +6.17 +-0.07   |    81.5% ->   94.3%  +12.8 +-0.3
loose           44.27 ->    44.29    -0.02 +-0.01   |     55.70 ->    61.77    +6.06 +-0.08   |    81.8% ->   93.0%  +11.3 +-0.2
density         44.37 ->    44.39    -0.03 +-0.01   |     44.33 ->    49.89    +5.56 +-0.08   |    49.7% ->   67.6%  +18.0 +-0.4
learner         44.49 ->    44.51    -0.02 +-0.02   |     44.36 ->    44.44    +0.08 +-0.02   |    49.5% ->   49.7%   +0.2 +-0.1

Gain in bot shots: before (--change 0.05 --keep-layouts 0.98 --keep-older 1) -> after (--change 0.05 --keep-layouts 1 --keep-older 0.98).
edges       games   1 to  50   +0.546 ->   +0.729  difference  +0.183 +-0.052  z   +3.5
edges       games  26 to  50   +0.806 ->   +1.086  difference  +0.280 +-0.084  z   +3.3
centre      games   1 to  50   +1.832 ->   +2.000  difference  +0.168 +-0.040  z   +4.2
centre      games  26 to  50   +2.565 ->   +2.713  difference  +0.148 +-0.061  z   +2.4
corner      games   1 to  50   +1.394 ->   +1.447  difference  +0.052 +-0.042  z   +1.2
corner      games  26 to  50   +1.562 ->   +1.601  difference  +0.039 +-0.064  z   +0.6
mean of edges, centre, corner   +1.257 ->   +1.392  difference  +0.134 +-0.027  z   +5.0
switcher    games   1 to  50   +0.565 ->   +0.605  difference  +0.040 +-0.042  z   +0.9
switcher    games  26 to  50   +0.939 ->   +1.017  difference  +0.078 +-0.065  z   +1.2
favourites  games   1 to  50  +22.738 ->  +22.751  difference  +0.013 +-0.006  z   +2.0
favourites  games  26 to  50  +24.572 ->  +24.574  difference  +0.003 +-0.007  z   +0.4
none        games   1 to  50   -0.006 ->   -0.003  difference  +0.003 +-0.009  z   +0.3
none        games  26 to  50   -0.008 ->   +0.000  difference  +0.008 +-0.009  z   +0.9
scanner     games   1 to  50   -0.007 ->   -0.001  difference  +0.006 +-0.008  z   +0.7
scanner     games  26 to  50   +0.011 ->   +0.021  difference  +0.010 +-0.007  z   +1.5
loose       games   1 to  50   -0.016 ->   -0.017  difference  -0.001 +-0.007  z   -0.1
loose       games  26 to  50   -0.001 ->   +0.001  difference  +0.002 +-0.007  z   +0.3
density     games   1 to  50   -0.023 ->   -0.025  difference  -0.003 +-0.006  z   -0.4
density     games  26 to  50   +0.000 ->   +0.005  difference  +0.005 +-0.006  z   +0.8
learner     games   1 to  50   -0.049 ->   -0.020  difference  +0.029 +-0.012  z   +2.5
learner     games  26 to  50   -0.045 ->   +0.004  difference  +0.049 +-0.020  z   +2.5

Gain in opponent shots, whole series: before -> after.
scanner       +6.167 ->   +6.170  difference  +0.004 +-0.022  z   +0.2
loose         +6.070 ->   +6.061  difference  -0.009 +-0.026  z   -0.4
density       +5.566 ->   +5.561  difference  -0.005 +-0.025  z   -0.2
learner       +0.080 ->   +0.084  difference  +0.003 +-0.003  z   +1.1
```

### Set B, 400 series, final code, one run

```
opponent     bot shots: no -> yes         gain +-se |  opp shots: no -> yes         gain +-se |     wins: no -> yes      gain +-se
edges           45.77 ->    45.13    +0.65 +-0.06   |     55.15 ->    55.15    +0.00 +-0.00   |    79.4% ->   80.3%   +0.9 +-0.3
centre          43.64 ->    41.50    +2.14 +-0.07   |     55.09 ->    55.09    +0.00 +-0.00   |    81.9% ->   86.0%   +4.2 +-0.3
corner          44.57 ->    43.35    +1.22 +-0.07   |     55.18 ->    55.18    +0.00 +-0.00   |    81.2% ->   83.1%   +1.9 +-0.3
switcher        44.77 ->    44.18    +0.59 +-0.06   |     55.09 ->    55.09    +0.00 +-0.00   |    80.3% ->   81.5%   +1.2 +-0.2
favourites      44.55 ->    21.79   +22.76 +-0.12   |     55.12 ->    55.12    +0.00 +-0.00   |    81.4% ->   98.5%  +17.2 +-0.4
none            44.28 ->    44.30    -0.03 +-0.01   |     55.05 ->    55.05    +0.00 +-0.00   |    81.3% ->   81.2%   -0.1 +-0.1
scanner         44.30 ->    44.32    -0.02 +-0.01   |     55.06 ->    61.24    +6.19 +-0.07   |    81.7% ->   94.2%  +12.5 +-0.3
loose           44.27 ->    44.28    -0.02 +-0.01   |     55.72 ->    61.72    +6.00 +-0.08   |    82.0% ->   92.7%  +10.7 +-0.3
density         44.35 ->    44.36    -0.01 +-0.01   |     44.25 ->    49.86    +5.61 +-0.08   |    49.4% ->   67.1%  +17.7 +-0.4
learner         44.42 ->    44.44    -0.02 +-0.02   |     44.28 ->    44.36    +0.09 +-0.02   |    49.4% ->   49.5%   +0.2 +-0.1

Gain in bot shots: before (--change 0.05 --keep-layouts 0.98 --keep-older 1) -> after (--change 0.05 --keep-layouts 1 --keep-older 0.98).
edges       games   1 to  50   +0.485 ->   +0.647  difference  +0.162 +-0.049  z   +3.3
edges       games  26 to  50   +0.727 ->   +0.930  difference  +0.203 +-0.081  z   +2.5
centre      games   1 to  50   +2.011 ->   +2.140  difference  +0.129 +-0.040  z   +3.2
centre      games  26 to  50   +2.853 ->   +2.900  difference  +0.047 +-0.057  z   +0.8
corner      games   1 to  50   +1.179 ->   +1.223  difference  +0.044 +-0.041  z   +1.1
corner      games  26 to  50   +1.370 ->   +1.396  difference  +0.026 +-0.065  z   +0.4
mean of edges, centre, corner   +1.225 ->   +1.336  difference  +0.112 +-0.025  z   +4.4
switcher    games   1 to  50   +0.612 ->   +0.593  difference  -0.019 +-0.040  z   -0.5
switcher    games  26 to  50   +0.979 ->   +0.871  difference  -0.109 +-0.060  z   -1.8
favourites  games   1 to  50  +22.764 ->  +22.760  difference  -0.004 +-0.006  z   -0.6
favourites  games  26 to  50  +24.650 ->  +24.644  difference  -0.007 +-0.008  z   -0.8
none        games   1 to  50   -0.025 ->   -0.026  difference  -0.000 +-0.007  z   -0.0
none        games  26 to  50   -0.003 ->   -0.002  difference  +0.002 +-0.006  z   +0.3
scanner     games   1 to  50   -0.012 ->   -0.019  difference  -0.007 +-0.008  z   -0.9
scanner     games  26 to  50   -0.001 ->   -0.010  difference  -0.008 +-0.008  z   -1.0
loose       games   1 to  50   -0.018 ->   -0.016  difference  +0.002 +-0.006  z   +0.4
loose       games  26 to  50   -0.009 ->   -0.007  difference  +0.002 +-0.005  z   +0.3
density     games   1 to  50   -0.009 ->   -0.008  difference  +0.000 +-0.008  z   +0.0
density     games  26 to  50   -0.007 ->   -0.021  difference  -0.014 +-0.009  z   -1.6
learner     games   1 to  50   +0.008 ->   -0.020  difference  -0.028 +-0.012  z   -2.3
learner     games  26 to  50   +0.022 ->   -0.007  difference  -0.028 +-0.017  z   -1.7

Gain in opponent shots, whole series: before -> after.
scanner       +6.189 ->   +6.188  difference  -0.001 +-0.022  z   -0.1
loose         +6.004 ->   +6.002  difference  -0.001 +-0.030  z   -0.0
density       +5.639 ->   +5.612  difference  -0.027 +-0.033  z   -0.8
learner       +0.087 ->   +0.088  difference  +0.000 +-0.004  z   +0.1
```

## Verdict

**Keep**, by the rules of the brief: z +5.0 on set A, z +4.4 on set B, no veto. The price is a worse start after a change of habit. If you weigh that start higher than steady habits, a `keep_layouts` between 0.98 and 1 is the lever; it is untested.

## Checkpoint state

- Committed: this file and `turn-008.patch`.
- Uncommitted: the code changes in `src/` and `tests/`, equal to the patch.
- Outside the repo: `/tmp/turn008_edit.py`, my edit script. It can be deleted.

## Next step

Measure an opponent who changes habits more than once (for example every 25 games) before tuning the memory further. `switcher` changes once, and this turn doubled the loss in the 5 games after a change. If that opponent loses shots against the bot of turn 007, try `--keep-layouts 0.99`. It needs a new simulated opponent, so it is your decision.

## Resume note

Everything is measured. If the review needs a check first: `cargo build --release`, then the first command above with `--set B`.

## Orchestrator review

Ruling: **DISCARD**. The patch is recorded and not applied. The sub-agent proposed a keep, and by the letter of the brief it is one: the primary number is up by more than 3 standard errors on set A and more than 2 on set B, and no guard fails. I overrule it.

Why:

- The user's guard for the learning is: it must not make the bot weaker against an opponent who changes habits. This change gains about 0.12 shots per game against steady habits and pays for it right after a change: in the first 5 games after the switch the bot goes from 0.56 to 1.19 shots worse than a bot without memory (set A, z = -4.3). That is the spot where turn 007 already failed half of its hypothesis. A bot that is more than one shot worse than a stranger for five games is what the guard is there to stop.
- The guard I wrote into the brief looks at games 26 to 50 as one block. On set A the later games earn the loss back by game 50. On set B they do not: the fresh reviewer ran `--keep 1` there and got -1.22 +-0.19 for games 26 to 30 (kept bot: -0.45, so about 0.77 worse), and the four blocks from game 31 to 50 give back only about -0.02, +0.07, +0.17 and +0.01. On set B it passes at z = -1.8 against a limit of -2 (-0.109 +-0.060). The two sets disagree in sign (+0.078 on set A). So the guard passed narrowly and was too coarse for the question.
- The hypothesis had two parts. "Gains more against steady habits" held (`edges` +0.18 / +0.16, `centre` +0.17 / +0.13; `corner` +0.05 / +0.04 is inside the noise). "Loses nothing after a change" did not.
- Only one kind of change is in the benchmark, and one change per series. An opponent who changes more often would pay the cost more often. Not measured.

Not checked by me: I did not re-run the sub-agent's numbers, because a discard changes nothing on the branch. They are the sub-agent's own, from the commands in this file.

What kind of ruling this is: "weaker" is measured against a bot without memory. The kept bot is also worse than that in games 26 to 30 (-0.56 / -0.45), and turn 007 was kept on its 25-game mean. Against the kept bot, the candidate shows no loss over games 26 to 50 when the two sets are pooled (about -0.015 +-0.044), and it still gains +1.02 / +0.87 over a bot without memory there. So this is not a plain guard failure. It is a judgement made after seeing the data: a loss that doubles in the 5 games after a change outweighs +0.12 shots against steady habits. The guard for the next learning turn now has a limit for the first block after a change (see the charter).

What stays: the finding, and a rough way to try it. `learn --keep 1` is close to the discarded setting for bot shots in series of up to about 100 games; it also stops the fading of the opponent's shots and has no fade for layouts older than 100 games. The exact setting is in `turn-008.patch`. The change in `tests/play.rs` that the sub-agent asked me to rule on goes with the patch and is not applied.

Fresh review (after the ruling): the discard is defensible; the reviewer re-ran the main numbers on both sets and they match. Its corrections are in the text above.
