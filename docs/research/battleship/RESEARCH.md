# Research charter: battleship - the strongest fast shooting strategy

**Status: COMPLETE** (2026-12-25, after 20 project turns, the budget).

- Hypotheses: 8 (research turns 001 to 008). Kept 6, discarded 2 (002 `posterior`, 008 no fading).
- Strength, 10,000 games, set A / set B: baseline `hunt-parity` 61.06 / 61.16 shots. Best measured: `playout` 43.72 / 43.92 (p95 per move 49 to 60 ms). Default of the bot: `density-mixed` 44.27 / 44.48 (p95 under 0.01 ms).
- Learning, gain over 50 games, set B: `edges` +0.48, `centre` +2.01, `corner` +1.18, `favourites` +22.76, `switcher` +0.61 (games 26 to 50: +0.98), `none` -0.03 shots for the bot; `scanner` +6.19, `loose` +6.00, `density` +5.64 shots for the opponent.
- Open: the first 5 games after a change of habit (about 0.5 shots worse than a bot without memory); see `../ROADMAP.md`.
- Final report: `report/index.html`.

This file is the master record of the research loop.
Only the orchestrator (main agent) edits this file.
Sub-agents never edit it.

The loop follows `skills/autoresearch/SKILL.md` of `monodyle/agentic-framework` at commit `c367347`.
The branch `claude/funny-hawking-mstu3p` stands for `main` wherever the skill says `main`.

## Input contract (filled by the orchestrator from the user's prompt)

The user asked for a run without questions, so the orchestrator filled every field and records the choices here.

1. Topic: the shooting strategy of the bot. Later topics (speed, learning) reuse this charter; the "Current topic" section says which one is active.
2. Primary metric: mean shots to sink the whole fleet, lower is better. Command: `./target/release/battleship bench --games 10000 --set A --strategies <reference>,<candidate>`.
3. Constants: release build; 10,000 games; seed set A to choose and seed set B to confirm; reference and candidate in one command, so they shoot at the same fleets; fleets are uniform random layouts; 4 threads for strength, `--threads 1` for the speed guard.
4. Guard: see "Guard metric" below. The user gave the guards in the prompt.
5. Budget: 20 turns for the whole project, build turns included. Stop sooner if the four goals are met and 5 turns in a row bring no gain.
6. Project path: `/home/user/battleship`, a git repo, clean at setup.

## Current topic

- Topic: strength of the shooting strategy.
- Goal / primary metric: mean shots to sink the fleet over 10,000 games of seed set A, lower is better. Also report the median, the p95, the mean of the worst 5%, and the win rate against the reference.
- Status: turn 001 kept, turn 002 discarded. The topic changes to learning with turn 003, see "Topic 2" below.
- Turn budget: 20 project turns, see `../ROADMAP.md` for the count.
- Constants (fixed for every turn): release build (`cargo build --release`), `bench --games 10000`, set A to choose, set B to confirm, 4 threads for strength, `--threads 1` for speed, machine with 4 cores and 15 GB RAM.
- Seed/input protocol: the boards come from fixed seeds, and the benchmark has no cache, so every run plays every game. The benchmark is deterministic: the same command gives the same shot counts. A repeat run therefore measures nothing new about strength. The check against luck is the second seed set.
- Guard metric: any failure = discard regardless of the primary metric.
  1. `cargo test --release` passes.
  2. The `illegal` column of the benchmark is 0.
  3. The strategy gets only a `Knowledge` (shots and answers). It does not reach a `Fleet` or `TargetBoard` by any path.
  4. Speed: p95 of the time for one move is under 100 ms in every phase (`shots 1-15`, `16-40`, `41+`), measured with `--threads 1`.
- Noise band: for strength, the paired standard error of the game-by-game difference on the same boards, printed by the benchmark. KEEP needs a gain of more than 3 standard errors on set A and more than 2 on set B, with the same sign. Inside that = tie = discard. For speed, the band comes from the repeat runs of turn 000.
- Canonical baseline (turn 000), 10,000 games: `random` 95.36 (set A) / 95.37 (set B); `hunt` 66.33 / 65.95; `hunt-parity` 61.06 / 61.16. All p95 move times under 0.002 ms. The benchmark repeats byte for byte, with any thread count. Paired standard error of `hunt-parity` against `hunt`: 0.13 shots.
- Current kept state: strategies `random`, `hunt`, `hunt-parity`, `density`. `posterior` (turn 002) is in the list for the record, and is not the default. Reference to beat: `density`, 44.06 shots on set A and 44.27 on set B at 10,000 games (44.28 on set A at 400,000 games).
- Baseline artifacts kept on main: `docs/research/battleship/baseline/`.

## Topic 2: learning (from turn 003)

- Topic: what the memory of one opponent is worth over a series of games.
- Primary metric: gain in shots the bot needs, memory used against memory ignored, over series of 50 games from the same seeds. Command: `./target/release/battleship learn --set A --series 400`. Higher is better.
- Opponents with a placing habit, which the shooting can learn: `edges`, `centre`, `corner`, `favourites`. Opponents with a shooting habit, which the placement can learn: `scanner`, and in part every searcher.
- Keep rule: the mean gain over the opponents with the habit in question is above 0 by more than 3 standard errors on set A and more than 2 on set B, and no single one is below 0 by more than 2 standard errors.
- Guards: against opponents without the habit (`none` first of all) the gain is not below -0.10 shots (or -0.5 points of win rate for placement); against `switcher` the gain over the whole series is not below -0.10 shots; tests pass; no illegal shots; p95 per move under 100 ms; the plain `bench` numbers do not move.
- Baseline (turn 8 of the project, 400 series, set A), shots of the bot without memory: `none` 44.37, `edges` 46.14, `centre` 42.50, `corner` 44.65, `favourites` 44.39, `scanner` 44.34, `density` 44.26, `switcher` 44.27. The searchers need about 55 shots against the bot; the bot wins about 81% of the games against them and 50% against `density`.
- Guard added after turn 008, for any later learning turn: against `switcher`, the gain in the first block of 5 games after the change (games 26 to 30) is not lower than before by more than 2 standard errors, on both sets. A mean over games 26 to 50 alone is too coarse.
- The benchmark is deterministic. The standard error is taken over series.
- Default shooter from turn 005: `density-mixed`. `density` stays in the list as the fixed reference.
- Current kept state (turn 003): the bot weighs the places of each ship by a map fitted to the remembered layouts (`src/habits.rs`, weighted `density`), and old games fade (`keep` 0.98). Turn 004: when the remembered search of the opponent has a pattern beyond chance, the bot keeps the one of 20 random layouts that this search finds last (`src/hiding.rs`).

## Roles

- Orchestrator (main agent, on the branch): picks hypotheses, creates worktrees, launches sub-agents, reviews results, applies kept patches, copies checkpoints, updates this file. Never runs experiments itself.
- Sub-agent (one per turn, headless, in its own worktree): runs the experiments; may edit any file in its worktree; commits ONLY its own progression file and patch. Never touches the main worktree, never pushes, never edits this charter.
- `pi` is not installed on this machine. By the user's rule the sub-agent is `claude -p --model claude-opus-5-6`. It gets a list of allowed tools (file tools, cargo, git, the benchmark binary, common shell tools) in place of `--approve`.
- A second fresh sub-agent reviews each kept change before it is pushed (a rule of the user, not of the skill).

## Layout

- `docs/research/battleship/RESEARCH.md` - this charter.
- `docs/research/battleship/progression/` - `turn-NNN.md` + `turn-NNN.patch` per turn.
- `docs/research/battleship/TURN_BRIEF_TEMPLATE.md` - brief template for sub-agents.
- `docs/research/battleship/baseline/` - canonical artifacts (tracked).
- `docs/research/battleship/report/index.html` - final visual report.
- `docs/research/ROADMAP.md` - ranked list of work for the whole project, and the count of turns.
- `docs/research/SKILL-NOTES.md` - notes on the skill for the session that improves it.
- Worktrees at `/home/user/worktrees/turn-NNN`, branch `research/turn-NNN`.
- Briefs and logs in `logs/` (not tracked).

## Turn process

1. Read the latest checkpoint; pick ONE hypothesis from its "Next step" or from the roadmap.
2. `git worktree add /home/user/worktrees/turn-NNN -b research/turn-NNN claude/funny-hawking-mstu3p`
3. Fill the brief template; save to `logs/research-turn-NNN-brief.md`.
4. Run the sub-agent in the worktree with the brief; log to `logs/research-turn-NNN.log`.
5. Review: `git show research/turn-NNN:docs/research/battleship/progression/turn-NNN.md`. Check for measurement artifacts before accepting the verdict. Re-run the confirm command on set B.
6. KEEP: `git apply` the patch; copy checkpoint + patch into `progression/`; append an "Orchestrator review" section; fresh review; commit; update the achievements table. The kept change is the new reference.
   DISCARD: copy the checkpoint (+ patch, unapplied) as a record; commit; update the table.
7. Preserve needed artifacts, then `git worktree remove --force ...` and `git branch -D research/turn-NNN`.
8. Blocked turn: resume the same worktree with a resume brief carrying the orchestrator decision.
9. Repeat until budget, user stop, or plateau (5 turns in a row without gain).

## Scoring rules

- One hypothesis per turn; two changes void the result.
- Strength is compared game by game on the same boards. Report the mean difference, its standard error, and z.
- Choose on set A, confirm on set B. The sub-agent may look at set A as often as it likes and runs set B once, at the end.
- Timing comes from `Instant` around each `next_shot` call inside the benchmark. Use `--threads 1` for the speed guard, with no other heavy process running.
- Environment gates: at least 2 GB free RAM and a 1-minute load average under 1.0 before a speed run. Poll 15 s up to 5 min. Strength runs need no gate, because they are deterministic.
- Verify every flag against `battleship help` before running.

## Edit rules

Sub-agents may edit in their worktree: everything under `src/` and `tests/`, `Cargo.toml`, and their own progression file and patch (the only files they commit).
Sub-agents must NOT: edit this charter or other turns' files; touch the main worktree; push; commit code (code goes into the patch only); weaken a test or a guard to pass.
Orchestrator may edit on the branch: this charter, progression copies, kept patches, the roadmap, and the skill notes.
Out-of-scope levers (a change of the rules of the game, a change of the benchmark boards) need the user.

## Checkpoint and resume

The newest `turn-NNN.md` is the checkpoint: worktree, branch, base commit, what was done, measurements, verdict, next step, resume note.
A lost agent reads this charter, then the newest turn file, then continues from its "Next step".
Turn 000 is the baseline of the untouched project.

## Findings

- Turn 000: the benchmark is deterministic. With 10,000 paired games a difference under about 0.4 shots cannot be kept (3 standard errors of 0.13). The error is smaller for two strategies that make the same choices in most games.
- Turn 000: at 10,000 games the gain of `hunt-parity` over `hunt` differed by 0.48 shots between set A and set B. With 400,000 games the sets agree (4.95 and 4.93). So one set alone can mislead by half a shot.
- Turn 001: counting placements ship by ship (`density`) saves 17 shots against `hunt-parity`. The weight for a crossed open hit has a flat best range from 5 to 8. At weights 5 to 8 the tie-breaks tried differ by about 0.05 shots; at weight 3 by about 1 shot, and "nearest to the edge" cost 0.27 shots at weight 100. With the rule "a sunk ship lies on cells hit before its sinking shot", no position in 10,000 games left the cells of a sunk ship unclear.
- Turn 001: of the 27 misses per game of `density`, 21.6 come while hunting with no open hit, and 8 of those with one ship afloat. A better count of layouts cannot help in that last phase.
- Review of turn 001: `density` can shoot a cell that no ship can hold. Example: only the carrier is afloat, A1 is an open hit, and the misses leave A1-E1 as its only place; `density` answers E6, because placements that miss the hit still count. The shot is legal and the cost in the benchmark is small, but it is wrong advice in the battle helper. A count of full layouts (turn 002) removes this.
- Turn 002: shooting the cell with the highest share of the full layouts (`posterior`, exact count or 2,000 drawn layouts) needs 0.2 to 0.3 shots more than `density` (set A +0.299 +-0.104, set B +0.203 +-0.103; a variant with 500 draws over 40,000 games of set A: +0.213 +-0.052). The shares are right (checked against a brute force). In the 500-draw run, exact shares finish a found ship 0.8 shots sooner, and the hunt then takes 0.9 shots longer. Six changes of the score (ship weights, entropy of the answer) did not help. Greedy shooting on exact shares did not beat greedy shooting on the `density` counts; the cause is open. The 500-draw run, the hunting/finishing split and the probes were made with trial programs that are not in the repo, so they cannot be re-run from it.
- Turn 002: for the last ship, the best order found by a beam search (not proven optimal) reaches the first hit after 9.25 shots against 9.34 for greedy, on 384 positions; no standard error was computed. Not worth a turn.
- Turn 002: drawn shares break exact ties by noise. Cells within 0.005 of the best share must count as tied, or the tie rule is lost.
- Turn 003: weights from remembered layouts save shots against placing habits, 400 series of 50 games: `edges` +0.68 / +0.64 (set A / set B), `centre` +1.31 / +1.35, `corner` +1.39 / +1.22, `favourites` (three exact layouts) +22.68 / +23.09. Against `none` the cost is -0.02 / 0.00. The weights must be gated by evidence: weights that are always trusted cost 0.3 to 0.6 shots against `none` (trial program outside the repo, 100 series; cannot be re-run).
- Turn 003: after a change of habit the bot is about 0.9 shots worse than without memory for the first 5 games, then level to game 50 (average -0.19 / -0.18 over the 25 games after the switch). It learns the new habit later: in series of 100 games the gain in games 51 to 100 is +1.26 +-0.09 (sub-agent, 200 series, set A; the reviewer measured +1.16 / +1.21 with 400 series). Fading (`keep` 0.98) trades the loss against the gain on steady habits.
- Turn 003: `posterior` with the same weights showed no gain over weighted `density` (60 trial series, all four differences within about one standard error) and took about 17 times as long. Trial program outside the repo; cannot be re-run.
- Turn 004: placing the fleet where the opponent searches late costs an opponent with a fixed search order (`scanner`) +6.14 / +6.19 shots (set A / set B, 400 series of 50 games), win rate 81% -> 93%. Against `density` as the opponent: +5.56 / +5.62 shots, win rate 50% -> 68%. Against the six opponents with a random search the bot places exactly as before (gain 0.00), because a test for a pattern gates the use.
- Turn 004: `density` loses those shots at the end of a game, not in its opening: it always leaves the same kind of cells for last. That is a weakness of the default shooter against any player who learns it.
- Turn 004: the price is a more predictable bot. Its most used cell holds a ship in up to 41% of its layouts against these opponents, against 21% for uniform layouts. In a side measurement, a shooter that has learned 50 of these layouts removes the whole gain and leaves the bot 0.3 to 0.9 shots worse than with uniform layouts. Turn 14 of the project added such an opponent (`learner`) and measured it in play: see below.

- Turn 14 of the project (build, no research turn): against `learner`, the learning bot on the other side, a bot without memory wins 32% of the games and needs 49.9 shots (44.3 against uniform layouts). The learner hides its fleet where `density` looks last. This is the turn 004 result with the roles swapped (a consistency check). With memory on both sides the win rate is 50%, as it must be. Against `loose`, a searcher with noise of up to 15 places on each cell of its order, the placement gains +6.05 / +6.08 shots (A / B), as against the exact `scanner`.
- Turn 14 of the project: the cost of predictable layouts, in play. The learner also learns our layouts. Against our hidden fleets it needs 49.74 shots, where plain `density` needs 49.83 (games 26 to 50: 51.25 against 51.32). So over a series in which both sides adapt, learning our layouts does not take the placement gain back. The side measurement of turn 004 (frozen memory, 50 layouts) said it would; the cause of the gap is not tested.
- Turn 005: `density-mixed` (while hunting, a random choice among cells within 10% of the best score, one checkerboard colour per game, a random lean to the border; a found ship is finished as before) takes back what a learning opponent wins from a fixed search. Shots the bot needs against `learner`: 49.67 -> 44.54 (set A), 49.55 -> 44.40 (set B). Cost on uniform layouts: +0.07 +-0.02 shots (400,000 games, each set; my 100,000-game run of set B: +0.12 +-0.03).
- Turn 005: about 60% of that gain exists because the mixed search stays under the learner's own test for a pattern. With the test off the gain is about 2.1 shots, and a careful hider could still win at least 3.8 shots, 4.4 when it picks from 100 layouts (side runs of the sub-agent).
- Turn 005: the border lean makes the unknown-opponent bot better against `edges` (46.16 -> 45.77 on set B) and worse against `centre` (42.45 -> 43.64). With memory most of the loss goes (41.10 -> 41.63).
- Turn 006: one step of playouts on top of `density` saves 0.35 shots: 44.06 -> 43.72 (set A), 44.27 -> 43.92 (set B), z = -5.0 / -5.3 at 10,000 games. About three quarters of the gain sit in shots 16 to 40 and one quarter in shots 11 to 15, both while hunting and while finishing a ship. After shot 40 playouts add nothing. More layouts or more candidates add little (judged gain -0.40 to -0.44 at twice the time).
- Turn 006: a margin matters most with few layouts. With 1,024 layouts, playouts from shot 0 and no margin, another cell than `density` was shot in 97% of the hunting shots before shot 15, and the gain was gone (+0.11 +-0.09 judged, 100 games, reviewer). With the kept settings (2,048 layouts, from shot 10) a margin of 0 still gives -0.33 +-0.05, against about -0.40 with the margin of 1.5.
- Turn 006: a low-noise judge for shooting changes. The gain of a shooter over `density` is the sum over its moves of what each move saves when `density` plays on; each term is estimated on fresh layouts. Standard error 0.02 at 300 games, against 0.4 for played games. Checked against 3,000 played games (-0.50 +-0.12 played, -0.37 judged). Command: `battleship playout`.
- Turn 006: speed. p95 per move 49 ms (sub-agent, set A) and 60 ms (my run, set B) on one thread; single moves up to 0.3 s. On a busy machine the p95 doubles.
- Turn 007: a test for a change of habit over the last 100 layouts (two habits against one, on 5 broad waves of the map) lets the bot learn a reversed habit from about 6 games after the switch. Gain against `switcher` in games 26 to 50: -0.15 -> +0.94 (set A), -0.12 -> +0.98 (set B). Steady habits: no loss detected over 50 games (`edges` -0.003 +-0.008 on set A, -0.009 +-0.010 on set B). In series of 150 games the reviewer measured -0.05 +-0.03 (games 51 to 75), -0.03 +-0.02 (101 to 125) and -0.03 +-0.02 (126 to 150) for `edges`, so a loss of a few hundredths in long series is not excluded. `none`: -0.01 / -0.03.
- Turn 007: the first 5 games after a switch cannot be saved this way (-0.61 -> -0.45 on set B). Reacting sooner (first belief 10% in place of 5%, or a doubt stage) costs steady `edges` more than it gives.
- Turn 007: a test that fits all 24 numbers of the map did not see a full reversal for about 20 games; every fitted number costs evidence. Counting old layouts a little less at every doubt costs steady habits; a clear decision does not.
- Turn 008: without fading for the last 100 layouts the bot gains 0.11 to 0.13 shots more against steady habits (`edges` +0.18 / +0.16, `centre` +0.17 / +0.13, `corner` inside the noise), and is 0.6 shots worse in the first 5 games after a change of habit (-0.56 -> -1.19 on set A). Fading still protects the games right after a change, for the switch from the edges to the middle (the only one measured in shots); the change test alone does not. On set B the reviewer measured -1.22 +-0.19 for games 26 to 30 without fading, against -0.45 with it. Discarded for the user's guard.
- Turn 008: a guard over a block of 25 games hid a loss in its first 5 games. A guard on a course needs the worst block, not only the mean.

## Final report (required deliverable)

On completion: self-contained HTML at `docs/research/battleship/report/index.html`, committed and browser-verified.

## Achievements log

| Turn | Topic | Change (one line) | Before | After | Verdict |
|------|-------|-------------------|--------|-------|---------|
| 000 | strength | baseline, no code change | - | `hunt-parity` 61.06 (A) / 61.16 (B) | baseline |
| 001 | strength | `density`: count the placements of each ship afloat, weight 6 per crossed open hit | 61.06 (A) / 61.16 (B) | 44.06 (A) / 44.27 (B) | KEEP |
| 002 | strength | `posterior`: shoot the highest share of the full layouts that fit the answers | 44.06 (A) / 44.27 (B) | 44.36 (A) / 44.48 (B) | DISCARD (code kept for the helper and the learning, not as default) |
| 003 | learning | weights per placement from the remembered layouts, in `density`; old games fade | gain 0 | soft habits +0.6 to +1.4 shots, exact repeats +23, no habit -0.02 / 0.00 (A / B) | KEEP |
| 004 | learning | place the fleet where the remembered search of the opponent comes last (best of 20 layouts, gated by a test for a pattern) | gain 0 | `scanner` +6.14 / +6.19 shots for the opponent (A / B), `density` +5.56 / +5.62, random searchers 0.00 | KEEP |
| 005 | learning | `density-mixed` as the default: random choice among near-best cells while hunting | 49.67 (A) / 49.55 (B) shots against `learner` | 44.54 (A) / 44.40 (B); uniform layouts +0.07 to +0.12 shots | KEEP |
| 006 | strength | `playout`: play fitting layouts to the end with `density` for the best few cells | 44.06 (A) / 44.27 (B) | 43.72 (A) / 43.92 (B); p95 per move 49 to 60 ms | KEEP (in the list; default unchanged) |
| 007 | learning | test for a change of the placing habit; after a change only the layouts since then count | `switcher` games 26 to 50: -0.15 (A) / -0.12 (B) | +0.94 (A) / +0.98 (B); steady habits unchanged | KEEP |
| 008 | learning | no fading for the last 100 layouts | mean gain against `edges`, `centre`, `corner` +1.26 (A) / +1.23 (B) | +1.39 (A) / +1.34 (B); first 5 games after a change -0.56 -> -1.19 (A) | DISCARD (orchestrator overruled a keep by the letter) |
