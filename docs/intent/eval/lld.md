---
type: Low-Level Design
title: Eval log replay
description: How cancelli eval replays logged tool calls under another configuration, when it reuses logged judge answers and when it queries the backend, and what its report says about each decision that changes.
tags: [lid, lld, eval]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: eval
x-lid-prefix: EVAL
---

# Eval log replay

## Context and Design Philosophy

`cancelli eval` answers one question before a configuration change is trusted: which of the calls already in the log would be decided differently under the new configuration, and why. It reads log files written by the hook, runs every logged call again under a configuration file given on the command line, and reports each old decision next to the new one (D25). The system as a whole is described in the [HLD](../hld.md).

This node owns the replay: which log lines are replayed, how a call is rebuilt from its record, where the judge answer for the replay comes from, how old and new decisions are compared, and the report. It does not own the decision itself. Routing and the decision are specified in [hook](../hook/lld.md), scoring in [care scoring](../care_scoring/lld.md), the judge in [judge](../judge/lld.md), the judge's context in [judge context](../judge_context/lld.md), calibration in [calibration](../calibration/lld.md), the log record in [logging](../logging/lld.md), and the configuration file, the fingerprint and the override list in [tunables](../tunables/lld.md).

Terms used in this document:

- **Record.** One line of a cancelli log file, a JSON object. An **event record** has `kind` equal to `event` and describes one tool call.
- **Evaluated configuration.** The file named by `--config`, loaded the way the hook loads its own.
- **Replay.** Rebuilding the hook's input from an event record and running it through the hook's decision path under the evaluated configuration.
- **Old decision.** What the record says was decided when the call happened.
- **New decision.** What the replay decides.
- **Logged state.** The text that was sent to the judge for the call, kept in the record as `judge.state`.
- **Logged answers.** The judge's raw answers for that state, kept in the record as `judge.answers`, with the model that gave them in `judge.model`.
- **Reuse.** Evaluating the logged answers under the evaluated configuration without asking any backend.
- **Resend.** Sending the logged state, unchanged, to the backend of the evaluated configuration.
- **Rebuild.** Building a new state for the call from the session transcript named in the record, and sending that.
- **Needs judge.** The outcome of a replay that would have to ask a judge but cannot, or may not.
- **Truncated input.** A record of a non-Bash call whose `tool_input` holds a truncation marker, because the log shortens long strings.
- **Changed context.** A replay whose `jev.context` tunables cannot be shown to equal the ones the logged state was built with.

The design follows five rules.

1. **One decision path.** Replay calls the same function the hook calls, with only the judge replaced. No decision logic is duplicated, so the replay measures what the hook would do.
2. **Never invent a judge answer.** A logged answer is reused only when the same question would be put to the same backend. Otherwise the backend is asked, or the call is reported as needing the judge.
3. **Prefer what was logged.** A logged state is the exact text the judge saw. It is used in preference to a logged input, which may be truncated, and in preference to a transcript, which may have changed or gone.
4. **Read only.** Eval writes no log record and emits no hook decision. That commands other than the hook write nothing to the log is specified in [logging](../logging/lld.md).
5. **Stable output.** The same logs and configuration give the same report, in the same order.

Statements marked `[inferred]` describe what the code does where neither `docs/DESIGN.md` nor `README.md` records the intent.

## Behaviour

### Invocation

```
cancelli eval --logs <files…> --config <path> [--offline] [--json]
```

- `--logs` takes one or more log files and is required.
- `--config` names the configuration file to evaluate and is required.
- `--offline` forbids any request to a judge backend.
- `--json` selects the machine-readable report. Without it the report is text.

The command exits 0 when the replay ran, whether or not any decision changed. It fails when the configuration file does not exist, with the error `config <path> not found`, and when a log file cannot be opened or read, with the error `<file>: <os error>`. A failure prints no report. How a failed command and a usage error are reported and which exit status they give is specified in [hook](../hook/lld.md).

The configuration is loaded from the given path by the loader described in [tunables](../tunables/lld.md). Environment variables such as `CANCELLI_MODE` and `TYPESAFE_BASE_URL` apply as they would to the hook. No flag override applies. A file that exists but is invalid does not fail the command: the defaults and fallbacks of the loader apply, and the load diagnostics are carried in the report as `<level>: <message>` strings.

The API key is resolved once, and only when `--offline` is absent. With `--offline` no key is read. The default key file is the file `jev_api_key` next to the evaluated configuration file `[inferred]`. A key that cannot be resolved does not stop the run. Each request is then handled as the hook handles a missing key `[inferred]`.

### Which lines are replayed

The log files are read in the order given, line by line. A line that is empty or holds only whitespace is ignored and not counted. Every other line is counted in `lines` and is either replayed or skipped. Skipped lines are counted by reason:

| Line | Skip reason |
|---|---|
| is not JSON | `not JSON` |
| has a `kind` other than `event` | `not an event (kind=<kind>)`, with `?` for a missing kind |
| is an event record without a string `tool_name` | `no tool_name` |
| is an event record whose replay produces no event, because the analysis failed | `replay failed: <error>` |

Every other event record is replayed and gives one result.

### Rebuilding the call

The hook's input is rebuilt from the record. These fields are copied when the record has them: `session_id`, `transcript_path`, `cwd`, `permission_mode`, `hook_event_name`, `tool_name`, `tool_use_id`. The tool input is:

- `{"command": <command>}` when the tool is `Bash` and the record has a string `command`, so that a Bash call is replayed from the exact command that was scored;
- the record's `tool_input` otherwise, or JSON null when the record has none.

### Scoring and routing

The rebuilt input goes through `hook::evaluate_call`, the function that computes the hook's records and decision without writing or printing anything. Everything it does is therefore the hook's behaviour under the evaluated configuration:

- A Bash command is scored by CARE under the evaluated configuration's mode and `[care]` tunables. The mode of the replay is the evaluated configuration's mode, not the mode stored in the record.
- A call that CARE cannot score is treated as a WARN and sent to the judge, unless its tool is listed in `jev.skip_tools`, in which case it gets no decision (D21).
- A Bash WARN that no skip predicate resolves goes to the judge.

Eval reads the replayed event record. It ignores the decision text the hook would print.

### Where the judge answer comes from

When the replay reaches the judge and `judge.backend` is `jev`, the judge is a replay judge. It chooses one of five sources. The rows are tried in order and the first that applies wins.

| Row | Logged state | Logged answers reusable | Further condition | Source |
|---|---|---|---|---|
| 1 | yes | yes | none | **reused**: the logged answers are evaluated, no request is made |
| 2 | no | not applicable | the logged input is truncated | **input truncated**: not judged |
| 3 | no | not applicable | `--offline` | **needs judge**, reason `offline; no logged state` |
| 4 | yes | no | `--offline` | **needs judge**, reason `offline; ` followed by why the answers are not reusable |
| 5 | yes | no | the context is unchanged, or the logged input is truncated, or the transcript does not exist | **resent**: the logged state is sent unchanged |
| 6 | yes or no | no, or not applicable | the transcript exists | **rebuilt**: a new state is built from the transcript and sent |
| 7 | no | not applicable | none of the above | **needs judge**, reason `no state` |

Definitions for the table:

- The record has a **logged state** when `judge.state` is a string.
- The **transcript exists** when the record's `transcript_path` names a path that exists when eval runs.
- The **logged input is truncated** when the tool is not `Bash` and the record's `tool_input` contains, at any depth, an object with exactly the three keys `truncated`, `len` and `sha256`. That object is the marker the log writes in place of a long string. The marker is specified in [logging](../logging/lld.md).

Consequences:

- A call the judge already answered is never rebuilt from a truncated input. Its logged state is reused or resent (rows 1 and 5).
- A call that newly reaches the judge, such as a CARE deny that the evaluated configuration turns into a WARN, has no logged state. It is rebuilt from the transcript when that still exists (row 6). Only what precedes the call in the transcript counts as its context. That rule is specified in [judge context](../judge_context/lld.md).
- A logged state whose context may have changed is rebuilt when the transcript exists and the input is whole, and resent otherwise (rows 5 and 6).

A reused answer goes through the same evaluation as a fresh backend response: calibration, thresholds, tier order and verdicts are those of the evaluated configuration. A resent or rebuilt state is sent with the evaluated configuration's base URL, model, key and time budget. A failed request ends in `ask`, as in the hook. A source of needs judge or input truncated makes no request.

When `judge.backend` is `stub` in the evaluated configuration, the hook's own stub judge is used and there is no source. An unresolved WARN then ends as `unadjudicated`, which eval counts as `ask` `[inferred]`.

### When logged answers are reusable

The checks run in this order. The first that fails gives the reason shown in the report.

| Check | Reason when it fails |
|---|---|
| The record has a logged state | `no logged state` |
| `judge.answers` is an object and `judge.model` is a string | `the logged judge call failed (<judge.error>)`, with `no answers` when the record has no `judge.error` |
| `judge.rubric_hash` equals the hash of the rubric in use under the evaluated configuration | `rubric <old>→<new>` |
| `judge.backend_host` equals the host of the evaluated base URL, and `judge.expected_model` equals the evaluated `judge.expected_model` | `backend <old host>/<old model>→<new host>/<new model>` |
| The context is unchanged | `jev.context limits may differ` |

The host of a base URL is its `host[:port]` part in lower case, without scheme, credentials, path or query. A record that carries no `judge.backend_host` counts as judged by `api.typesafe.ai`. A record that carries no `judge.expected_model` counts as judged with `jev-1.13.0`.

### What counts as a changed context

The context is unchanged only when no key that starts with `jev.context.` appears in the record's `overrides` list and none appears in the evaluated configuration's override list. A record without an `overrides` list counts as having none.

The keys are all seven tunables of `[jev.context]`: `field_chars`, `request_chars`, `request_order`, `request_prompts`, `request_anchor_chars`, `history_chars` and `max_level`. The request order, budget and anchoring keys are included (D28, D29).

The comparison is by key name, not by value. A record logged under a non-default context and replayed under the very same context still counts as changed, because the record stores which keys were overridden and not their values `[inferred]`.

### Old and new decision

A decision is one of `allow`, `ask`, `deny`, `none` and `needs judge`. In JSON the last is written `needs_judge`.

The old decision is read from the record:

| Record | Old decision | Note |
|---|---|---|
| `final` is `allow`, `ask` or `deny` | that value | none |
| `final` is `unadjudicated` | `ask` | `stub-era 'unadjudicated', counted as ask (what enforce mode emitted)` |
| `final` is another string | `none` | `unknown final "<value>"` |
| no `final`, the tool is not `Bash`, and the record has neither `unscored` nor `care` | `none` | `no decision logged (jev.skip_tools pass-through, or pre-D21)` when the record has a `config_fingerprint`, and `pre-D21 record: logged raw, no decision` when it has none |
| no `final` otherwise | `none` | `no final in the record (older version)` |

The notes are literal output. "Stub-era" refers to records written while the judge was a stub that left every WARN `unadjudicated`. "Pre-D21" refers to records of non-Bash calls that were logged raw, with no decision, by versions that did not yet send unscorable calls to the judge (D21).

The new decision is `needs judge` when the judge source is needs judge or input truncated. Otherwise it is read from the replayed event record's `final`: `allow`, `ask` or `deny` as written, `ask` for `unadjudicated`, and `none` when there is no `final`.

A result is **changed** when the old and the new decision differ. `decide_all` never changes a decision. It only changes whether an `allow` is emitted, which the result reports separately as `would_emit`.

### Reasons

Each result carries a list of reasons, in this order. A reason is present only when its condition holds.

For a Bash record that has a `command`, comparing the record with the replayed event record:

| Reason | Condition |
|---|---|
| `mode <old>→<new>` | the `mode` fields differ; a missing mode reads as `balanced` |
| `CARE <old>→<new>` | the provisional verdict of the record under its mode differs from that of the replay under its mode; a missing verdict reads as `?` |
| `score <old>→<new>` | the `aggregate` fields differ |
| `skip <old>→<new>` | the `skip_predicate` fields differ; a missing or null predicate reads as `none` |
| `rules +<id> -<id>` | the sets of fired rule ids differ; added ids come first, then removed ids |

For every record, comparing whether each side has a judge record:

| Reason | Condition |
|---|---|
| `newly reaches the judge` | Bash, no judge record before, one now |
| `D21: now judged (CARE cannot score it)` | not Bash, no judge record before, one now |
| `jev.skip_tools: not judged` | not Bash, a judge record before, none now |
| `no longer reaches the judge` | Bash, a judge record before, none now |

When both sides have a judge record:

| Reason | Condition |
|---|---|
| `tier <old>→<new>` | the tiers differ and the source is not needs judge or input truncated. A side without a tier shows `error` when its judge record has an error, else that record's `decision`, else `none` |
| `calibrated (<n> axes, sha <sha>)` | the replayed judge record carries a calibration |

Then, when present:

| Reason | Condition |
|---|---|
| `answers reused` | source reused |
| `logged state resent (<why>)` | source resent |
| `state rebuilt from transcript (<why>)` | source rebuilt |
| `needs judge (<why>)` | source needs judge |
| `input truncated` | source input truncated |
| `old: <note>` | the old decision has a note |

`<why>` is the reuse reason from the table above, or the needs-judge reason from the source table.

### Results and their order

Each result holds: the log file and the 1-based line number, the record's `ts`, `tool_name` and `tool_use_id`, a short target, the old decision and its note, the new decision, the changed flag, the reasons, the judge source, the old and new tier, and the replayed `would_emit`.

The target is the command for a Bash record that has a string `command`. For any other record it is the first of these `tool_input` fields that exists: `file_path`, `path`, `url`, `query`, `pattern`, `command`, `notebook_path`, `description`, `prompt`, `skill`. A field that holds a truncation marker shows the text the marker kept. When none of the fields exists the target is the whole input as JSON. The target is cut to its first line and to 60 characters, and ends with `…` when anything was cut.

Results are sorted by `ts`, then `tool_use_id`, then file, then line. The order does not depend on anything else, so two runs over the same logs and configuration print the same report.

### Text report

```
cancelli eval: config <path> (config_fingerprint <fingerprint>; overrides <list>)
  config <level>: <message>
records: <lines> lines, replayed <n>, skipped <n>, changed <n>
  skipped <n>: <skip reason>
  <n>: <needs-judge label>
  <n>: old decision annotated (older record format, stub-era or pass-through; see why)

transition matrix (rows old, columns new)
old \ new          allow         ask        deny        none needs judge
allow                  2           0           0           1           0
ask                    1           0           0           0           1
deny                   0           0           0           0           1
none                   0           0           0           1           1

changed calls (<n>)
ts                  tool          command / target                                  old → new             why
<ts>                <tool>        <target>                                          <old> → <new>         <reasons joined by "; ">
```

- The block above shows the form. The counts in its matrix are an example.
- The first line ends with `; offline` when `--offline` was given. The override list is printed in the debug form of a list of strings, as `cancelli config` prints it.
- One `config` line is printed per load diagnostic.
- One `skipped` line is printed per skip reason, sorted by reason.
- One count line is printed per distinct label among the results whose source is needs judge or input truncated, sorted by label. The labels are those of the Reasons section, such as `needs judge (offline; no logged state)` and `input truncated`.
- The `old decision annotated` line is printed when at least one result has a note on its old decision.
- The matrix has the rows `allow`, `ask`, `deny` and `none` and the columns `allow`, `ask`, `deny`, `none` and `needs judge`. There is no `needs judge` row, because no old decision has that value. The first column is 12 characters wide and each count is right-aligned in 12 characters.
- The `changed calls` table lists only changed results, in result order. Its header line is left out when there are none. The columns are 20, 14, 50 and 22 characters wide, followed by the reasons. The timestamp is cut to 19 characters, the tool name to 12 and the target to 47, with `…` marking a cut.

### JSON report

`--json` prints one JSON object per replayed record, in result order, one per line, and then one summary line.

A record object has the keys `file`, `line`, `ts`, `tool_name`, `tool_use_id`, `target`, `old`, `old_note`, `new`, `changed`, `why`, `judge`, `old_tier`, `new_tier` and `would_emit`. `old` and `new` are `allow`, `ask`, `deny`, `none` or `needs_judge`. `why` is the list of reasons. `judge` is null when no judge source applied, and otherwise an object:

```
{"kind": "reused"}
{"kind": "resent", "detail": "<why>"}
{"kind": "rebuilt", "detail": "<why>"}
{"kind": "needs_judge", "detail": "<why>"}
{"kind": "input_truncated"}
```

The summary line is `{"summary": {…}}` with the keys `config`, `config_fingerprint`, `overrides`, `diagnostics`, `offline`, `lines`, `replayed`, `skipped`, `changed` and `transitions`. `skipped` is an object from skip reason to count. `transitions` is a list of `{"old": …, "new": …, "count": …}` objects, one per pair of decisions that occurred, ordered by old then new decision in the order `allow`, `ask`, `deny`, `none`, `needs_judge`.

## Shape

One library module and one CLI arm.

`src/eval.rs`:

| Item | Role |
|---|---|
| `EvalArgs` | The inputs: log files, configuration path, the offline flag. |
| `run(args, env) -> Result<Report, String>` | Loads the configuration, reads the log files, replays every event record and returns the sorted report. Returns an error only for a missing configuration file or an unreadable log file. |
| `Report` | Configuration path, fingerprint, override list, diagnostics, the offline flag, the line count, the skip counts and the results. `replayed`, `changed` and `matrix` derive the summary numbers. |
| `RecordResult` | One replayed record, with the fields listed under "Results and their order". |
| `Decision` | `Allow`, `Ask`, `Deny`, `None`, `NeedsJudge`. Its order is the row and column order of the matrix. |
| `JudgeSource` | `Reused`, `Resent(why)`, `Rebuilt(why)`, `NeedsJudge(why)`, `InputTruncated`. Its label is the reason text. |
| `ReplayJudge` | The judge that eval plugs into the decision path. It implements `resolution::Adjudicator`, the judge interface that the decision path calls. It holds what the record logged about its judge call and whether that is reusable, and applies the source table. It notes the source it chose in a cell shared with the caller. Its fail-safe decision is `ask`. |
| `Logged` (private) | What a record logged about its judge call: state, state hash, level, context counts, model, answers, error, rubric hash, backend host, expected model. |
| `replay_one` (private) | Replays one record: rebuilds the input, decides reusability, builds the judge factory, calls `hook::evaluate_call` and assembles the result. |
| `payload_of`, `old_decision`, `decision_of`, `target_of`, `reasons`, `is_truncated` (private) | The pieces described under Behaviour. |
| `render_text`, `render_json` | The two report forms. |
| `LEGACY_HOST` | `api.typesafe.ai`, the host assumed for a record without `judge.backend_host`. |

What eval uses from other modules:

- `config::load_from` and `Config::api_key` to load the evaluated configuration and resolve the key ([tunables](../tunables/lld.md), [judge](../judge/lld.md)).
- `hook::evaluate_call`, `hook::jev_settings` and `hook::adjudicator`: the decision path, the judge settings of a configuration, and the hook's own judge, used for the stub backend ([hook](../hook/lld.md)).
- `jev::judge_logged_answers`, `jev::judge_state` and `jev::judge_action`: evaluate logged answers without a request, send a given state, and build and send a state from a transcript. `jev::backstop` gives the judge's time limit ([judge](../judge/lld.md), [judge context](../judge_context/lld.md)).
- `jev::client::host_of` for the host of a base URL.

Data flow of one run:

1. `src/main.rs` parses the arguments into `EvalArgs` and calls `run` with the process environment.
2. `run` checks that the configuration file exists and loads it. It resolves the key unless offline. It takes the rubric hash, the host of the base URL, the expected model and whether any `jev.context` key is overridden.
3. For each line, `run` parses the JSON, skips what is not a replayable event record, and calls `replay_one`.
4. `replay_one` builds the input, reads the logged judge call, decides whether its answers are reusable, and hands `hook::evaluate_call` a factory that returns a `ReplayJudge`, or the hook's judge for the stub backend.
5. `hook::evaluate_call` routes and scores the call. When it needs the judge it calls the `ReplayJudge`, which reuses, resends, rebuilds or declines, and notes which.
6. `replay_one` reads the replayed event record and the noted source, derives the old and new decision and the reasons, and returns a `RecordResult`.
7. `run` sorts the results. `main` prints `render_json` or `render_text` and exits 0.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|---|---|---|---|
| D25 Eval is log replay | `cancelli eval --logs <files> --config <path>` re-runs logged tool calls under the given configuration and reports which decisions change, old to new with reasons, with `--json` for machine output. CARE is replayed exactly. Logged judge answers are reused when the state and the rubric are unchanged. The backend is queried when the backend differs or a call newly reaches the judge: the logged state is resent, or a new one is rebuilt from the record's transcript. `--offline` skips judge calls and reports them as needing the judge | not recorded | not recorded |
| D26 First local trial | The first local judge, jev-rs with a Qwen ~4B GGUF model on the installed llama-server, is evaluated with D25 against the logged Jev answers | not recorded | not recorded |
| D28 Request order and budget keys | `jev.context.request_order` and `jev.context.request_chars` count as a changed context in eval | not recorded | not recorded |
| D29 Anchored request keys | `jev.context.request_prompts` and `jev.context.request_anchor_chars` count as a changed context in eval | not recorded | not recorded |
| D23 Local judge backends | The judge backend is any `/v1/systemone`-compatible server. For eval, the effective backend of a call is the host of the base URL together with `judge.expected_model`, as `README.md` states | not recorded | not recorded |
| Backend of a record without identity fields | A record without `judge.backend_host` counts as judged by `api.typesafe.ai`, and one without `judge.expected_model` as judged with `jev-1.13.0`. `README.md` states this rule | not recorded | Code comment in `src/eval.rs`: an environment override of the base URL was not recorded in such records |
| D21 Unscorable calls | Non-Bash calls replay through the same routing as in the hook: judged, or passed through when listed in `jev.skip_tools`. `README.md` states this for eval | not recorded | not recorded |
| `[inferred]` One decision path | Replay calls `hook::evaluate_call` with a substitute judge and duplicates no decision logic | not recorded | Code comment in `src/hook.rs`: so that eval measures exactly what the hook does |
| `[inferred]` Logged state preferred | A logged state is reused or resent in preference to rebuilding from a truncated input | Rebuilding every state from the logged input | The log truncates long `tool_input` strings, so the logged input may not be the text the judge saw |
| `[inferred]` Context change by key name | Any `jev.context` key in either override list blocks reuse | Comparing the values of the keys | The record stores the names of the overridden keys, not their values. The code comment asks that the limits be provably the same |
| `[inferred]` Stub-era verdict counts as ask | An old `final` of `unadjudicated` is compared as `ask` | not recorded | It is what enforce mode emitted for that verdict, as the note text says |
| `[inferred]` Needs judge is a decision value | A replay that cannot get a judge answer is reported as `needs judge`, not as `ask` | Reporting the fail-safe `ask` that the decision path returns | not recorded |
| `[inferred]` Exit status independent of changes | The command exits 0 whether or not decisions change | An exit status that signals changes | not recorded |

## Open Questions & Future Decisions

- `docs/DESIGN.md` records under D24 that Jev-derived data is kept out of a local judge's training, calibration, selection and evaluation, and under D26 that the first local trial is evaluated with D25 against the logged Jev answers. It does not say which holds when eval compares a local backend's decisions with logged Jev decisions.
- `[inferred]` The context comparison is by key name. A log recorded under a non-default `jev.context` and replayed under the same values still loses reuse. Storing the values, or a hash of the context limits, in each record would remove this.
- `[inferred]` CARE's path layer takes the home directory from the environment of the eval run, not from the record, because the record does not store it. "Replayed exactly" therefore assumes the same `HOME`.
- `[inferred]` The truncation check skips every Bash record. A Bash record without a string `command` is replayed from its logged `tool_input`, which may hold truncation markers, and can then be rebuilt from them.
- `[inferred]` The exit status does not say whether any decision changed, so a script must read the report.
- `[inferred]` Logged answers are read back with their choice labels in label order. An exact tie between two labels may then resolve differently than it did on the wire. `README.md` notes this.
- `[inferred]` The mode a record was logged under is not replayed. A log written with `--mode strict` replays under the evaluated configuration's mode, and the difference shows only as a `mode` reason.

### Deferred

No part of eval is recorded as deferred.

## References

- `src/eval.rs`, the `Eval` arm of `src/main.rs`
- `src/hook.rs` (`evaluate_call`, `jev_settings`, `adjudicator`), `src/jev/mod.rs` (`judge_logged_answers`, `judge_state`, `judge_action`, `backstop`), `src/jev/client.rs` (`host_of`), `src/config.rs` (`load_from`)
- `tests/eval_e2e.rs` and the unit tests in `src/eval.rs`
- `README.md`, section "Eval: replaying logs under another config (D25)"
- `docs/DESIGN.md`: D21, D23, D24, D25, D26, D28, D29
- [HLD](../hld.md)
- [specs](specs.md)
- Related nodes: [hook](../hook/lld.md), [care scoring](../care_scoring/lld.md), [judge](../judge/lld.md), [judge context](../judge_context/lld.md), [calibration](../calibration/lld.md), [logging](../logging/lld.md), [tunables](../tunables/lld.md)
