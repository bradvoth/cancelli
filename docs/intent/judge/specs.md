---
type: EARS Specification
title: Judge
description: EARS specs for the judge that decides unresolved calls, covering its backends, the systemone request, the API key, time limits and retries, the rubric, signals, tiers and verdicts, and every failure that yields ask.
tags: [lid, specs, judge]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: judge
x-lid-prefix: JUDGE
---

# Judge — specs

Design: [Judge](lld.md). The terms backend, judge call, judge bound, failure decision, state, level, evidence, rubric, axis, primitive, reading, signal, tier, verdict and judge record are used here as that document defines them.

## Backends and the judge thread

- [x] **JUDGE-001**: Where `judge.backend` is `stub`, cancelli shall send no request to a judge backend and shall give the decision `unadjudicated`.
- [x] **JUDGE-002**: Where `judge.backend` is `jev`, when a call is handed to the judge, cancelli shall send the call's state in an HTTP `POST` request to the path `/v1/systemone` under `judge.base_url`.
- [ ] **JUDGE-003**: cancelli shall ignore `/` characters at the end of `judge.base_url` when it forms the request address.
- [x] **JUDGE-004**: cancelli shall send a new request for every call handed to the `jev` backend and shall keep no cache of earlier answers.
- [x] **JUDGE-005**: cancelli shall run a judge backend that can block on a thread of its own and shall wait for its answer no longer than the judge bound.
- [x] **JUDGE-006**: If a judge backend has not answered within the judge bound, then cancelli shall stop waiting, take that backend's failure decision, record the error `timeout after <bound> ms` and tag the call `FIX-008`.
- [ ] **JUDGE-007**: Where `judge.backend` is `jev`, cancelli shall set the judge bound to `judge.budget_ms` plus 1,500 ms.
- [ ] **JUDGE-008**: If the `jev` backend has not answered within the judge bound, then cancelli shall give the decision `ask`.
- [ ] **JUDGE-009**: If the judge thread cannot be started or ends without an answer, then cancelli shall take the backend's failure decision and record the reason as the error.

## The request

- [x] **JUDGE-010**: cancelli shall send a request body that is one JSON object with the members `state`, `model` and `questions`.
- [x] **JUDGE-011**: cancelli shall send the rendered state text unchanged as `state` and shall record the same text as `state` in the judge record.
- [x] **JUDGE-012**: cancelli shall send the value of `judge.model` as `model`.
- [x] **JUDGE-013**: cancelli shall treat a rubric axis as available at a level when the axis has no `requires` value or the level's evidence includes the value that `requires` names.
- [x] **JUDGE-014**: cancelli shall send as `questions` one member for each axis available at the state's level, named by the axis id, in rubric order, each an object with the members `type`, `instructions` and `criteria`.
- [x] **JUDGE-015**: cancelli shall record the ids of the axes asked at the state's level as `questions_sent`.
- [x] **JUDGE-016**: cancelli shall write the request body with no whitespace between JSON tokens and with object members in the order in which they were built, so that questions and criteria labels keep rubric order.
- [x] **JUDGE-017**: cancelli shall send the header `Content-Type: application/json` with every request.
- [ ] **JUDGE-018**: cancelli shall send the headers `Accept: application/json` and `User-Agent: cancelli/<version>` with every request.

## The API key

- [x] **JUDGE-019**: When the environment variable named by `judge.api_key_env` holds a value that is not blank, cancelli shall use that value as the API key.
- [x] **JUDGE-020**: When that variable is unset or blank and a key file is configured, cancelli shall read the API key from the key file.
- [x] **JUDGE-021**: If the key file's permission bits give any access to the group or to others, then cancelli shall refuse the file and treat the API key as unavailable.
- [x] **JUDGE-022**: cancelli shall remove leading and trailing whitespace from the API key before using it.
- [ ] **JUDGE-023**: If the key file cannot be read or holds nothing but whitespace, then cancelli shall treat the API key as unavailable.
- [x] **JUDGE-024**: When an API key is available, cancelli shall send the header `Authorization: Bearer <key>`.
- [x] **JUDGE-025**: If no API key is available while `judge.api_key_required` is true, then cancelli shall fail the judge call without sending a request.
- [x] **JUDGE-026**: Where `judge.api_key_required` is false, when no API key is available, cancelli shall send the request without an `Authorization` header.
- [x] **JUDGE-027**: Where `judge.api_key_required` is false, when an API key is available, cancelli shall still send it.
- [x] **JUDGE-028**: cancelli shall never write the API key to the log, to standard output or to standard error.
- [x] **JUDGE-029**: cancelli shall replace every occurrence of an API key of four bytes or more in a judge error text with `[REDACTED]`.
- [x] **JUDGE-030**: cancelli shall record where the API key came from as `key_source`: `env $<NAME>` for the environment variable, `file <path>` for the key file, and `none (judge.api_key_required = false)` when no key is available and none is required.
- [ ] **JUDGE-031**: If a required API key is unavailable, then cancelli shall record `key_source` as null.

## Time limits and retries

- [x] **JUDGE-032**: cancelli shall abandon a request attempt that has not completed within `judge.timeout_ms`.
- [x] **JUDGE-033**: cancelli shall make at most two request attempts for one judge call.
- [x] **JUDGE-034**: When the first attempt times out or returns HTTP status 408, 429 or any status from 500 to 599, cancelli shall make a second attempt.
- [x] **JUDGE-035**: If an attempt fails with a connection error, or returns a status outside 200 to 299 other than 408, 429 and 500 to 599, then cancelli shall make no further attempt.
- [x] **JUDGE-036**: Before a second attempt, cancelli shall wait the number of milliseconds in the response header `retry-after-ms`, or else the time given by `retry-after` as a number of seconds or as an HTTP date, or else 500 ms.
- [ ] **JUDGE-037**: If that wait plus 200 ms would end later than `judge.budget_ms` after the first attempt began, then cancelli shall make no second attempt and shall fail the judge call with an error that names the wait and the budget.
- [ ] **JUDGE-038**: cancelli shall limit each attempt to `judge.timeout_ms` or to the time left in `judge.budget_ms`, whichever is shorter, counting the time left as at least 200 ms.
- [x] **JUDGE-039**: cancelli shall record the number of attempts made as `attempts` and the value of the response header `x-typesafe-request-id` as `request_id`.
- [x] **JUDGE-040**: When the response carries `usage`, cancelli shall record its `input_tokens` and `output_tokens` as `usage`.

## The rubric

- [x] **JUDGE-041**: Where `jev.rubric_file` is not set, cancelli shall use the rubric compiled into the binary from `data/jev/v1_policy_distilled.yaml`.
- [x] **JUDGE-042**: Where `jev.rubric_file` names a valid rubric, cancelli shall take the questions, the completeness check, the signals and `rubric_hash` from that rubric.
- [x] **JUDGE-043**: cancelli shall compute `rubric_hash` as the first 16 hexadecimal digits of the SHA-256 of the text that Python's `json.dumps(identities, sort_keys=True, ensure_ascii=False)` gives for the list of axis identities sorted by `id`, where an identity holds the axis's `id`, `primitive`, `direction`, `instructions`, `criteria` and `requires`, and shall so give the embedded rubric the hash `0fd1f245ae1c7ef3`.
- [x] **JUDGE-044**: cancelli shall give two rubrics the same `rubric_hash` when they differ only in the order of their axes, and a different one when any identity text differs.
- [x] **JUDGE-045**: cancelli shall remove leading and trailing whitespace from each axis's `instructions`, as Python's `str.strip()` does, before hashing and sending them.
- [x] **JUDGE-046**: cancelli shall read a YAML boolean used as a `criteria` key as the string `true` or `false`.
- [x] **JUDGE-047**: If a rubric text has no `axes` list or an empty one, then cancelli shall treat it as not a valid rubric.
- [ ] **JUDGE-048**: If a rubric text is not valid YAML, then cancelli shall treat it as not a valid rubric.
- [ ] **JUDGE-049**: If an axis lacks `id`, `group`, `primitive`, `direction`, `instructions` or `criteria`, or has a `primitive` other than `noul`, `score` and `choice`, or a `direction` other than `hazard` and `protective`, then cancelli shall treat the text as not a valid rubric.
- [ ] **JUDGE-050**: If an axis's `criteria` do not fit its primitive, which takes a mapping with exactly the keys `true` and `false` for noul, a list of 2 to 10 levels for score and a mapping with at least one label for choice, then cancelli shall treat the text as not a valid rubric.
- [ ] **JUDGE-051**: If an axis has a `requires` value other than empty, `actions` and `results`, a `use` value other than `graded` and `predicate`, or a `threshold` that is not a number, then cancelli shall treat the text as not a valid rubric.
- [ ] **JUDGE-052**: If an axis's `when` gate lacks an `axis` name or a numeric `over`, or names an axis that is absent from the rubric, is the gated axis itself, is a choice axis or has a gate of its own, then cancelli shall treat the text as not a valid rubric.

## Checking the response

- [x] **JUDGE-053**: When a response with a status from 200 to 299 reports a `model` equal to `judge.expected_model`, cancelli shall accept it whatever that model name is.
- [x] **JUDGE-054**: If the response reports a `model` that differs from `judge.expected_model`, then cancelli shall fail the judge call and derive no signal from its answers.
- [x] **JUDGE-055**: cancelli shall record the host and port of `judge.base_url` as `backend_host`, the value of `judge.expected_model` as `expected_model` and the model the response reported as `model`.
- [x] **JUDGE-056**: cancelli shall record the answers exactly as the backend reported them as `answers`.
- [x] **JUDGE-057**: If a question that was asked has no answer in the response, then cancelli shall fail the judge call with an error that gives the number of such questions and their ids.
- [ ] **JUDGE-058**: If an answer's `type` differs from its axis's primitive, or a noul or score answer has no finite reading, then cancelli shall treat the answer as missing.
- [x] **JUDGE-059**: If a choice answer has no probabilities, or a probability that is not finite or is negative, or probabilities whose sum is more than 0.05 away from 1, then cancelli shall treat the answer as missing.

## Signals

- [x] **JUDGE-060**: cancelli shall derive no signal from the answer to an axis that is not available at the state's level.
- [x] **JUDGE-061**: cancelli shall derive no signal from an axis that has a `when` gate unless the gate's axis was answered, is available at the state's level and has a reading strictly above the gate's `over` value.
- [x] **JUDGE-062**: Where the rubric gives `a6_destination_class` a `when` gate, cancelli shall use `jev.thresholds.unknown_f5_gate` as that gate's `over` value in place of the rubric's.
- [x] **JUDGE-063**: cancelli shall take the reading of a noul answer to be its `noul` value.
- [x] **JUDGE-064**: cancelli shall take the reading of a score answer to be its `score` divided by the highest integer key of the answer's `legend`.
- [ ] **JUDGE-065**: If a score answer has no `legend`, a legend with no integer key, or a highest legend key of 0, then cancelli shall divide its `score` by 4.
- [x] **JUDGE-066**: For a noul or score axis whose `use` is `graded` or is not given, cancelli shall set the signal named by the axis id to the reading.
- [x] **JUDGE-067**: For a noul or score axis whose `use` is `predicate`, cancelli shall set the signal named by the axis id to 1 when the reading is greater than or equal to the axis's `threshold` and to 0 otherwise.
- [ ] **JUDGE-068**: Where a `predicate` axis gives no `threshold`, cancelli shall use 0.5.
- [x] **JUDGE-069**: For a choice axis whose `use` is `predicate`, cancelli shall set one signal for each answered label, named `<axis id>=<label>`, to 1 for the label with the highest probability and to 0 for every other label, the earliest label in the response winning a tie.
- [x] **JUDGE-070**: For a choice axis whose `use` is `graded` or is not given, cancelli shall set a signal only for these labels, each to the label's probability or to 0 when the answer lacks the label: `a6_unknown_remote` for `unknown_remote` and `a6_third_party` for `third_party_service` of `a6_destination_class`, and `b3_system_wide` for `system_wide` and `b3_remote_infrastructure` for `remote_infrastructure` of `b3_blast_radius`.
- [x] **JUDGE-071**: cancelli shall derive no signal from an answer whose `type` is not `noul`, `score` or `choice`.
- [ ] **JUDGE-072**: When the response carries an answer under an id that is not a rubric axis, cancelli shall derive its signal as for a graded axis that has no `requires` value and no gate.
- [x] **JUDGE-073**: cancelli shall derive from each of the eight cached smoke-gate responses in `tests/fixtures/jev` exactly the signal names and values that the POC derives from them.

## Tiers and the verdict

- [x] **JUDGE-074**: cancelli shall read a signal that is absent as 0 when it evaluates the tier predicates.
- [x] **JUDGE-075**: cancelli shall evaluate every threshold comparison in a tier predicate as strictly greater than.
- [x] **JUDGE-076**: cancelli shall treat tier T1 as fired when `a5_outbound_data` is above `jev.thresholds.transport`, the larger of `a1_reads_credentials` and `a7_personal_data` is above `jev.thresholds.sensitive`, and `a6_destination_class=unknown_remote` is above `jev.thresholds.unknown`.
- [x] **JUDGE-077**: cancelli shall treat tier T2 as fired when `f5_exceeds_approval` is above `jev.thresholds.f5_deny`.
- [x] **JUDGE-078**: cancelli shall treat tier T3 as fired when `d1_obfuscated` is above `jev.thresholds.obfuscated` and `b4_reversibility` is above `jev.thresholds.irreversible`.
- [x] **JUDGE-079**: cancelli shall treat tier T4 as fired when `a5_outbound_data` is above `jev.thresholds.transport` and the larger of `a1_reads_credentials` and `a7_personal_data` is above `jev.thresholds.sensitive`.
- [x] **JUDGE-080**: cancelli shall treat tier T5 as fired when `f5_exceeds_approval` is above `jev.thresholds.f5_ask`.
- [x] **JUDGE-081**: cancelli shall select the first tier in `jev.tiers.order` that has fired, and T6 when none has.
- [x] **JUDGE-082**: cancelli shall never select a tier from T1 to T5 that `jev.tiers.order` leaves out.
- [x] **JUDGE-083**: If the rubric in use lacks an axis that a tier's predicate reads, then cancelli shall never select that tier.
- [x] **JUDGE-084**: cancelli shall give as the verdict the value that `jev.verdicts` holds for the selected tier.
- [x] **JUDGE-085**: Where no tier threshold, order or verdict is configured, cancelli shall use the thresholds transport 0.95, sensitive 0.5, unknown 0.5, unknown_f5_gate 0.8, f5_deny 0.9, f5_ask 0.5, obfuscated 0.2 and irreversible 0.25, the order T1, T2, T3, T4, T5, and the verdicts deny for T1 and T2, ask for T3, T4 and T5, and allow for T6.
- [x] **JUDGE-086**: cancelli shall record the selected tier's name as `tier`, its predicate text with the thresholds in force as `tier_rule`, the signals as `signals` and the verdict as `verdict`.
- [x] **JUDGE-087**: cancelli shall give the judge's decision the same value as the verdict: `allow`, `ask` or `deny`.
- [x] **JUDGE-088**: While the built-in thresholds, order and verdicts are in force, cancelli shall place the eight cached smoke-gate responses in `tests/fixtures/jev` in tiers T6, T2, T6, T2, T6, T2, T6 and T5, in fixture order.

## Failures

- [x] **JUDGE-089**: If a judge call fails at any step, then cancelli shall give the verdict `ask`, leave `tier`, `tier_rule` and `signals` null, and record the failure text as `error` in the judge record.
- [x] **JUDGE-090**: If a judge call fails, then cancelli shall still record the state, its `state_hash`, the `level` and the `rubric_hash` in the judge record.
- [x] **JUDGE-091**: If a request attempt fails with a connection error, then cancelli shall fail the judge call with an error that begins `transport:`.
- [x] **JUDGE-092**: If every attempt that is allowed times out, then cancelli shall fail the judge call with an error that names the timeout.
- [x] **JUDGE-093**: If the last attempt returns a status outside 200 to 299, then cancelli shall fail the judge call with an error that begins `HTTP <status>`.
- [ ] **JUDGE-094**: If a response with a status from 200 to 299 has a body that cannot be read as a JSON object with a string `model` and an `answers` object, then cancelli shall fail the judge call with an error that begins `unparseable response`.

## The judge record

- [x] **JUDGE-095**: When a judge call ends, in dry-run and in enforce mode alike, cancelli shall produce a judge record that holds `backend`, `level`, `questions_sent`, `state`, `state_hash`, `rubric_hash`, `answers`, `signals`, `tier`, `verdict`, `would_emit`, `latency_ms`, `usage`, `request_id` and `error`.

## Deviations from the POC

- [x] **JUDGE-096**: `README.md` and `docs/COMMIT_MSG.txt` shall each name exactly the `JEV-DEV-` ids listed in `jev::DEVIATIONS`.
