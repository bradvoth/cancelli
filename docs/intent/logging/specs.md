---
type: EARS Specification
title: Decision log specs
description: EARS specifications for the decision log's location and files, the record envelope, the event record of scored and unscorable calls, truncation, error and warning records, secrets and write failures.
tags: [lid, specs, logging]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: logging
x-lid-prefix: LOG
---

# Decision log — specs

Design: [Decision log](lld.md). The terms record, envelope, event record, error record, warning record, scored, unscorable and truncation marker are used here as that document defines them. `max_field_bytes` is the truncation threshold it describes.

## Location and files

- [x] **LOG-001**: While the environment variable `CANCELLI_LOG_DIR` is set to a non-empty value, cancelli shall write its log records in the directory that value names.
- [x] **LOG-002**: While `CANCELLI_LOG_DIR` is unset or empty and the config file sets `[log] dir`, cancelli shall write its log records in the directory `[log] dir` names.
- [x] **LOG-003**: While `CANCELLI_LOG_DIR` is unset or empty and the config file does not set `[log] dir`, cancelli shall write its log records in `~/.local/share/cancelli`.
- [x] **LOG-004**: When the log directory, from whichever of those three sources, is `~` or begins with `~/` and `$HOME` is set, cancelli shall replace the leading `~` with the value of `$HOME`.
- [x] **LOG-005**: When the log directory does not exist, cancelli shall create it, together with any missing parent directories, before it appends the record.
- [ ] **LOG-006**: When cancelli creates the log directory, cancelli shall give it mode 0700.
- [ ] **LOG-007**: When cancelli writes a record, cancelli shall append it to the file `events-YYYY-MM-DD.jsonl` in the log directory, where `YYYY-MM-DD` is the zero-padded local date at the moment of writing, or the UTC date if the local UTC offset cannot be determined.
- [x] **LOG-008**: When cancelli creates a log file, cancelli shall give it mode 0600.
- [x] **LOG-009**: When cancelli writes a record, cancelli shall append it after the file's existing content as one line of compact JSON ended by a single newline, with any newline inside a string value escaped.
- [ ] **LOG-010**: While several cancelli processes append to the same log file at the same time, cancelli shall write every record as one whole line that no other record interrupts.
- [ ] **LOG-011**: While running `analyze`, `judge`, `config`, `eval` or `calibrate`, cancelli shall append nothing to the log.

## Envelope

- [x] **LOG-012**: When cancelli writes a record, cancelli shall give it a `kind` of `event`, `error` or `warning`.
- [ ] **LOG-013**: When cancelli writes a record, cancelli shall give it a `ts` holding the time the record was created as an RFC 3339 date-time with its UTC offset, in local time, or in UTC if the local UTC offset cannot be determined.
- [ ] **LOG-014**: When cancelli writes a record, cancelli shall give it a `version` holding the cancelli crate version.
- [x] **LOG-015**: When cancelli writes a record, cancelli shall give it a `rules_version` holding the embedded rule bank's version and date joined as `<version>+<date>`.
- [x] **LOG-016**: When cancelli writes a record, cancelli shall give it a `mode` holding the effective mode, `strict`, `balanced` or `auto`, and a boolean `dry_run` holding whether dry-run is in effect.
- [x] **LOG-017**: When cancelli writes a record of any kind, cancelli shall give it a `config_fingerprint` holding the fingerprint of the effective tunables and an `overrides` array holding the tunable keys whose value differs from the default.
- [x] **LOG-018**: When cancelli writes a record, cancelli shall give it a `rubric_hash` holding the hash of the judge rubric in use.

## Event record

- [x] **LOG-019**: When the payload of a hook call is a JSON object and the call's CARE analysis does not return an error, cancelli shall write exactly one `event` record for the call, in dry-run and in enforce mode alike.
- [x] **LOG-020**: When cancelli builds an event record, cancelli shall copy the payload's `tool_name`, `tool_use_id` and `transcript_path` into it unchanged.
- [ ] **LOG-021**: When cancelli builds an event record, cancelli shall copy the payload's `session_id`, `cwd`, `permission_mode` and `hook_event_name` into it unchanged.
- [ ] **LOG-022**: If the payload lacks any of `session_id`, `tool_use_id`, `cwd`, `permission_mode`, `hook_event_name`, `transcript_path` or `tool_name`, then cancelli shall record that field as null in the event record.
- [ ] **LOG-023**: When cancelli builds an event record, cancelli shall set `payload_keys` to an array of the names of all top-level keys of the payload, including keys cancelli does not use.
- [x] **LOG-024**: When cancelli writes an event record, cancelli shall set `latency_us` to the whole number of microseconds from the moment stdin has been read, before the configuration is loaded, to the moment just before the event record is written.

## Scored Bash calls

- [x] **LOG-025**: When a call is scored, cancelli shall put the CARE analysis fields `command`, `views`, `layers`, `fired_rules`, `scores`, `aggregate`, `provisional`, `skip_predicate`, `would_adjudicate`, `final` and `fixes_applied` at the top level of the event record, with `provisional` an object holding the keys `strict`, `balanced` and `auto`.
- [ ] **LOG-026**: When a call is scored, cancelli shall also put `triggered_layers`, `skip_predicate_reference` and `ext_applied` at the top level of the event record, and `reference_normalized` only when its value differs from `command`.
- [x] **LOG-027**: When the judge was consulted for a scored call, cancelli shall put in the event record `judge_prompt`, an object with the strings `system` and `user`, and `judge`, the judge's outcome.
- [ ] **LOG-028**: When the judge was not consulted for a scored call, cancelli shall leave `judge_prompt` and `judge` out of the event record.
- [ ] **LOG-029**: When a call is scored, cancelli shall leave `tool_input`, `care` and `unscored` out of the event record.
- [ ] **LOG-030**: When a call is scored, cancelli shall log `command` in full whatever its length and shall never replace it with a truncation marker.

## Unscorable calls

- [x] **LOG-031**: When a call is unscorable, cancelli shall put the payload's `tool_input` in the event record, with its long strings replaced by truncation markers.
- [ ] **LOG-032**: If the payload of an unscorable call has no `tool_input`, then cancelli shall record `tool_input` as null.
- [x] **LOG-033**: When an unscorable call is sent to the judge, cancelli shall put in the event record `care` as `{"supported": false, "reason": <unscorable reason>}`, `unscored` as true, `provisional` as the string `WARN`, `would_adjudicate` as true, `judge` as the judge's outcome and `final` as the judge's decision.
- [ ] **LOG-034**: When an unscorable call is sent to the judge, cancelli shall set `fixes_applied` in the event record to an array of the `FIX-` ids the judge call activated.
- [x] **LOG-035**: When a call is unscorable, cancelli shall leave `command`, `views`, `layers`, `fired_rules`, `scores`, `aggregate`, `judge_prompt` and `ext_applied` out of the event record.
- [x] **LOG-036**: When an unscorable call's tool is exempted by `[jev] skip_tools`, cancelli shall add only `tool_input` to the event record and shall leave out `care`, `unscored`, `provisional`, `would_adjudicate`, `judge`, `final`, `would_emit` and `fixes_applied`.

## Truncation

- [x] **LOG-037**: When a string value in an unscorable call's `tool_input` is longer than `max_field_bytes` bytes, cancelli shall log in its place an object with the keys `truncated`, `len` and `sha256`.
- [x] **LOG-038**: When cancelli builds a truncation marker, cancelli shall set `truncated` to the first `max_field_bytes` bytes of the string, `len` to the string's length in bytes and `sha256` to the SHA-256 of the string's bytes in lowercase hexadecimal.
- [ ] **LOG-039**: If cutting a string at `max_field_bytes` bytes would split a multi-byte UTF-8 character, then cancelli shall end `truncated` at the start of that character.
- [x] **LOG-040**: When a value in an unscorable call's `tool_input` is a string of `max_field_bytes` bytes or fewer, or is not a string, cancelli shall log it unchanged.
- [ ] **LOG-041**: When an unscorable call's `tool_input` holds nested objects or arrays, cancelli shall truncate long strings at every depth and shall leave every object key unchanged.
- [x] **LOG-042**: While the config file does not set `[log] max_field_bytes`, cancelli shall use 4096 as `max_field_bytes`.
- [ ] **LOG-043**: While the config file sets `[log] max_field_bytes`, cancelli shall use that value as `max_field_bytes`.

## Error and warning records

- [x] **LOG-044**: When loading the configuration for a hook call produces a diagnostic, cancelli shall write one record for it whose `kind` is the diagnostic's level, `error` or `warning`, whose `stage` is `config`, and which holds the diagnostic's text in `error` for an error and in `message` for a warning.
- [ ] **LOG-045**: When cancelli writes a `config` record, cancelli shall set `config_path` to the path of the config file it consulted, or to null when no config file path could be determined.
- [x] **LOG-046**: If stdin is not valid JSON, then cancelli shall write an `error` record whose `stage` is `parse_input` and whose `stdin_sha256` is the SHA-256 of the bytes read, in hexadecimal.
- [ ] **LOG-047**: If stdin is valid JSON but not a JSON object, then cancelli shall write an `error` record whose `stage` is `parse_input`, with the same fields as for invalid JSON.
- [ ] **LOG-048**: When cancelli writes a `parse_input` record, cancelli shall set `stdin_len` to the number of bytes read and `error` to `invalid JSON: <parser message>` or to `payload is not a JSON object`, and shall not include the bytes themselves.
- [x] **LOG-049**: When a judge call's outcome carries an error, cancelli shall write, in addition to the event record, an `error` record whose `stage` is `judge`, whose `error` is the outcome's error text, whose `tool_use_id` is the payload's and whose `decision` is the decision the failure led to.
- [x] **LOG-050**: When the failed judge call was for an unscorable call, cancelli shall add the payload's `tool_name` and `unscored` as true to the `judge` error record.
- [x] **LOG-051**: When the failed judge call produced a judge record, cancelli shall copy that record's `backend_host` into the `judge` error record.
- [ ] **LOG-052**: When cancelli writes a `judge` error record, cancelli shall set `session_id` to the payload's and `backend` to the outcome's backend name, or `jev` when it has none, and, when the failed call produced a judge record, shall copy that record's `level`, `state_hash`, `request_id` and `attempts`.
- [x] **LOG-053**: When a judge call's outcome carries no error, cancelli shall write no `error` record for it.
- [ ] **LOG-054**: If the CARE analysis of a Bash command returns an error, then cancelli shall write an `error` record whose `stage` is `analyze`, whose `error` is the analysis error's text and whose `tool_use_id` is the payload's.
- [ ] **LOG-055**: If stdin cannot be read, then cancelli shall write an `error` record whose `stage` is `read_stdin` and whose `error` is the I/O error's text.
- [ ] **LOG-056**: If cancelli panics while handling a hook call, then cancelli shall write an `error` record whose `stage` is `panic` and whose `error` is the panic's message, or `panic` when the panic carries no text message.
- [ ] **LOG-057**: If a hook call ends in a `read_stdin`, `parse_input` or `analyze` error record, then cancelli shall write no `event` record for that call.
- [ ] **LOG-058**: When one hook call writes several records, cancelli shall write the `config` records first, then the call's `judge` or `analyze` error record, then the `event` record.

## Secrets and write failures

- [x] **LOG-059**: When cancelli writes a record, cancelli shall leave the judge's API key out of every field of it.
- [ ] **LOG-060**: If the log directory cannot be created, or the log file cannot be opened or written, then cancelli shall drop the record without printing anything and shall produce the same stdout and the same exit status as when the record is written.
