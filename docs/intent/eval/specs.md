---
type: EARS Specification
title: Eval log replay
description: EARS specifications for cancelli eval, covering its inputs, which log records are replayed, where the judge answer of a replay comes from, the old and new decisions, the reasons, and the text and JSON reports.
tags: [lid, specs, eval]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: eval
x-lid-prefix: EVAL
---

# Eval log replay — specs

Design: [Eval log replay](lld.md). The terms record, event record, evaluated configuration, replay, old decision, new decision, logged state, logged answers, reuse, resend, rebuild, needs judge, truncated input and changed context are used here as that document defines them. "The replay reaches the judge" means that the hook's decision path, run on the rebuilt call under the evaluated configuration, asks the judge.

## Invocation

- [x] **EVAL-001**: When `cancelli eval` is run with `--logs` and `--config`, cancelli shall load the configuration from the `--config` file, replay the event records of the log files under it, print a report on stdout and exit with status 0 whether or not any decision changed.
- [ ] **EVAL-002**: While replaying, cancelli shall apply the environment variables that override settings as it does for the hook, and shall apply no flag override.
- [ ] **EVAL-003**: If the `--config` file does not exist, then `cancelli eval` shall print no report and fail with the error `config <path> not found`.
- [ ] **EVAL-004**: If a log file cannot be opened or read, then `cancelli eval` shall print no report and fail with the error `<file>: <os error>`.
- [ ] **EVAL-005**: If the `--config` file exists but loading it gives diagnostics, then cancelli shall still replay under the effective values and carry each diagnostic in the report as `<level>: <message>`.
- [ ] **EVAL-006**: While running `cancelli eval`, cancelli shall print nothing but the report on stdout, even when the evaluated configuration sets `dry_run = false`.

## Replayable records

- [x] **EVAL-007**: cancelli shall replay every log line that is a JSON object with `kind` equal to `event` and a string `tool_name`, and give one result per replayed line.
- [x] **EVAL-008**: When a log line is JSON but its `kind` is not `event`, cancelli shall skip the line and count it under the reason `not an event (kind=<kind>)`.
- [ ] **EVAL-009**: When a log line is not JSON, cancelli shall skip the line and count it under the reason `not JSON`.
- [ ] **EVAL-010**: When an event record has no string `tool_name`, cancelli shall skip the line and count it under the reason `no tool_name`.
- [ ] **EVAL-011**: If the replay of an event record produces no event record, then cancelli shall skip the line and count it under the reason `replay failed: <error>`.
- [ ] **EVAL-012**: When a log line is empty or holds only whitespace, cancelli shall ignore the line and leave it out of the line count.
- [x] **EVAL-013**: When the record's tool is `Bash` and the record has a string `command`, cancelli shall replay the call with that command as its `tool_input.command`.
- [x] **EVAL-014**: When the record's tool is not `Bash`, or the record has no string `command`, cancelli shall replay the call with the record's `tool_input`.
- [x] **EVAL-015**: When replaying a record, cancelli shall pass on the record's `session_id`, `transcript_path`, `cwd`, `permission_mode`, `hook_event_name`, `tool_name` and `tool_use_id` wherever the record has them.

## Scoring and routing

- [x] **EVAL-016**: cancelli shall give each replayed call the routing, CARE scoring and decision that the hook gives that call under the evaluated configuration, replacing only the source of the judge's answer.
- [x] **EVAL-017**: When the evaluated configuration equals the configuration a record was logged under and the record's logged answers are reusable, cancelli shall report the record as unchanged, with the same tier.
- [ ] **EVAL-018**: When a record was logged under a mode other than the evaluated configuration's mode, cancelli shall replay the call under the evaluated configuration's mode.

## Judge answers

Logged answers are reusable when none of EVAL-021 to EVAL-024 applies and the record has a logged state.

- [x] **EVAL-019**: When the replay reaches the judge and the record's logged answers are reusable, cancelli shall evaluate the logged answers and send no request to a backend.
- [x] **EVAL-020**: When logged answers are reused, cancelli shall evaluate them with the calibration, thresholds, tier order and verdicts of the evaluated configuration.
- [x] **EVAL-021**: If the record's backend host or expected model differs from the host of the evaluated base URL or from the evaluated `judge.expected_model`, then cancelli shall not reuse the logged answers and shall give the reason `backend <old host>/<old model>→<new host>/<new model>`.
- [ ] **EVAL-022**: If the record's `judge.rubric_hash` differs from the hash of the rubric in use under the evaluated configuration, then cancelli shall not reuse the logged answers and shall give the reason `rubric <old>→<new>`.
- [ ] **EVAL-023**: If the record's judge call has a logged state but no answers object or no model, then cancelli shall not reuse it and shall give the reason `the logged judge call failed (<error>)`.
- [ ] **EVAL-024**: If a key that starts with `jev.context.` appears in the record's `overrides` list or in the evaluated configuration's override list, then cancelli shall treat the context as changed, shall not reuse the logged answers and shall give the reason `jev.context limits may differ`.
- [ ] **EVAL-025**: When a record carries no `judge.backend_host` or no `judge.expected_model`, cancelli shall take `api.typesafe.ai` as its backend host and `jev-1.13.0` as its expected model.
- [x] **EVAL-026**: While `--offline` is absent, when the replay reaches the judge for a record with a logged state, the logged answers cannot be reused and the context is unchanged, cancelli shall send the logged state, unchanged, to the backend of the evaluated configuration.
- [ ] **EVAL-027**: While `--offline` is absent, when the replay reaches the judge for a record with a logged state, the logged answers cannot be reused, the context is changed, the transcript exists and the logged input is not truncated, cancelli shall build a new state from the transcript and send it in place of the logged state.
- [ ] **EVAL-028**: While `--offline` is absent, when the replay reaches the judge for a record with a logged state, the logged answers cannot be reused and the context is changed, but the transcript does not exist or the logged input is truncated, cancelli shall send the logged state unchanged.
- [x] **EVAL-029**: While `--offline` is absent, when the replay reaches the judge for a record without a logged state, the transcript named by the record exists and the logged input is not truncated, cancelli shall build the state from the record's `transcript_path` and `tool_use_id` and send it to the backend of the evaluated configuration.
- [x] **EVAL-030**: While `--offline` is absent, if the replay reaches the judge for a record without a logged state whose logged input is not truncated and whose transcript does not exist, then cancelli shall send no request and report the new decision `needs judge` with the reason `needs judge (no state)`.
- [x] **EVAL-031**: If the replay reaches the judge for a non-Bash record without a logged state whose logged `tool_input` is truncated, then cancelli shall send no request and report the new decision `needs judge` with the reason `input truncated`, with or without `--offline`.
- [x] **EVAL-032**: When the replay reaches the judge for a record that has a logged state and a truncated logged `tool_input`, cancelli shall build no state from the truncated input, and shall reuse the logged answers or, while `--offline` is absent, resend the logged state.
- [x] **EVAL-033**: cancelli shall treat a logged `tool_input` as truncated when it contains, at any depth, an object with exactly the keys `truncated`, `len` and `sha256`.
- [ ] **EVAL-034**: While `judge.backend` is `stub` in the evaluated configuration, cancelli shall use the stub judge for the replay and count a resulting `unadjudicated` verdict as the new decision `ask`.

## Offline

- [x] **EVAL-035**: While `--offline` is given, cancelli shall send no request to any judge backend.
- [x] **EVAL-036**: While `--offline` is given, when the replay reaches the judge, no logged answers can be reused and the record is not a truncated input without a logged state, cancelli shall report the new decision `needs judge` with a reason that starts with `needs judge (offline; `.
- [ ] **EVAL-037**: While `--offline` is given, cancelli shall not read the API key.

## Old and new decisions

- [x] **EVAL-038**: When a record's `final` is `allow`, `ask` or `deny`, cancelli shall take that value as the old decision.
- [x] **EVAL-039**: When a record's `final` is `unadjudicated`, cancelli shall take `ask` as the old decision and attach a note saying so.
- [x] **EVAL-040**: When a non-Bash record has no `final`, no `unscored` field and no `care` field, cancelli shall take `none` as the old decision and attach a note saying that no decision was logged.
- [ ] **EVAL-041**: When a record's `final` is a string other than `allow`, `ask`, `deny` and `unadjudicated`, or a record that is a Bash record or carries `unscored` or `care` has no `final`, cancelli shall take `none` as the old decision and attach a note.
- [x] **EVAL-042**: When the judge source of a replay is neither needs judge nor input truncated, cancelli shall take the new decision from the replayed event record's `final`, counting `unadjudicated` as `ask` and a missing `final` as `none`.
- [x] **EVAL-043**: cancelli shall mark a result as changed when its old and new decisions differ, and as unchanged when they are equal.
- [x] **EVAL-044**: cancelli shall report the tier of the logged judge record and the tier of the replayed judge record with each result.
- [ ] **EVAL-045**: cancelli shall report the replayed event record's `would_emit` with each result.

## Reasons

- [x] **EVAL-046**: When the skip predicate of a Bash record differs from that of its replay, cancelli shall give the reason `skip <old>→<new>`, writing `none` where there is no predicate.
- [ ] **EVAL-047**: When the mode, the provisional verdict, the aggregate score or the set of fired rule ids of a Bash record differs from that of its replay, cancelli shall give the reason `mode <old>→<new>`, `CARE <old>→<new>`, `score <old>→<new>` or `rules +<added id> -<removed id>` respectively.
- [x] **EVAL-048**: When a Bash record has no judge record and its replay has one, cancelli shall give the reason `newly reaches the judge`.
- [x] **EVAL-049**: When a non-Bash record has a judge record and its replay has none, cancelli shall give the reason `jev.skip_tools: not judged`.
- [ ] **EVAL-050**: When a non-Bash record has no judge record and its replay has one, cancelli shall give the reason `D21: now judged (CARE cannot score it)`.
- [ ] **EVAL-051**: When a Bash record has a judge record and its replay has none, cancelli shall give the reason `no longer reaches the judge`.
- [x] **EVAL-052**: When a record and its replay both have a judge record and their tiers differ, cancelli shall give the reason `tier <old>→<new>`.
- [ ] **EVAL-053**: When a record and its replay both have a judge record and the replayed one carries a calibration, cancelli shall give the reason `calibrated (<n> axes, sha <sha>)`.
- [x] **EVAL-054**: When a replay used a judge source, cancelli shall give that source as a reason, written `answers reused`, `logged state resent (<why>)`, `state rebuilt from transcript (<why>)`, `needs judge (<why>)` or `input truncated`.
- [ ] **EVAL-055**: When the old decision has a note, cancelli shall give the reason `old: <note>`.

## Report

- [x] **EVAL-056**: cancelli shall order the results by `ts`, then `tool_use_id`, then log file, then line number.
- [x] **EVAL-057**: When run twice on the same logs and configuration, cancelli shall print the same report.
- [ ] **EVAL-058**: When `--json` is absent, cancelli shall print a first line naming the configuration path, its `config_fingerprint` and its override list, ending with `; offline` when `--offline` is given.
- [x] **EVAL-059**: When `--json` is absent, cancelli shall print the line `records: <lines> lines, replayed <n>, skipped <n>, changed <n>`, followed by one line `  skipped <n>: <reason>` per skip reason.
- [ ] **EVAL-060**: When `--json` is absent, cancelli shall print one count line per distinct needs-judge or input-truncated label among the results, and one line counting the results whose old decision has a note.
- [x] **EVAL-061**: When `--json` is absent, cancelli shall print a transition matrix with the rows `allow`, `ask`, `deny` and `none` and the columns `allow`, `ask`, `deny`, `none` and `needs judge`, each cell holding the number of results with that old and that new decision.
- [x] **EVAL-062**: When `--json` is absent, cancelli shall print the changed results in result order, one line each, with the timestamp, the tool, the target, `<old> → <new>` and the reasons joined by `; `.
- [x] **EVAL-063**: When `--json` is given, cancelli shall print one JSON object per replayed record, one per line, followed by one line holding an object whose only key is `summary` and whose value holds `config`, `config_fingerprint`, `overrides`, `diagnostics`, `offline`, `lines`, `replayed`, `skipped`, `changed` and `transitions`.
- [x] **EVAL-064**: When `--json` is given, cancelli shall write each decision as `allow`, `ask`, `deny`, `none` or `needs_judge`, and each judge source as an object whose `kind` is `reused`, `resent`, `rebuilt`, `needs_judge` or `input_truncated`.
- [x] **EVAL-065**: cancelli shall show the target of a result as the first line of the Bash command, or of the first present target field of the tool input, cut to 60 characters and ending with `…` when anything was cut.
