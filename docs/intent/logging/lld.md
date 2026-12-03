---
type: Low-Level Design
title: Decision log
description: The JSONL decision log, covering where it is written, how files are named and appended, the record envelope and schema, truncation of long fields, error and warning records, and what happens when it cannot be written.
tags: [lid, lld, logging]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: logging
x-lid-prefix: LOG
---

# Decision log

## Context and Design Philosophy

Every call that reaches `cancelli hook` leaves records in a log on the user's machine. In dry-run the log is the whole product: it shows what cancelli would have decided. It is also the input of `cancelli eval`, which replays logged calls under another configuration ([eval](../eval/lld.md)), and one of the reference sources of `cancelli calibrate` ([calibration](../calibration/lld.md)).

This node owns the log as a file and as a schema: where it is, how records are appended, which fields every record carries, which fields each kind of record adds, how long inputs are truncated, and what happens when writing fails. It does not own the meaning of the blocks other nodes put in a record. For those it names the block and points at the node that defines it. The [HLD](../hld.md) shows how the nodes fit together.

Terms used here:

- **JSONL.** JSON Lines: a text file in which every line is one complete JSON value.
- **Record.** One line of the log, always a JSON object.
- **Envelope.** The fields every record carries, whatever its kind.
- **Event record.** The record that describes one tool call and what cancelli made of it.
- **Error record, warning record.** A record that reports a problem: an internal failure, a judge failure, or a configuration diagnostic.
- **Scored, unscorable.** A scored call is a `Bash` call whose command CARE scored. Every other call is unscorable. The routing is defined by [hook](../hook/lld.md).
- **Truncation marker.** The object that replaces a long string in a logged input: a prefix, the original length and a SHA-256.

The design rests on six positions.

1. **`PreToolUse` only (D5).** One event record per tool call, written before the call runs. There is no record of what the call later did.
2. **A record explains itself.** Each record carries the cancelli version, the rule bank version, the mode, whether it was a dry-run, and a fingerprint of the effective tunables (D20). A record can be tied to the configuration that produced it and replayed without anything else.
3. **Safe across parallel sessions without a lock.** A record is one line, written by one append-mode write. Several Claude Code sessions can share a log file.
4. **Logging never changes the outcome.** A record that cannot be written is dropped. The decision and the exit status are the same as if it had been written.
5. **Private by default.** Files are created readable by their owner only. The judge's API key is never written. Long non-Bash inputs are cut down to a prefix and a hash.
6. **Only the hook writes.** No other subcommand appends to the log.

## Behaviour

### Where the log is written

The log directory is the first of these that is set:

1. the environment variable `CANCELLI_LOG_DIR` (an empty value counts as unset),
2. `[log] dir` in the config file,
3. the default, `~/.local/share/cancelli`.

A leading `~` that stands alone or is followed by `/` is replaced by `$HOME`. How the config file is found and validated is defined by [tunables](../tunables/lld.md).

If the directory does not exist it is created, with any missing parents, with mode 0700.

Within the directory, a record goes to the file `events-YYYY-MM-DD.jsonl`. The date is the local date at the moment the record is written, or the UTC date if the local UTC offset cannot be determined. The month and day are zero-padded. Nothing rotates or prunes these files.

### Appending a record

A record is serialized as compact JSON on a single line and ended with one newline. A newline inside a string value is escaped by the JSON encoding, so a record never spans lines.

The file is opened for appending and created with mode 0600 if it does not exist. The whole line is handed to the operating system in one write. If that write is ever reported as partial, the rest of the line is written straight after. Because the file is in append mode and each record is one write, records from processes running at the same time do not interleave.

The modes apply when the directory or file is created. An existing directory or file keeps the mode it has. `[inferred]`

### The records of one hook call

One invocation of `cancelli hook` writes records in this order:

| Order | Record | Written when |
|---|---|---|
| 1 | `error` or `warning` with stage `config` | once per configuration diagnostic, on every invocation that has any |
| 2 | `error` with stage `read_stdin` | stdin could not be read. Nothing else follows. |
| 2 | `error` with stage `parse_input` | stdin was not a JSON object. Nothing else follows. |
| 3 | `error` with stage `judge` | the judge was called and its outcome carries an error |
| 3 | `error` with stage `analyze` | the CARE analysis returned an error. No event record follows. |
| 4 | `event` | the call was evaluated to the end. Exactly one. |
| last | `error` with stage `panic` | a panic was caught. Records written before it stay. |

A call that is evaluated without any problem therefore writes exactly one record, the event. `cancelli analyze`, `judge`, `config`, `eval` and `calibrate` write nothing to the log.

### The envelope

Every record, of every kind, carries these fields.

| Field | Type | Value |
|---|---|---|
| `kind` | string | `event`, `error` or `warning` |
| `ts` | string | When the record was created, as an RFC 3339 date-time with its UTC offset, in local time. For an event record this is taken before CARE and the judge run. |
| `version` | string | The cancelli crate version |
| `rules_version` | string | The embedded rule bank's version and date as `<version>+<date>`. Empty if the bank cannot be loaded. |
| `mode` | string | The effective mode: `strict`, `balanced` or `auto` |
| `dry_run` | boolean | Whether dry-run is in effect |
| `config_fingerprint` | string | The fingerprint of the effective tunables. Defined by [tunables](../tunables/lld.md). |
| `overrides` | array of strings | The tunable keys whose value differs from the default. Defined by [tunables](../tunables/lld.md). |
| `rubric_hash` | string | The hash of the judge rubric in use. Defined by [judge](../judge/lld.md). |

The order of keys within a record is not part of the contract.

### The event record

An event record adds these fields to the envelope, for every call:

| Field | Type | Value |
|---|---|---|
| `session_id`, `tool_use_id`, `cwd`, `permission_mode`, `hook_event_name`, `transcript_path`, `tool_name` | whatever the payload held | Copied from the payload unchanged. Null when the payload lacks the field. |
| `payload_keys` | array of strings | The names of all top-level keys of the payload, including ones cancelli does not use |
| `latency_us` | integer | Microseconds from the moment stdin has been read, before the configuration is loaded, to just before the event record is written. It includes the judge call. It does not include process start-up or the reading of stdin. |

What else it carries depends on the route the call took.

**A scored Bash call** adds the CARE analysis at the top level of the record. The content of these fields is defined by [care_scoring](../care_scoring/lld.md), except where another node is named.

| Field | Type | Present |
|---|---|---|
| `command` | string, the command as received and never truncated | always |
| `views` | array of objects | always |
| `reference_normalized` | string | only when it differs from `command` |
| `layers` | object with the keys `L1`, `L2`, `L3`, `L4` | always |
| `fired_rules` | array of objects | always |
| `triggered_layers` | array of strings | always |
| `scores` | object with the numbers `sem`, `path`, `pat`, `struct` | always |
| `aggregate` | number | always |
| `provisional` | object with `strict`, `balanced`, `auto`, each `ALLOW`, `WARN` or `DENY` | always |
| `skip_predicate`, `skip_predicate_reference` | string or null | always |
| `would_adjudicate` | boolean | always |
| `judge_prompt` | object with the strings `system` and `user` | only when the judge was consulted |
| `judge` | object, defined by [judge](../judge/lld.md) | only when the judge was consulted |
| `final` | string: `allow`, `deny`, `ask` or `unadjudicated` | always |
| `fixes_applied`, `ext_applied` | arrays of strings | always |
| `would_emit` | string or null: the decision enforce mode prints, defined by [hook](../hook/lld.md) | always |

A scored record has no `tool_input`: of the Bash input only `command` is logged. It has no `care` and no `unscored` either.

**An unscorable call that is sent to the judge** adds:

| Field | Type | Value |
|---|---|---|
| `tool_input` | the payload's `tool_input`, truncated as described below | Null when the payload has none. |
| `care` | object | `{"supported": false, "reason": <reason>}`, where the reason is the one [hook](../hook/lld.md) assigned: `non-shell tool`, `missing command`, `empty command` or `command is not a string` |
| `unscored` | boolean | true |
| `provisional` | string | `WARN`. A plain string, not the per-mode object of a scored record. |
| `would_adjudicate` | boolean | true |
| `judge` | object | The judge's outcome, the same block as for a Bash WARN. Defined by [judge](../judge/lld.md). |
| `final` | string | The judge's decision: `allow`, `ask`, `deny`, or `unadjudicated` with the stub backend |
| `would_emit` | string or null | As for a scored call |
| `fixes_applied` | array of strings | The `FIX-` ids the judge call activated. Only FIX-008, the judge timeout backstop, can appear. |

It has no `command`, `views`, `layers`, `aggregate`, `judge_prompt`, `ext_applied` or any other field of the CARE analysis.

**An unscorable call whose tool is in `[jev] skip_tools`** adds only `tool_input`, truncated in the same way. It has no `care`, `unscored`, `provisional`, `would_adjudicate`, `judge`, `final`, `would_emit` or `fixes_applied`.

The `judge` block always has a `decision`. With the Jev backend it is the full judge record: the exact state text that was sent, the answers, the tier, the verdict, timing, token usage and the request id. That record is logged in full in dry-run and in enforce mode alike (D17).

### Truncation of long inputs

Before an unscorable call's `tool_input` is logged, every string value in it that is longer than `max_field_bytes` bytes is replaced by a truncation marker:

```json
{"truncated": "<the start of the string>", "len": 5000, "sha256": "<64 hex digits>"}
```

- `truncated` is the first `max_field_bytes` bytes of the string. If that cut would fall inside a multi-byte UTF-8 character, it moves back to the start of that character.
- `len` is the length of the original string in bytes.
- `sha256` is the SHA-256 of the original string's bytes, in lowercase hexadecimal.

The replacement is applied at every depth: inside nested objects and inside arrays. Object keys are never changed. Strings of `max_field_bytes` bytes or fewer, and values that are not strings, are logged as they are.

`max_field_bytes` is `[log] max_field_bytes` in the config file, 4096 by default.

Truncation applies to nothing else. A scored `command`, the CARE evidence and the `judge` block are logged whole. The judge is given the untruncated input, and the state it logs is limited only by its own context limits ([judge_context](../judge_context/lld.md)).

### Error and warning records

Each of these is the envelope plus `stage`, a message, and the fields listed. None carries `latency_us`.

| `kind` | `stage` | Fields beyond the envelope | Written when |
|---|---|---|---|
| `error` or `warning` | `config` | `config_path`: the config file consulted, or null when none could be located. `error` for an error, `message` for a warning: the diagnostic's text. | Loading the configuration produced a diagnostic. Which diagnostics exist is defined by [tunables](../tunables/lld.md), [judge](../judge/lld.md) and [calibration](../calibration/lld.md). |
| `error` | `read_stdin` | `error`: the I/O error | stdin could not be read |
| `error` | `parse_input` | `error`: `invalid JSON: <parser message>` or `payload is not a JSON object`. `stdin_len`: the number of bytes read. `stdin_sha256`: their SHA-256 in hexadecimal. | stdin was not a JSON object. The bytes themselves are not logged. |
| `error` | `judge` | `error`: the judge's error text. `session_id`, `tool_use_id`: from the payload. `backend`: the backend name. `decision`: the decision the failure led to. For an unscorable call also `tool_name` and `unscored: true`. When the failed call produced a judge record, also `level`, `state_hash`, `request_id`, `attempts` and `backend_host` from it. | The judge was called and its outcome carries an error. What counts as a failure is defined by [judge](../judge/lld.md). The event record is still written and holds the full outcome. |
| `error` | `analyze` | `error`: the analysis error. `tool_use_id`: from the payload. | The CARE analysis returned an error |
| `error` | `panic` | `error`: the panic's message, or `panic` when it has none | A panic was caught while handling the call |

`warning` records come only from configuration diagnostics. A judge call that succeeds, and a stub judge that leaves a WARN `unadjudicated`, write no error record.

### Secrets

The judge's API key never appears in a record. A judge record says where the key came from in `key_source`, and the key is removed from judge error text before the record is built. Both are defined by [judge](../judge/lld.md).

The raw stdin of a call that failed to parse is not logged, only its length and hash.

Everything else in the payload is logged as received. A secret that appears in a command, or in the first `max_field_bytes` bytes of a tool input, is in the log, and in the judge's `state` when the call was judged. `[inferred]`

### When the log cannot be written

If the directory cannot be created, or the file cannot be opened or written, the record is dropped. Nothing is printed and nothing is retried. The call carries on: later records are still attempted, the decision is still printed in enforce mode, and the exit status is still 0. There is no second channel on which to report the failure.

## Shape

**`src/logging.rs`** (file handling, hashing and truncation; it knows nothing about record content)

| Item | Role |
|---|---|
| `now() -> OffsetDateTime` | The current local time, or UTC when the local offset cannot be determined. |
| `ts(t) -> String` | An RFC 3339 timestamp. |
| `file_for(dir, t) -> PathBuf` | `<dir>/events-YYYY-MM-DD.jsonl` for the date of `t`. |
| `append(dir, t, record) -> io::Result<PathBuf>` | Create the directory if needed, serialize the record as one line, append it with one write, and return the file's path. |
| `sha256_hex(bytes) -> String` | Lowercase hexadecimal SHA-256. |
| `truncate_strings(value, max) -> Value` | A copy of a JSON value with every string longer than `max` bytes replaced by a truncation marker. |

**`src/hook.rs`** (record assembly)

| Item | Role |
|---|---|
| `base_record(kind, loaded)` (private) | Build the envelope from the loaded configuration. |
| `write(loaded, record)` (private) | Append one record to the configured directory at the current time, and discard any failure. The only caller of `logging::append`. |
| `error_record(loaded, stage, error, extra)` | An error record: the envelope, `stage`, `error` and the extra fields. |
| `log_error(loaded, stage, error, extra)` | Build an error record and write it. |
| `load_config(env, args)` | Load the configuration and write one record per diagnostic. |
| `judge_error_record(loaded, payload, outcome, unscored)` (private) | The stage `judge` record for a failed judge call, or nothing when the call did not fail. |
| `evaluate_call(...) -> Evaluated` | Build the event record and the error records of one call without writing them. |
| `run(stdin, args, env)` | Write the `parse_input` record, or else write the call's error records, add `latency_us` to the event record and write it. |

**`src/main.rs`**: writes the `read_stdin` and `panic` records through `hook::log_error`.

**`src/config.rs`**: `Config.log_dir` and `Config.max_field_bytes` hold the resolved directory and the truncation threshold. `DEFAULT_LOG_DIR` is the default directory, `expand_tilde` expands the leading `~`, and `Env.log_dir` is the captured `CANCELLI_LOG_DIR`.

**Serialized types from other nodes**

- `engine::Analysis` ([care_scoring](../care_scoring/lld.md)): its fields are merged into the event record of a scored call.
- `resolution::JudgeOutcome`, with `jev::JudgeRecord` flattened into it ([judge](../judge/lld.md)): the `judge` block.
- `config::Loaded.fingerprint` and `config::Loaded.overrides` ([tunables](../tunables/lld.md)): `config_fingerprint` and `overrides`.

**Data flow**

```
hook::load_config ─▶ one record per diagnostic ──────────────────┐
hook::run: stdin not an object ─▶ error_record("parse_input") ───┤
hook::evaluate_call                                              │
  base_record("event") + payload fields + payload_keys           │
  scored:      + Analysis fields + would_emit                    │
  unscorable:  + truncate_strings(tool_input)                    │
               + care, unscored, provisional, judge, final, ...  │
  judge failed: judge_error_record ─▶ Evaluated.errors           │
hook::run: errors first, then event + latency_us ────────────────┤
main: read_stdin and panic error records ────────────────────────┤
                                                                 ▼
                         hook::write ─▶ logging::append(log_dir, now(), record)
                                         create dir 0700, open append 0600, one write
                                         <log_dir>/events-YYYY-MM-DD.jsonl
```

The log is read back by `cancelli eval` and `cancelli calibrate`, and by the user with the `jq` and DuckDB recipes in `README.md`.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|---|---|---|---|
| D5 Data | JSONL, `PreToolUse` only. | A join with the `PostToolUse` outcome of each call, excluded by D5. | not recorded |
| Log location (`docs/DESIGN.md`, "Implementation defaults") | `$CANCELLI_LOG_DIR`, else `[log] dir`, else `~/.local/share/cancelli/`. One file per local date, `events-YYYY-MM-DD.jsonl`, mode 0600, appended with a single write per record on a file opened with `O_APPEND`. | not recorded | The single append write is "for safety across parallel sessions". Nothing else is recorded. |
| Non-Bash tools (`docs/DESIGN.md`, "Implementation defaults", kept by D21) | Log `tool_name` and `tool_input`. String fields over 4 KiB, configurable as `max_field_bytes`, are truncated and accompanied by their length and SHA-256. | not recorded | not recorded |
| Hook contract: payload keys | The payload's raw key names are preserved in the log as `payload_keys`. | not recorded | not recorded |
| D20 Traceable records | Every record carries `config_fingerprint` and `overrides`, and `rubric_hash`. Their computation belongs to [tunables](../tunables/lld.md). | not recorded | not recorded |
| D17 Judge record in dry-run | The full request state, answers, tier, verdict, latency, usage and request id are logged, in dry-run as in enforce mode. The record belongs to [judge](../judge/lld.md). | not recorded | not recorded |
| D21 Record of an unscorable call | The input is still logged raw, truncated with a SHA-256. A judged call adds `care`, `unscored`, `provisional`, `would_adjudicate`, `judge`, `final`, `would_emit` and `fixes_applied`. A `skip_tools` call adds nothing. | not recorded | not recorded |
| `provisional` of an unscorable call (`README.md`) | The plain string `WARN`. | The per-mode object with `strict`, `balanced` and `auto` that a scored record has. | `README.md`: there is no score, so the WARN holds by rule and is the same in every mode, and filtering on `unscored` keeps these records out of CARE score calibration. |
| API key (`docs/DESIGN.md`, "Config") | The key is never written to logs. | not recorded | not recorded |
| A failed write `[inferred]` | The record is dropped silently. | not recorded | Code comment in `src/hook.rs`: there is nowhere to report a logging failure without breaking the hook contract, since stdout must stay empty. |
| Directory mode `[inferred]` | A log directory that cancelli creates gets mode 0700. | not recorded | not recorded |

## Open Questions & Future Decisions

- **Retention.** One file per local day, kept for ever. Nothing rotates, compresses or deletes log files. No decision is recorded. `[inferred]`
- **Size of scored records.** `max_field_bytes` covers only the `tool_input` of unscorable calls. A long Bash command is logged whole in `command`, again in `views` and in the judge's `state`. No decision is recorded on bounding them. `[inferred]`
- **Secrets in payloads.** Commands and tool inputs are logged as received. Only cancelli's own API key is kept out. `[inferred]`
- **No home directory.** With neither `CANCELLI_LOG_DIR` nor `$HOME` set, the default `~/.local/share/cancelli` is not expanded, and the log is written under a directory literally named `~`, relative to the working directory. `[inferred]`
- **Midnight.** The file is chosen by the date at the moment of writing, while `ts` is taken when the record is created. An event that straddles local midnight lands in the next day's file with the previous day's `ts`. `[inferred]`
- **Diagnostics after a panic.** The configuration is loaded a second time to write the `panic` record, so any configuration diagnostics are written twice for that call. `[inferred]`
- **Truncation markers and real inputs.** A tool input that genuinely is an object with exactly the keys `truncated`, `len` and `sha256` cannot be told apart from a marker by a reader of the log. `[inferred]`

### Deferred

Nothing is recorded as deferred. D5 excludes the `PostToolUse` join rather than postponing it.

## References

- [specs.md](specs.md): the EARS specs of this node.
- [HLD](../hld.md), [hook](../hook/lld.md), [care_scoring](../care_scoring/lld.md), [judge](../judge/lld.md), [judge_context](../judge_context/lld.md), [tunables](../tunables/lld.md), [eval](../eval/lld.md), [calibration](../calibration/lld.md).
- `src/logging.rs`: file handling, hashing and truncation, with its unit tests. `src/hook.rs` and `src/main.rs`: record assembly. `src/config.rs`: the log directory and `max_field_bytes`, with unit tests of their resolution.
- `src/engine.rs` (`Analysis`), `src/resolution.rs` (`JudgeOutcome`), `src/jev/mod.rs` (`JudgeRecord`): the types serialized into an event record.
- `tests/e2e.rs`, `tests/jev_e2e.rs`, `tests/tuning_e2e.rs`, `tests/local_backend.rs`, `tests/eval_e2e.rs`: the end-to-end tests that assert on log content.
- `README.md`: "Log schema" and "Examining the data".
- `docs/DESIGN.md`: decision D5, the section "Log record (per PreToolUse)", and the "Log location" and "Non-Bash tools" entries of "Implementation defaults".
