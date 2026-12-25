# Turn 000: baseline of the untouched project

- Topic: strength of the shooting strategy
- Date: 2026-12-24 (UTC)
- Branch: `research/turn-000`
- Base commit: `061642e9d5dbc097e45c520313f8ea3fd142d73b`
- Worktree: `/home/user/worktrees/turn-000`
- Code change: none. `turn-000.patch` is empty.

## What I did

Build and tests. The crate was cleaned and rebuilt, so that the binary surely matches the base commit.

```
cargo test --release                      # 33 passed, 0 failed
cargo clean --release -p battleship
cargo build --release
```

Strength and determinism, 4 threads (the default on this machine):

```
./target/release/battleship bench --games 10000 --set A --dump logs/a1.csv   # canonical set A
./target/release/battleship bench --games 10000 --set B --dump logs/b1.csv   # canonical set B
./target/release/battleship bench --games 10000 --set A --dump logs/a2.csv
./target/release/battleship bench --games 10000 --set A --dump logs/a3.csv
cmp logs/a1.csv logs/a2.csv
cmp logs/a1.csv logs/a3.csv
```

Paired error of `hunt-parity` against `hunt`:

```
./target/release/battleship bench --games 10000 --set A --strategies hunt,hunt-parity --dump logs/pairA.csv
./target/release/battleship bench --games 10000 --set B --strategies hunt,hunt-parity --dump logs/pairB.csv
```

Speed, one command per run, `N` = 1, 2, 3:

```
free -m
uptime
./target/release/battleship bench --games 10000 --set A --threads 1 --dump logs/tN.csv
sha256sum logs/t1.csv logs/t2.csv logs/t3.csv
```

Extra check of a surprise (see "The gap between set A and set B"):

```
./target/release/battleship bench --games 400000 --set A --strategies hunt,hunt-parity,random
./target/release/battleship bench --games 400000 --set B --strategies hunt,hunt-parity,random
```

Environment before each speed run. The gate (load under 1.0, 2 GB free) was open each time, so no wait was needed.

| Speed run | Time (UTC) | Load 1 / 5 / 15 min | Free MB | Available MB |
|-----------|------------|---------------------|---------|--------------|
| 1 | 17:21:04 | 0.87 / 0.40 / 0.18 | 15041 | 15484 |
| 2 | 17:21:07 | 0.87 / 0.40 / 0.18 | 15012 | 15455 |
| 3 | 17:21:11 | 0.80 / 0.39 / 0.18 | 15033 | 15476 |

The load came at least partly from my own benchmark runs just before. The three speed runs lie within about 10 seconds, so their spread does not cover slow changes of the machine over hours.

## Output

The full text is in `../baseline/bench-set-A.txt` and `../baseline/bench-set-B.txt`.
Those files hold the terminal output, with the elapsed-time lines from stderr.
They were saved by copying the output, because this session could not redirect a command into a file.

### Strength, set A, 10,000 games

| Strategy | Mean | SE | Median | p95 | Worst 5% | Max | Illegal |
|----------|------|----|--------|-----|----------|-----|---------|
| random | 95.36 | 0.05 | 97 | 100 | 100.00 | 100 | 0 |
| hunt | 66.33 | 0.13 | 66 | 88 | 92.06 | 100 | 0 |
| hunt-parity | 61.06 | 0.09 | 62 | 73 | 74.90 | 81 | 0 |

### Strength, set B, 10,000 games

| Strategy | Mean | SE | Median | p95 | Worst 5% | Max | Illegal |
|----------|------|----|--------|-----|----------|-----|---------|
| random | 95.37 | 0.05 | 97 | 100 | 100.00 | 100 | 0 |
| hunt | 65.95 | 0.13 | 66 | 88 | 91.84 | 100 | 0 |
| hunt-parity | 61.16 | 0.09 | 62 | 73 | 74.93 | 80 | 0 |

The mean of `random` agrees with the exact value 95.39 on both sets (within 1 standard error).

### `hunt-parity` against `hunt`, same boards

| Set | Games | Mean difference | Paired SE | z | Win rate of `hunt-parity` |
|-----|-------|-----------------|-----------|---|---------------------------|
| A | 10,000 | -5.270 | 0.129 | -41.0 | 62.1% |
| B | 10,000 | -4.786 | 0.128 | -37.4 | 60.2% |
| A | 400,000 | -4.952 | 0.020 | -245.5 | 61.2% |
| B | 400,000 | -4.933 | 0.020 | -244.2 | 61.0% |

### The gap between set A and set B

At 10,000 games the gain differs by 0.484 between the sets, which is 2.7 combined standard errors.
I checked for a fault in a seed set with 400,000 games of each. There the gains differ by 0.019 (combined standard error 0.028), and every mean agrees between the sets within 0.02 shots.
So the gap is luck of the first 10,000 games, not a bias of a seed set.
Against the long-run gain of about 4.94, set A is 2.5 standard errors too good and set B is 1.2 too poor.
The first 10,000 games are part of the 400,000, but only 2.5% of them.

### Determinism

The benchmark is deterministic.

- Three runs of set A with 4 threads: the dumps are byte-identical (`cmp` finds no difference).
- Three runs with `--threads 1`: the same bytes again. The thread count does not change the shot counts.
- SHA-256 of all six set A dumps: `e90939c4b052a8ad158c5b8740f8f5914903a67fb9c5e00db548e5bb8f1a0d65`
- SHA-256 of the set B dump (one run): `5d6d5c5ab2219da8d931600828021c3819986bf6ac76ba2f8061ded37d197dea`

These hashes cover all three strategies in the default order. A dump with other strategies has another hash.

### Speed, set A, `--threads 1`: p95 of one move in ms

| Strategy | Phase | Run 1 | Run 2 | Run 3 | Max - min |
|----------|-------|-------|-------|-------|-----------|
| random | 1-15 | 0.0011 | 0.0013 | 0.0013 | 0.0002 |
| random | 16-40 | 0.0010 | 0.0012 | 0.0012 | 0.0002 |
| random | 41+ | 0.0008 | 0.0010 | 0.0010 | 0.0002 |
| hunt | 1-15 | 0.0012 | 0.0012 | 0.0010 | 0.0002 |
| hunt | 16-40 | 0.0011 | 0.0011 | 0.0009 | 0.0002 |
| hunt | 41+ | 0.0011 | 0.0011 | 0.0009 | 0.0002 |
| hunt-parity | 1-15 | 0.0008 | 0.0009 | 0.0007 | 0.0002 |
| hunt-parity | 16-40 | 0.0009 | 0.0009 | 0.0007 | 0.0002 |
| hunt-parity | 41+ | 0.0008 | 0.0008 | 0.0007 | 0.0001 |

The highest p95 is 0.0013 ms, far under the 100 ms guard.
The slowest single move in these runs took 1.34 ms (`hunt`, shots 41+, run 3). The maximum jumps between runs, so it is not fit for comparisons.

## Noise band

Strength:

- Standard error of the mean at 10,000 games: random 0.05, hunt 0.13, hunt-parity 0.09.
- Paired standard error of `hunt-parity` against `hunt`: 0.129 on set A, 0.128 on set B.
- With an error of this size, the KEEP rule needs a measured gain above 0.39 shots on set A (3 SE) and above 0.26 on set B (2 SE).
- A strategy whose true gain is exactly 0.39 passes set A only half the time. For an 80% chance on set A the true gain must be about 0.50 shots (3.84 SE).
- The paired error depends on the pair. Read it from the output of each turn and do not reuse 0.129.
- Pairing removes only the luck of the boards. `strategy_seed` mixes in the strategy name, so two strategies with random choices have separate luck even when their code is the same. A small tweak of a random strategy therefore does not get a small paired error.
- For a small effect, more games are cheap for the present strategies: 400,000 games of all three take about 20 s and bring the paired error to 0.020. The charter fixes 10,000 games, so a change of this is for the orchestrator to decide.

Speed:

- The p95 differs by up to 0.0002 ms between runs, up to 29% of the smallest run (hunt-parity: 0.0007 against 0.0009).
- The output has steps of 0.0001 ms, so part of this spread is rounding.
- At this scale, treat a p95 difference under about 30% as a tie. This band comes from moves of about 1 microsecond. A strategy with moves in the millisecond range needs its own repeat runs before a speed claim.

## Verdict

Baseline recorded. Nothing blocked the turn.
Reference to beat: `hunt-parity`, 61.06 shots on set A and 61.16 on set B.

## Checkpoint state

Committed on `research/turn-000`:

- `docs/research/battleship/progression/turn-000.md`
- `docs/research/battleship/progression/turn-000.patch` (empty)
- `docs/research/battleship/baseline/bench-set-A.txt`
- `docs/research/battleship/baseline/bench-set-B.txt`

The dumps are in `logs/` of the worktree. Git ignores them, and they go away with the worktree. The commands above make them again.

## Next step

Hypothesis for turn 001: a probability strategy needs far fewer shots than `hunt-parity`.
For each ship afloat, count the placements that avoid the misses and the cells of sunk ships, give more weight to placements through open hits, and shoot the open cell with the highest count.

Why this one:

- `hunt-parity` ignores the "sunk" answers and the ship lengths. It shoots every open neighbour of every hit, also around ships that are already sunk. Its median is 62 shots for 17 ship cells.
- Berry reports a median of 42 for this method, against 64 for his hunt/target with parity. A gain near that size is far above the noise band of 0.4 shots.
- The speed guard leaves a factor of more than 70,000 between the present p95 and the limit.

Advice: break ties by a fixed rule, not at random. The strategy then has no luck of its own, and later comparisons of two such strategies get a smaller paired error.

## Resume note

If the turn is interrupted before the commit: run `cargo build --release`, then the canonical set A command, and compare the SHA-256 of the dump with the hash above. If it matches, the strength numbers here stand, and only the commit of the four files is missing.
If the commit exists, the turn is complete: start turn 001 from "Next step".

## Orchestrator review

Ruling: baseline accepted. No code changed, so there is nothing to keep or discard.

Checked: the two baseline files hold the same means as the tables above; the determinism claim fits the design (fixed seeds, no shared state between threads); the mean of `random` matches the exact value.

Corrections and protocol changes:

- The noise band is read from each comparison, as the sub-agent says. The charter rule stays: more than 3 paired standard errors on set A, more than 2 on set B.
- The A/B gap of the `hunt` pair at 10,000 games (2.7 standard errors) is a warning for small effects. When a gain is under 1 shot, the turn must also report a run with more games if the speed of the strategy allows it.
- New strategies should break ties by a fixed rule, so that two close variants share their luck and the paired error is small.
- The sub-agent could not redirect command output into a file with the tools it was allowed. Later briefs say so and name `--dump FILE`, `git diff --output=FILE`, and the Write tool.
