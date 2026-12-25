# Notes on the autoresearch skill

For the session that improves `skills/autoresearch/SKILL.md` in `monodyle/agentic-framework`.
The skill is used as it is at commit `c367347`. Line numbers are from that commit.
Each entry: the turn, the part of the skill used, what was in the way (with the line), what was done in its place and what it cost, and what worked.

"Project turn" counts all turns of this run. "Research turn" is the number the skill gives (`turn-NNN`).

## Setup (before project turn 3 / research turn 000)

Part used: "Input contract", "Setup (once per topic)", `references/charter-template.md`, `references/turn-brief-template.md`.

In the way:

1. **No fallback for a missing `pi`.** Line 34: "Smoke-test the mechanism: create a test worktree, run `pi -p --approve --no-session "Reply with exactly: OK"` inside it". `pi` is not installed here. The user's prompt gave the fallback (`claude -p --model claude-opus-5-6`), the skill gives none. The skill also does not say what `--approve` must allow. My first try gave the sub-agent every permission with one flag, and the safety layer of this session refused the call. I then wrote an explicit list of allowed tools (file tools, `cargo`, `git`, the benchmark binary, common shell tools). Cost: about 10 minutes and one refused call. Wanted: one line that names the permissions a sub-agent needs (edit files in its worktree, run the project's build and measure commands, commit on its branch), so that any runner can be configured.
2. **The noise band assumes a noisy metric.** Line 82: "Define a noise band from repeat runs (example: ±2 s)." Line 35: "N runs (default 3) of the constants setup, median as the canonical number." The strength benchmark here is deterministic: the same seeds give the same shot counts, so three runs are three copies and the band from repeat runs is 0. The real noise is the luck of the sample of boards. In its place: reference and candidate play the same boards, the band is the standard error of the game-by-game difference, and a second seed set confirms. Cost: none, but the skill would have accepted any difference at all as "beyond the noise band". Wanted: a rule for deterministic or seeded metrics (paired comparison on shared inputs, a held-out input set to confirm).
3. **"Choose on one set, confirm on a second" has no place in the skill.** The user asked for it. The verdict rules (lines 68-70) know one measurement. I added it to the charter under "Scoring rules".
4. **The contract has one topic and one metric.** Lines 22-23: "Topic", "Goal / primary metric - a number". This run has three metrics in turn (strength, speed, learning gain) and also build turns with no metric. I kept one charter and switch its "Current topic" section. Setup says "once per topic" (line 28), so a strict reading would create three research homes and three baselines. Wanted: a word on a project with several metrics, and on turns that add a missing part (tests first, no baseline).
5. **`docs/research/<project>/` inside the project repo** (line 31) gives `docs/research/battleship/` in the `battleship` repo. Harmless, but the name level is empty of meaning when the research home is in the repo it studies.
6. **Who commits the baseline artifacts?** Line 36 says to keep baseline artifacts in tracked paths. Line 47 says the sub-agent "Commits ONLY its own `progression/turn-NNN.md` and `turn-NNN.patch`". For turn 000 I told the sub-agent to commit the two baseline files as well.
7. **The brief template is written for a long-running service on Windows.** Lines such as "Leave the service running for the next turn", "Git Bash has no `bc`", "Environment gates ... If a gate fails, poll every 15 s", "A run with the same input as an earlier run can return from a cache in about 0 s", and "service state (pid, flags, footprint)" do not apply to a command-line benchmark. I deleted them by hand for each brief. About a third of the template went. Wanted: mark these as optional blocks.

Worked well:

- The charter template. Filling "Constants", "Guard metric", and "Noise band" before any code forced the decisions on seeds and on the speed guard early.
- "Ask for ALL missing fields in ONE message" (line 19) turned cleanly into "fill all fields and record the choices" for a run without the user.
- The smoke test (line 34). It caught the permission problem before a real turn was spent.
- Turn 000 as a pure baseline with no code change.

## Project turn 3 / research turn 000: baseline

Part used: "Setup" steps 5 and 6, "Turn process", the brief template, "Verdict rules", cleanup.

In the way:

1. **Line 35, "N runs (default 3) ... median as the canonical number".** As expected, the three strength runs were byte-identical. The sub-agent used the three runs for what they could show: that the benchmark is deterministic and that the thread count does not matter. The median of three had no meaning. It then found the useful number on its own: the paired standard error (0.13 shots at 10,000 games), and from it the smallest gain that can pass. Wanted in the skill: "state the smallest difference the protocol can detect" as an output of turn 000.
2. **Line 84, "Record environment readings (free RAM, VRAM, disk) before and during every run".** For a CPU benchmark of a few seconds this is ritual. The one reading that mattered was the load average before a timing run. Cost: a table in the checkpoint that nobody needs.
3. **The verdict rules (lines 68-69) have no word for a baseline turn.** Turn 000 is neither KEEP nor DISCARD. I wrote "baseline accepted".
4. **Runner permissions again.** The sub-agent could not redirect output into a file (`> file`) and copied the benchmark output into the baseline files through its write tool. The files are right, but a transcription is weaker evidence than a redirect. Later briefs name `--dump FILE` and `git diff --output=FILE`. This is a cost of the allow-list from the setup note 1, not of the skill text.

Worked well:

- "If a number surprises you, find the cause before you report it" (brief template). The sub-agent saw that the gain of `hunt-parity` differed by 0.48 shots between the two seed sets, ran 400,000 games of each, and showed it was luck. That finding now sets the rule for small effects.
- The "Next step" section of the checkpoint. It named the same hypothesis as the roadmap and added a point I had missed: break ties by a fixed rule so that close variants share their luck.
- The "Orchestrator review" section appended to the checkpoint copy. It is the natural place for protocol changes.
- A sub-agent wall time of about 6 minutes for the whole baseline.

## Project turn 4 / research turn 001: density strategy (KEEP)

Part used: "Turn process", "Writing the brief", the brief template, "Verdict rules", "Scoring rules", trap 4.

In the way:

1. **The patch command of the template loses new files.** Template: "The proposed code diff: `git diff -- {{CODE_PATHS}} > docs/research/{{PROJECT}}/progression/turn-{{NNN}}.patch`". A plain `git diff` does not show untracked files, and a new strategy is a new file. I saw this before the turn and wrote `git add -N src tests && git diff --output=... -- src tests` in the brief. Without that the kept patch would have had the registry line and no strategy. Cost: none this time, a lost turn for someone who copies the template. Wanted: `git add -N` in the template.
2. **"One hypothesis per turn. Two changes in one turn void the result." (line 81) says nothing about parameters.** The density method has a weight and a tie-break. The sub-agent tried 6 weights and 5 tie-breaks on set A. I allowed this in the brief ("parameters of this one hypothesis"). The second seed set is what makes this safe: a choice among 30 variants on one set can fit that set. Wanted: a sentence that a sweep inside the hypothesis is allowed when a held-out input confirms the pick.
3. **"NEVER runs experiments itself" (line 43) against "NEVER accepts a sub-agent verdict without reviewing the numbers" (line 43, same paragraph).** To review, I applied the patch and ran the confirm command (set B, 5 seconds) myself. That is a measurement by the orchestrator. I read the rule as: the orchestrator does not explore, but it may re-run the reported command. Wanted: say so. A re-run is the cheapest check against a made-up or stale number.
4. **The verdict line of the template has one metric.** "`TURN NNN DONE: <keep/discard/blocked> <metric before> -> <after>`". With two seed sets I asked for both pairs.

Corrected verdict text (not the verdict): the sub-agent wrote "The result fits the source: Berry reports a median of 42, here it is 44." The two tests differ in boards and rules, so I corrected the reading in the review section. Trap 4 ("Review verdicts for artifacts") covers numbers; comparisons with outside results need the same care.

Worked well:

- "Next step: the single best hypothesis for the next turn, supported by your numbers." The sub-agent broke the misses down by phase (21.6 of 27 misses come while hunting, 8 with one ship afloat). That table tells the next two turns where a gain can come from.
- "If a number surprises you, find the cause before you report it." Three rules for unclear sunk ships gave the same shot count in every game. The sub-agent suspected a bug, counted the cases, and found that the case never occurs in 10,000 games. It then said plainly that the benchmark does not test that rule.
- Code stays uncommitted, the patch is applied by the orchestrator. `git apply` on the branch worked at once.
- Wall time of the sub-agent: about 35 minutes, most of it in sweeps of 400,000 games.

## Project turn 9 / research turn 002: posterior strategy (DISCARD)

Part used: "Turn process", the brief template, "Verdict rules", "Scoring rules".

In the way:

1. **Keep and discard are the only verdicts, and a discard means the patch is not applied.** Skill, "Verdict rules": "DISCARD: ... the patch is not applied". The hypothesis lost (0.2 shots worse), but the patch holds three parts that other goals need: a check that some layout fits the answers, true hit chances, and a hook for learned weights. I ruled DISCARD for the ranking and applied the code as a build step, with the strategy listed and not the default. Cost: one paragraph in the review to explain it. Wanted: a third outcome, "discard the hypothesis, keep named parts as infrastructure", with the rule that the reference does not change.
2. **No budget of wall time in the template.** The sub-agent session has a time limit (here 90 minutes by my script), and the template does not ask the sub-agent to commit early. I added "commit the checkpoint in good time and amend it" to the brief. The turn took 85 minutes and finished with 5 minutes to spare. Without that line an overrun loses the whole turn.
3. **The worktree was cut from an old commit.** I made the worktree while I was building turn 8 on the branch, so the sub-agent tested against the state of turn 4. The patch still applied, because it touches other files. The skill says "create the worktree from main" and assumes main stands still during a turn. Wanted: a line that the orchestrator must not move main under a running turn, or must name the files that are off limits.
4. **One topic per charter.** The topic now changes from strength to learning, with another metric and another benchmark command. The skill has "Current topic" in the charter and no word on how to change it. I add a second topic section and keep the old one for the record.

Wrong verdict by the skill: none. The rule "more than 3 standard errors on set A, more than 2 on set B" gave a clear discard, and my re-run of set B gave the same numbers.

Worked well:

- "A clear discard with its cause is as useful as a keep" in the brief. The sub-agent did not tune until something passed. It proved the shares right against a brute force, then split the game into hunting and finishing and showed where the loss comes from.
- "If a number surprises you, find the cause before you report it." Without the brute-force check I would have suspected a bug in the sampler and spent another turn on it.
- "What I tried and dropped": 9 variants and 6 probes with numbers. This closes several ideas (entropy bonus, ship weights, a plan for the last ship) without a turn each.

## Project turn 11 / research turn 003: memory as shooting weights (KEEP)

Part used: "Turn process", the brief template, "Verdict rules", the guard metric.

In the way:

1. **One primary metric, one number.** The template asks for "`<metric before> -> <after>`". This turn has four opponents with a habit, and I made the mean of the four gains the primary number. The result was "+6.5 shots", which is true and misleading: one easy opponent gives +23 and the three others about +1.1. I corrected the reading in the review. Wanted: a warning in the skill that a mean over unlike cases hides the spread, and that the checkpoint must show each case.
2. **A guard is a threshold I wrote before I knew the shape of the effect.** My guard for the habit changer was "gain over the whole series not below -0.10". It passed (-0.01). The sub-agent also reported the second half, as the brief asked: -0.19, 4 standard errors. So the guard passed and the thing it stands for ("not weaker against an opponent who changes habits") holds only on average. The skill says "any failure = discard" and has no word for a guard that passes by its letter and not by its meaning. I kept the change and wrote the limit into the findings and the roadmap. Cost: none in time. Wanted: "report the guard metric in parts, not only as a total, when the effect can change sign over time".
3. **The brief has two verdict lines** when a turn changes the metric: one in my body and one in the common tail. I removed the second by hand. A template with one slot for "how this turn is measured" would avoid it.
4. **"What I tried" again comes from programs outside the repo.** The same as in turn 002: the sub-agent cannot commit code, so its trial harness stays in an ignored folder and the table of variants cannot be re-run. The skill forbids committing code in the turn branch and says nothing about diagnostic code. Wanted: a place for it, such as `docs/research/<project>/progression/turn-NNN-tools/`.

Wrong verdict by the skill: none in the ruling. See point 2 for the guard.

Worked well:

- Running a build turn on the main branch while the sub-agent worked, with the files I would touch named in the brief. The patch applied cleanly. This is the fix for point 3 of the turn 9 notes.
- "Measure, do not assume" for the choice between two shooters. The sub-agent tested `posterior` with weights against weighted `density` and found no gain at 17 times the cost, so the simpler one stayed.
- The brief asked for the gain "for games 26 to 50" next to the guard. Without that line the loss after a switch would not be known.
- Sub-agent wall time: about 80 of the 90 minutes.

## Project turn 13 / research turn 004: placement from the opponent's search (KEEP)

Part used: "Turn process", the brief template, "Scoring rules", "Verdict rules", trap 4.

In the way:

1. **"Choose on set A, confirm on set B once" has no rule for a bug found after the confirm run.** The sub-agent ran set B, then found in a check of its own code that it used knowledge a player cannot have, removed it, and ran set B again. It reported this plainly. My charter says "runs set B once, at the end"; the skill has the same idea in its seed protocol and no word on what to do here. I accepted the second run, because the change was made for a rule and lowered the score. Cost: a paragraph in the review. Wanted: "a second confirm run is allowed after a fix that is not chosen by the confirm number; both runs are reported".
2. **The guard list cannot catch a gain that comes from a flaw of the benchmark.** The largest surprise of the turn is +5.6 shots against `density` as the opponent. The cause is that our own shooter has no random choice. The skill's trap 4 ("Review verdicts for artifacts") made me ask where the gain comes from, and the sub-agent had already split it. So this worked, but only because the brief asked "find out whether anything can be gained there, and say so with numbers either way". The skill itself gives no prompt to ask for the mechanism of a gain.
3. **The primary metric of the topic changed again inside one topic** (bot shots in turn 003, opponent shots in turn 004). The charter's single "Primary metric" line does not fit a goal with two sides. I wrote the metric into each brief.

Wrong verdict by the skill: none.

Worked well:

- The line in the brief "the bot may know only what a player would". The sub-agent used it to throw out its own best-scoring version (+7.27) for the honest one (+6.19). Without that line the kept number would be too high by 1.1 shots.
- Asking for the trial programs to live in the repo (`tests/` or a flag). The table of variants can now be re-run.
- Asking for "how concentrated the bot's layouts become". The answer (41% against 21%) is the main limit of this change, and no guard would have shown it.
- A second build turn on the main branch during the sub-agent's run, again with the touched files named. One file overlapped (`src/cli/mod.rs`); `git apply --3way` merged it.

## Project turn 16 / research turn 005: random choice in the default shooter (KEEP)

Part used: "Turn process", the brief template, guard metric, "Verdict rules", trap 4.

In the way:

1. **A guard that fails during the turn invites tuning to the guard.** The sub-agent's first setting failed one guard by 2.3 standard errors, the next setting passed at 1.4. The skill says "any failure = discard regardless of primary metric" and does not say whether a sub-agent may change a parameter and try again inside the turn. I allowed it, because it was done on set A before the confirm run, and I wrote the thin margin into the review. Wanted: a rule. For example "a parameter may be changed after a guard failure on the choose set; the checkpoint lists every failed setting; the confirm set runs once on the final one".
2. **The benchmark opponent has a limit that the candidate can hide behind.** 60% of the measured gain exists because the simulated learner stops learning when it sees no pattern. The number is true for the benchmark and too high for a person. The skill's trap 4 asks to look for artifacts in a verdict; here the artifact is in the measuring tool, not in the candidate. The sub-agent found it because it asked what the gain would be without the opponent's gate. Wanted in the template: "say which part of the gain depends on a property of the test setup".
3. **Existing tests had to change.** The charter says sub-agents must not weaken a test. Three tests assumed a shooter that opens every game the same way. The sub-agent edited them and asked me to rule. The skill has no category between "weaken a test" and "a test encoded the old behaviour". I let the fresh reviewer judge the edits.

Wrong verdict by the skill: none.

Worked well:

- The brief said "tell me in the checkpoint if you had to touch other files". The sub-agent listed three, and the patch still applied.
- The request to keep trial programs in the repo: the mixing sweep is a command now (`src/cli/mixing.rs`).
- 400,000-game runs for a guard of 0.2 shots. At 10,000 games the cost read +0.21 with an error of 0.11, which would have been a coin flip on the guard.

## Project turn 17 / research turn 006: playouts (KEEP, not as default)

Part used: "Turn process", the brief template, guard metric, "Verdict rules".

In the way:

1. **"Keep" has one meaning in the skill, and this turn needed two.** The skill line: "KEEP: primary metric improved beyond noise band AND guard passed". The candidate passed both, and it still should not replace the kept state, because I expect a goal outside the topic (an opponent who learns the bot) to be worse with it. That is expected from the result for `density`, not measured for the candidate. I kept it as an entry in the list of strategies and left the default alone. Cost: a paragraph in the review. Wanted: a third verdict, "keep beside the reference", for a candidate that wins the topic metric and is unfit as the product default.
2. **The speed guard reads a different number when a second turn runs on the machine.** I started the next sub-agent while I re-ran set B. The p95 went from about 50 ms to 93 ms and my first run hit its time limit. The skill says to hold constants fixed and does not name machine load as one. Cost: one lost run of 25 minutes and a repeat of the speed check on an idle machine. The next sub-agent could not meet the brief's rule "wait until the load is under 1.0" either.
3. **A guard on a p95 hides the tail.** The guard passed at 49 to 60 ms while single moves took 0.2 to 0.3 s. The sub-agent reported the maximum because the brief said "Report the max too". The skill's guard is one number with one limit.

Wrong verdict by the skill: none. Its rule says KEEP, and the code is kept; the choice of default is outside the rule.

Worked well:

- "If a number surprises you, find the cause before you report it." The sub-agent built a judge with 20 times less noise and checked it against played games before it used it.
- Set B once on frozen code, with the hash of the dump in the checkpoint. My run gave the same shot counts.

## Project turn 18 / research turn 007: notice a change of habit (KEEP)

Part used: "Turn process", the brief template, guard metric, "Verdict rules", trap 4.

In the way:

1. **A hypothesis with two parts gets one verdict.** The brief expected "the loss after the switch shrinks, and the new habit shows as a gain". The second came true (z = +13), the first did not (z = +2.3). The skill's rule looks at the primary metric only, so the turn is a KEEP, and the failed half lives in prose. Cost: none in time; the risk is that the Achievements log reads as "solved". I wrote the failed half into the log row and the roadmap. Wanted: the checkpoint template should ask "which part of the hypothesis did not hold".
2. **The benchmark has one case of the thing that is measured.** `switcher` makes one kind of change. The candidate was built while looking at it, and set B has the same kind of change with other seeds. So the second seed set cannot catch a fit to the case. The skill's seed protocol guards against lucky seeds, not against a narrow test case. The sub-agent added log scores for three other changes on its own; they show a much smaller effect.
3. **Running two sub-agents on one machine broke the load rule of the brief** (see turn 17, point 2). This sub-agent reported that it could not measure speed at a load under 1.0, and gave the numbers with that warning.

Wrong verdict by the skill: none.

Worked well:

- "If you change a setting after a guard failed, list every setting that failed, with its numbers." Added after turn 16. The checkpoint has a table of the two failed settings.
- "Say how you computed the standard error of the difference between the two versions." The sub-agent added a table to the `learn` command that prints the paired difference, so my check was one command.
- The request for the course in blocks of 5 games. Without it the failed half would not be visible: the 25-game average looks like a full success.

## Project turn 20 / research turn 008: no fading of recent layouts (DISCARD, verdict of the rule overruled)

Part used: "Turn process", the brief template, guard metric, "Verdict rules", trap 4.

**The skill's rule gave a wrong verdict here.** Skill line: "KEEP: primary metric improved beyond noise band AND guard passed". Both were true (z = +5.0 / +4.4; every guard inside its limit), and the sub-agent proposed a keep. I discarded the change, because it makes the bot 0.6 shots worse in the 5 games after an opponent changes habits, and the user named that case as a guard.

In the way:

1. **The guard was mine, and it was too coarse.** I wrote "games 26 to 50 not lower by more than 2 standard errors". The loss sits in games 26 to 30. On set A it is earned back by game 50; on set B it is not, and the block still passed (z = -1.8). The skill asks for one guard metric with a limit; it does not say that a guard on a course over time needs its worst part. Cost: one sub-agent turn of about 55 minutes that I could have saved with a better guard, or at least ruled on without an override.
2. **"Guard passed" at z = -1.8 against a limit of -2 is a pass by the rule.** The skill has a noise band for the primary metric (inside the band = tie = discard) and no band for a guard. A guard that passes inside its own noise is not evidence that nothing broke. Wanted: "a guard that passes by less than one standard error of its limit is reported as open, and the orchestrator rules".
3. **The override has no place in the record format.** The Achievements log has one verdict column. I wrote "DISCARD (orchestrator overruled a keep by the letter)".

Worked well:

- "Say which part of the hypothesis did not hold" (added to the brief after turn 18). The sub-agent's reply names the failed part in its first paragraph, and the "Before you merge" list of that reply (in the log, not in the checkpoint; the checkpoint has the same points under "Result") gave me the numbers for the ruling.
- The block table from turn 007 (`--blocks 5`). Without it the loss would not be visible at all.
