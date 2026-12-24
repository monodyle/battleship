# Research charter: battleship - the strongest fast shooting strategy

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
- Status: turn 001 kept. Next: turn 002.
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
- Current kept state: strategies `random`, `hunt`, `hunt-parity`, `density`. Reference to beat: `density`, 44.06 shots on set A and 44.27 on set B at 10,000 games (44.28 on set A at 400,000 games).
- Baseline artifacts kept on main: `docs/research/battleship/baseline/`.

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

## Final report (required deliverable)

On completion: self-contained HTML at `docs/research/battleship/report/index.html`, committed and browser-verified.

## Achievements log

| Turn | Topic | Change (one line) | Before | After | Verdict |
|------|-------|-------------------|--------|-------|---------|
| 000 | strength | baseline, no code change | - | `hunt-parity` 61.06 (A) / 61.16 (B) | baseline |
| 001 | strength | `density`: count the placements of each ship afloat, weight 6 per crossed open hit | 61.06 (A) / 61.16 (B) | 44.06 (A) / 44.27 (B) | KEEP |
