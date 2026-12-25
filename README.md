# Battleship bot

A Battleship bot in Rust. It does four things:

1. It plays a full game against you in the terminal.
2. It helps you in a game you play somewhere else: you enter hit, miss, or sunk, and it gives the next shot.
3. It learns from an opponent: where the opponent puts ships and where the opponent shoots first.
4. It measures its strategies on many games with fixed seeds.

The rules: a 10x10 board; ships of 5, 4, 3, 3, and 2 cells; ships may touch; one shot per turn; the shooter hears "miss", "hit", or "sunk" with the name of the ship.

## Build

You need Rust (`cargo`).

```bash
cargo build --release
```

The program is then `./target/release/battleship`. All commands:

```bash
./target/release/battleship help
```

Cells are written as a column letter and a row number: `A1` is the top left cell, `J10` the bottom right.

## Play against the bot

```bash
./target/release/battleship play --place
```

You lay out your five ships one after another. For each ship you enter its first cell and a direction: `A1 h` runs to the right, `A1 v` runs down. Then you and the bot shoot in turn. Enter a cell such as `E5` to shoot. After each exchange of shots the game shows both boards side by side.

| In the game | What it does |
|---|---|
| `E5` | shoot at E5 |
| `b` | show both boards, with the list of ships sunk and afloat |
| `hint` | the cell the battle helper would shoot, with its hit chance |
| `?` | help |
| `q` | quit |

Other ways to start:

- `battleship play`: the program draws your fleet at random.
- `battleship play --fleet carrier:A1:h,battleship:B3:v,cruiser:D5:h,submarine:F7:v,destroyer:J1:v`: your fleet in one line.
- `battleship play --paper`: you keep your fleet on paper. The bot says its shot and you answer `m` (miss), `h` (hit), or `s destroyer` (sunk, with the ship). `u` takes back your last answer.
- `--bot-first`: the bot shoots first.
- `--no-boards`: do not show the boards after each exchange; `b` still shows them.

## Let the bot learn you

Give your name, and the bot remembers you between games:

```bash
./target/release/battleship play --place --opponent anna
```

After each finished game the bot saves where your ships lay and in which order you searched the board. The file is `battleship-memory/anna.txt` (plain text; `--memory-dir DIR` moves it). In the next game against the same name the bot:

- shoots first where you put ships before, if it sees a habit;
- places its own ships where you searched late, if it sees a habit in your shots;
- notices when you change where you put your ships, and then counts only the games since the change. This takes about 6 games.

It tells you at the start what it remembers and whether it sees a habit. If you won a game on paper, the bot asks you to type your fleet in, because it did not see all of it.

The bot uses what it knows of your ships only when you laid the fleet out yourself (`--place`, `--fleet`, or `--paper`).

## The battle helper

Use it when you play a real game somewhere else and want advice for each shot.

```bash
./target/release/battleship assist
```

The helper suggests a shot. You fire it in your real game and enter the answer:

| You enter | Meaning |
|---|---|
| `m` | miss |
| `h` | hit |
| `s destroyer` | sunk, with the ship (`s d`, `s car`, `s b`, `s cr`, `s sub` work too) |
| `C7 h` | you shot another cell than the suggested one: the cell first, then the answer |
| `u` | undo the last answer |
| `b` | show the board |
| `c` | show the hit chance of every open cell |
| `n` | new game |
| `q` | quit |

After each answer the helper prints the next shot, its hit chance, and the three next best cells. An answer takes a few milliseconds.

If the answers cannot all be true (no fleet fits them), the helper says so. It also names the cells where one other answer would make the board fit again, so you know where to look for the slip. Use `u` to take answers back.

The helper uses the default strategy. For the strongest shot found in this project, add `--strategy playout`. It needs about 0.35 fewer shots per game on random fleets. Most answers take under 60 ms; a rare one takes up to 0.3 s.

To get one shot for a position without the dialogue:

```bash
./target/release/battleship assist --once --shots E5:m,D4:h,D5:s:destroyer
```

## Measure the strategies

```bash
./target/release/battleship bench --games 10000
```

Every strategy shoots at the same 10,000 hidden fleets. The output has the mean number of shots to sink the fleet, the median, the worst 5%, the win rate of each strategy against each other, and the time per move. The seeds are fixed, so the same command gives the same numbers. `--set B` uses a second set of fleets.

```bash
./target/release/battleship learn --series 400
```

This plays series of 50 games against simulated opponents with habits, once with the bot's memory off and once with it on, from the same seeds. The difference is what the learning is worth. `battleship opponents` lists the opponents and `battleship strategies` the strategies.

## Results

Shots to sink a fleet, 10,000 uniform random fleets (seed set A / seed set B). Lower is better.

| Strategy | Mean shots (A / B) | Median | Time per move, p95 |
|---|---|---|---|
| `random` | 95.36 / 95.37 | 97 | under 0.01 ms |
| `hunt` | 66.33 / 65.95 | 67 | under 0.01 ms |
| `hunt-parity` | 61.06 / 61.16 | 62 | under 0.01 ms |
| `density` | 44.06 / 44.27 | 44 | under 0.01 ms |
| `density-mixed` (default) | 44.27 / 44.48 | 44 | under 0.01 ms |
| `posterior` | 44.36 / 44.48 | 44 | 1.7 ms |
| `playout` (strongest) | 43.72 / 43.92 | 43 | 49 to 60 ms |

`playout` tries the best few cells on up to 2,048 fleets that fit the answers, lets `density` play each to the end, and shoots the cell with the fewest shots. In full games it wins 51% against `density`. It is not the default, because it has no random choice.

`density-mixed` is `density` with a random choice among near-best cells, so that an opponent cannot learn where the bot looks first and last. Over 400,000 games it needs about 0.07 shots more than `density` on random fleets. Against an opponent that learns the bot's search it needs 44.5 shots where `density` needs 49.7. `battleship mixing` re-runs the numbers behind this choice.

What the learning gains over a series of 50 games against one opponent (400 series, set A / set B):

| Opponent habit | Gain |
|---|---|
| Ships tend to the edges | the bot needs 0.55 / 0.48 fewer shots |
| Ships tend to the middle | 1.83 / 2.01 fewer shots (see the note below) |
| Ships tend to one quarter | 1.39 / 1.18 fewer shots |
| Always one of three layouts | 22.7 / 22.8 fewer shots |
| Searches in a fixed order | the opponent needs 6.1 / 6.2 more shots |
| Searches in a personal order with noise | the opponent needs 6.1 / 6.0 more shots |
| Edges for 25 games, then the middle | 0.57 / 0.61 fewer shots over the series; 0.94 / 0.98 fewer in the 25 games after the change |
| No habit | no change (-0.01 / -0.03 shots) |

Note: the default search leans a little to the border. Against a player who hides in the middle, the bot therefore starts about 1 shot worse than `density` and wins most of that back once it knows the player. The larger gain in that row comes from the weaker start, not from better shooting.

Limit: in the first 5 games after an opponent changes habits, the bot needs about 0.5 shots more than a bot without memory. After that it learns the new habit.

Known results for comparison: Nick Berry reports a median of 42 shots for his probability density method and 64 for hunt and target with parity. Here `density` has a median of 44 and `hunt-parity` 62. His rules and his handling of sunk ships may differ; the gap of 2 shots is not explained.

The full record, with every change that was tried and dropped, is in `docs/research/`:

- `docs/research/ROADMAP.md`: what was done in each turn, and what is open.
- `docs/research/battleship/RESEARCH.md`: the rules of the measurements and the findings.
- `docs/research/battleship/progression/`: one file per research turn, with the raw numbers.
- `docs/research/battleship/report/index.html`: the final report, with charts. Open it in a browser.
- `docs/research/SKILL-NOTES.md`: notes on the research skill that drove the run.

## Sources

- Nick Berry, DataGenetics, "Battleship" (2011): the random, hunt/target, parity, and probability density strategies. `hunt`, `hunt-parity`, and `density` follow his descriptions.
- C. Liam Brown, "Battleship Probability Calculator": counting or sampling the full layouts that fit a board. `posterior` and the hit chances of the helper use this method.

The numbers here are the best this project found and measured. They are not proven to be the best possible.

## Code layout

- `src/engine/`: the rules. Board, ships, fleets, shots, random layouts.
- `src/strategy/`: the shooting strategies. A strategy sees only the shots and their answers.
- `src/bot.rs`, `src/arena.rs`: a bot that plays a full game, and games between strategies.
- `src/memory.rs`, `src/habits.rs`, `src/hiding.rs`, `src/learner.rs`: what the bot remembers of an opponent and how it uses it.
- `src/opponent.rs`, `src/learnbench.rs`, `src/bench.rs`: simulated opponents and the benchmarks.
- `src/ui/`, `src/cli/`: the terminal game, the helper, and the commands.
- `tests/`: the acceptance tests. Run them with `cargo test --release`.
