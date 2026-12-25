# Turn brief template

The orchestrator copies this template, fills every {{placeholder}}, saves it (example: logs/research-turn-NNN-brief.md), and passes the contents as the prompt to the headless sub-agent.
Delete this instruction block before sending.

Write the brief as a handoff to a highly capable, trusted colleague who has none of your context.
Give the goal, the current state, what you already learned, and the reason behind each constraint.
Do not add lists of prohibitions or repeat a rule for emphasis: say each thing once, with its reason, and let the sub-agent decide how to do the work.
For a RESUME of a blocked turn, add a "What changed since your last attempt" section with your decisions and the reasons, and ask the sub-agent to update its checkpoint in place.

---

# Research turn {{NNN}}: {{PROJECT}}

This turn of the {{PROJECT}} research loop is yours.
The loop improves {{TOPIC_DESCRIPTION}}.
It tests one hypothesis per turn against a measured baseline, so that each result can be traced to one change.
I am the orchestrator: I choose the hypothesis, review your numbers, and apply kept changes to main.
You run the experiment and report what you found.

Your worktree is {{WORKTREE_PATH}}, on branch research/turn-{{NNN}}.
It is yours for this turn, so edit any project file in it that the experiment needs.
Other turns and the user work from the main worktree, so keep your changes inside your own.

## Background to read first

1. The project AGENTS.md and the knowledge and known-issues docs it names.
2. docs/research/{{PROJECT}}/RESEARCH.md - the charter, with the scoring rules, the environment gates, and the decisions made so far.
3. docs/research/{{PROJECT}}/progression/turn-{{PREV}}.md - the previous checkpoint. Its Output, Next step, and Orchestrator review sections explain why this turn has this hypothesis.

## Where the research stands

- Current kept config and flags: {{STATE}}.
- Baseline: {{BASELINE}}, noise band {{±X}}.
- Reference numbers to beat this turn: {{KEPT_REFERENCE}}.
- Findings from earlier turns that matter here: {{FINDINGS}}.

## The hypothesis

{{HYPOTHESIS: the single edit, where, and why it should help}}

Expected gain and risks: {{EXPECTATION_AND_RISKS}}.

Test this one change only, because a second change in the same turn makes the result impossible to attribute.
If you find a better idea on the way, put it in the Next step section and I will schedule it.
If a flag or option that the hypothesis needs does not exist, adapt inside the same hypothesis and record what you changed.
A check of the argument parser or help text before the first run is worth the minute: an earlier turn waited 10 minutes for a server that was started with a flag that did not exist.

## How to measure

- Constants, the same for every run: {{FIXED_SETUP}}.
- Input protocol: {{which input varies per run; example: seed 42 cold, seeds 43 and 44 warm}}. Each measured run must do real work. A run with the same input as an earlier run can return from a cache in about 0 s, and that result does not count as speed.
- Command for each run: {{COMMAND}}.
- Environment gates: {{GATES}}. They keep the machine out of the range where runs crawl. If a gate fails, poll every 15 s for up to 5 min. If it still fails, record the readings and end with `TURN {{NNN}} BLOCKED: <reason>`. A blocked turn is a valid result.
- Abort rule: {{example: stop the run if the per-step time is above 15 s for 2 consecutive steps, or free RAM stays below 1 GB for one minute}}. If the machine is in an unsafe state after that, stop the service and say so in the checkpoint.
- Collect for each run: {{METRICS: precise timing source, per-stage breakdown, environment readings before and during the run, output hash}}. Git Bash has no `bc`, so do the timing with `date +%s%N` and shell arithmetic. Keep the raw timing lines in your output, because I check them in the review.
- Guard: {{GUARD_CHECK: expected hashes, or inspection method}}. A quality loss, artifact, error, or crash is a discard, whatever the primary metric shows. If the output changes but you see no quality difference, record both and I will rule on it.
- Comparison: {{PRIMARY_COMPARISON}}. Keep means that the gain is larger than the noise band, the guard passes, and the environment stayed healthy. A result inside the noise band is a tie, and a tie is a discard.

The order of the work, extra diagnostic runs, and extra measurements are your decision.
If a number surprises you, find the cause before you report it.
A clear discard with its cause is as useful to the research as a keep.

## What to hand back

1. The checkpoint docs/research/{{PROJECT}}/progression/turn-{{NNN}}.md, with the sections listed below.
2. The proposed code diff: `git diff -- {{CODE_PATHS}} > docs/research/{{PROJECT}}/progression/turn-{{NNN}}.patch`. Leave the file empty if no code changed.
3. One commit on your branch that holds these two files only: `research turn {{NNN}}: <one-line result>`.

Leave the code changes uncommitted and do not push.
I apply kept patches to main myself after the review, and a branch that already holds them makes that step conflict.
RESEARCH.md and the files of other turns are mine to update.
Leave the service running for the next turn unless the turn is blocked or the machine is unsafe.

End your final message with this line, because I read it from the log:
`TURN {{NNN}} DONE: <keep/discard/blocked> <metric before> -> <after>`

## Checkpoint sections

Any agent must be able to resume the research from this file alone.

- Turn, topic, date, branch, base commit (`git rev-parse HEAD` before your commit), worktree path.
- What I did: the exact edit, commands, settings, and the environment readings for each run.
- Output: the measurements table against the references, per-stage breakdown, output hashes, artifact paths.
- Improvement vs previous version: numbers and percents, noise-band judgment, guard result.
- Verdict: keep or discard, and why.
- Checkpoint state: committed files, uncommitted artifacts, service state (pid, flags, footprint).
- Next step: the single best hypothesis for the next turn, supported by your numbers. If this route is exhausted, say so and give the remaining levers with their risks.
- Resume note: what to run first if the turn is interrupted.
