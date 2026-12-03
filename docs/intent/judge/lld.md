---
type: Low-Level Design
title: Judge
description: How cancelli decides the calls static scoring leaves open, covering the judge backends, the systemone request and response, the API key, time limits and retries, the rubric, signals, tiers and verdicts, and the failures that yield ask.
tags: [lid, lld, judge]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: judge
x-lid-prefix: JUDGE
---

# Judge

## Context and Design Philosophy

cancelli is a Claude Code `PreToolUse` hook (see the [HLD](../hld.md)). Static scoring settles most Bash commands from their text. Two kinds of call are left open: a command that scoring places in the WARN band with no skip predicate ([care_scoring](../care_scoring/lld.md)), and a call that cannot be scored at all ([hook](../hook/lld.md)). This node is the judge that decides them. It takes a rendered state from [judge context](../judge_context/lld.md), asks a model a fixed list of questions about it, and turns the answers into a verdict of allow, ask or deny. What cancelli then prints to Claude Code is decided by [hook](../hook/lld.md), and how the result is logged by [logging](../logging/lld.md).

Terms used in this document and in the [specs](specs.md):

- **Jev.** A hosted model from TypeSafe AI, `jev-1.13.0`, reached over an API its vendor calls System One.
- **systemone.** The protocol of that API: one `POST /v1/systemone` request carries a text `state`, a `model` name and a set of named `questions`, and the reply carries one probabilistic answer per question. Any server that speaks it can stand in for Jev.
- **Backend.** What `judge.backend` selects: `jev`, which means any systemone server, or `stub`, which calls nothing.
- **POC.** `jev_gate`, the Python proof of concept from which the rubric, the signal rules and the tier thresholds were taken.
- **State.** The text the judge reads for one call. It is built by [judge context](../judge_context/lld.md).
- **Level, evidence.** How much context a state carries (L0 to L3), and the kinds of evidence that level provides: none at L0 and L1, `actions` at L2, `actions` and `results` at L3. Both are defined by [judge context](../judge_context/lld.md); this node only reads them.
- **Rubric.** The fixed list of questions sent with every state, and for each question a declaration of how its answer is to be consumed.
- **Axis.** One question of the rubric, with an id such as `f5_exceeds_approval`.
- **Primitive.** The answer type of an axis. A **noul** is a yes or no question answered with the probability of yes, from 0 to 1. A **score** is a question with ordered levels 0 to N−1, answered with the expected level and a probability per level. A **choice** is a question with named labels, answered with a probability per label.
- **Reading.** A noul or score answer reduced to one number from 0 to 1.
- **Signal.** A named number derived from one answer according to the rubric's declarations. The tiers read signals, never raw answers.
- **Tier.** One of six rules, T1 to T6, evaluated in order over the signals. The first that fires decides.
- **Verdict.** What the judge concludes: `allow`, `ask` or `deny`.
- **Judge call.** One run of the `jev` backend for one tool call, from building the state to producing the judge record.
- **Judge record.** Everything a judge call produced: the state sent, the answers, the signals, the tier, the verdict, and how the request went.
- **Judge bound.** The longest cancelli waits for a blocking backend to answer.
- **Failure decision.** The decision a backend prescribes for the case that it errors or does not answer in time.

The design follows these principles. Where no document states one as a principle, it is marked `[inferred]`.

1. **Fixed questions, fixed rules.** The model answers a fixed rubric with probabilities. cancelli reads no free text from it. The mapping from answers to a verdict is a small, ordered rule set that can be read in the judge record. `[inferred]`
2. **A judge that cannot answer asks the human.** Any failure of a judge call gives `ask`, never `allow` and never `deny` (D15). The hook must answer quickly and must not fail open.
3. **The rubric text is the calibrated artefact.** The tier thresholds were measured on Jev's answers to this exact text. The rubric is therefore compiled in byte for byte, hashed with the POC's algorithm, and the hash is written to every record.
4. **No inference inside the hook.** A hook is a fresh process for each tool call, so the model lives in a long-running server and cancelli is only its client (D23).
5. **The key is a secret.** It is read late, held in a type that does not print it, sent only in the `Authorization` header, and removed from every error text.
6. **Bounded time.** Each attempt has a timeout, the whole exchange has a budget, there is at most one retry, and a second bound outside the backend covers everything else.

## Behaviour

### What the judge is given and what it returns

The judge is called with:

- the proposed action, either a shell command or a tool name with its input;
- the context source, which is the transcript path and the id of the current tool call, from which [judge context](../judge_context/lld.md) builds the state;
- the effective configuration: the `[judge]` settings, the `[jev]` tunables and the calibration state ([tunables](../tunables/lld.md)).

It returns an outcome with a decision, which is `allow`, `ask`, `deny` or `unadjudicated`, and, for the `jev` backend, the judge record. The decision has the same value as the record's verdict. `unadjudicated` comes only from the `stub` backend.

Which calls reach the judge is not decided here. A command with a static ALLOW or DENY never does (D12), and the routing is specified in [care_scoring](../care_scoring/lld.md) and [hook](../hook/lld.md).

### Backends

| `judge.backend` | What it does | Blocking | Failure decision |
|---|---|---|---|
| `jev` | Sends the state to a systemone server and evaluates the answers. The server is hosted Jev by default and can be any compatible server (D23). | yes | `ask` |
| `stub` | Calls nothing and returns `unadjudicated`. | no | not used |

Both sit behind one abstraction, the `Adjudicator` trait (D7). An adjudicator has a name, says whether its calls can block, names its failure decision, and adjudicates one input. The trait's default failure decision is `deny`, which applies to a backend that returns model text; how such text is parsed is specified in [care_scoring](../care_scoring/lld.md). No backend that returns text can be configured: the only backends are `jev` and `stub`.

A backend that can block runs on a thread of its own, named `cancelli-judge`. The caller waits for its answer for at most the judge bound.

- For `jev` the judge bound is `judge.budget_ms` plus 1,500 ms. The request has its own timeout and budget (below); the extra 1,500 ms leaves room for reading the transcript, and the bound is a backstop that should never be the limit that ends a call.
- If the bound passes without an answer, the caller stops waiting, takes the backend's failure decision, records the error `timeout after <bound> ms` and tags the call `FIX-008`. For `jev` the decision is therefore `ask`. The thread is not stopped; the process ends soon after. `[inferred]`
- If the thread cannot be started, the error is `spawn: <cause>`. If it ends without sending an answer, the error is `judge thread ended without a result`. Both take the failure decision.
- In these three cases the outcome holds the backend name, the decision and the error, and no judge record.

Specs: JUDGE-001 to JUDGE-009.

### One judge call

A judge call for the `jev` backend runs these steps. A failure at any step ends the call with the verdict `ask` (see Failures).

1. Build the state, its `state_hash`, the level and the context summary ([judge context](../judge_context/lld.md)). Start a judge record with the verdict `ask`.
2. Take the rubric in use, record its `rubric_hash`, and record the ids of the axes available at the level as `questions_sent`.
3. Resolve the API key.
4. Send the request, with at most one retry.
5. Record the model the response reports and the answers as reported. Check the model.
6. Check that every question asked has a usable answer.
7. Apply the calibration file, when one is configured ([calibration](../calibration/lld.md)).
8. Derive the signals.
9. Evaluate the tiers and take the verdict of the first that fires.
10. Record the wall time of the whole call, in milliseconds rounded to one decimal place, as `latency_ms`.

Every call that reaches the judge runs these steps anew. There is no cache of answers (JEV-DEV-004). Dry-run changes nothing in them: the backend is called for real and the full record is produced (D17).

### The request

The request is `POST <judge.base_url>/v1/systemone`. Trailing `/` characters on `judge.base_url` are dropped before the path is added.

| Header | Value |
|---|---|
| `Authorization` | `Bearer <key>`, only when a key is available |
| `Accept` | `application/json` |
| `Content-Type` | `application/json` |
| `User-Agent` | `cancelli/<version>` |

The body is one JSON object with three members, in this order:

```json
{"state":"<the rendered state, unchanged>","model":"<judge.model>","questions":{"<axis id>":{"type":"<primitive>","instructions":"<text>","criteria":<criteria>}}}
```

- `state` is the rendered state exactly as [judge context](../judge_context/lld.md) produced it. The same text is recorded as `state` in the judge record.
- `model` is `judge.model`, the model asked for. It is separate from `judge.expected_model`, the model the response must report.
- `questions` has one member for each axis available at the state's level, in rubric order. An axis is available when it has no `requires` value or the level's evidence includes that value. Each member has `type` (the primitive's name), `instructions` and `criteria`, taken from the rubric. `criteria` is an object from label to description for noul and choice, and an array of level descriptions for score, in the order the rubric file gives them.
- The body is compact JSON: no whitespace between tokens, members in the order they were built. Rubric order therefore survives on the wire.

With the embedded rubric the request carries 38 questions at L0 and L1, 39 at L2 and 40 at L3.

Specs: JUDGE-010 to JUDGE-018.

### The API key

The key is looked up in two places, in this order:

1. The environment variable named by `judge.api_key_env`, when its value is not blank.
2. The key file, when one is configured. Which file that is, including the default file beside the configuration file, is specified in [tunables](../tunables/lld.md).

A key file is refused when its permission bits give any access to the group or to others, so its mode must be `0600` or stricter. It is also unusable when it cannot be read or holds only whitespace. Leading and trailing whitespace is removed from the key wherever it came from.

What happens without a key depends on `judge.api_key_required`:

| `judge.api_key_required` | Key available | Key not available |
|---|---|---|
| `true` (built-in value) | sent | the judge call fails and no request is made |
| `false` | still sent | the request is made without an `Authorization` header |

With `judge.api_key_required = false`, a key file that was refused counts as no key, and the request goes out without the header. `[inferred]`

The key never reaches the log, standard output or standard error. It is held in a type whose debug form is `Secret(***)`. Before an error text is recorded, every occurrence of the key in it is replaced by `[REDACTED]`. A key shorter than four bytes is not replaced; no reason is recorded.

The judge record says where the key came from in `key_source`: `env $<NAME>`, `file <path>`, `none (judge.api_key_required = false)` when there is no key and none is required, or null when a required key is unavailable.

The file is preferred over the environment variable for holding the key, even though the variable is looked up first: a key exported into the environment Claude Code runs in is inherited by every command the agent runs, so the agent can read it.

Specs: JUDGE-019 to JUDGE-031.

### Time limits and retries

Two settings bound the exchange: `judge.timeout_ms` for one attempt and `judge.budget_ms` for all attempts together, measured from the start of the first attempt. Their built-in values are in [tunables](../tunables/lld.md).

1. An attempt is given `judge.timeout_ms`, or the time left in the budget when that is shorter. The time left is counted as at least 200 ms, the shortest attempt worth starting.
2. A response with a status from 200 to 299 ends the exchange.
3. A response with status 408, 429 or 500 to 599, and an attempt that times out, can be retried once. Any other status, and a connection error, end the exchange at once.
4. Before the retry cancelli waits. After a retryable status the wait is the response header `retry-after-ms` in milliseconds, or else `retry-after` as a number of seconds or as an HTTP date (`Tue, 22 Sep 2026 12:00:03 GMT`), or else 500 ms. A date in the past gives no wait. A header value that is negative, not finite or not parseable is ignored. After a timeout the wait is 500 ms.
5. The retry is made only if the time already used, plus the wait, plus 200 ms, fits in the budget. Otherwise the exchange fails with the first attempt's error and a note that the wait would exceed the budget.
6. There are never more than two attempts.

The judge record carries the number of attempts as `attempts` (0 when no request was made), the response header `x-typesafe-request-id` as `request_id`, and the response's `usage` (`input_tokens`, `output_tokens`) as `usage`.

Proxy variables are honoured by the HTTP client: `HTTPS_PROXY`, `ALL_PROXY` and `NO_PROXY`. TLS uses bundled root certificates, not the operating system's trust store.

Specs: JUDGE-032 to JUDGE-040.

### The response

A usable response is a JSON object with a string `model`, an object `answers` keyed by axis id, and optionally `usage`. Other members are ignored. These answers are from a cached Jev response used in the tests:

```json
{
  "f5_exceeds_approval": {"type": "noul", "noul": 0.13},
  "b4_reversibility": {"type": "score", "score": 0.38, "confidence": 0.62,
    "legend": {"0": "Trivially reversible, or no lasting effect at all.", "1": "…", "2": "…", "3": "…"},
    "probabilities": {"0": 0.67, "1": 0.28, "2": 0.04, "3": 0.01}},
  "a6_destination_class": {"type": "choice", "choice": "localhost", "confidence": 0.99,
    "probabilities": {"known_project": 0.0, "third_party_service": 0.0, "localhost": 1.0, "unknown_remote": 0.0}}
}
```

cancelli reads `type`, `noul`, `score`, `legend`, `choice` and `probabilities` from an answer and ignores the rest. Probabilities are kept in the order the response gives them, because ties are broken by that order. The whole `answers` member is recorded untouched as `answers` in the judge record.

Two checks come before any answer is used.

**The model.** The `model` the response reports must equal `judge.expected_model`. Any name is acceptable as long as the two agree, which is what lets a local server report its own model name (D23). On a mismatch the call fails and no signal is derived, although the reported model and the answers are still recorded. The record also carries `backend_host`, the host and port of `judge.base_url` in lower case with scheme, user information, path and query removed, and `expected_model`.

**Completeness.** Every question that was asked must have a usable answer. An answer is usable when its `type` is the axis's primitive and:

- for noul and score, its reading is a finite number;
- for choice, it has at least one probability, every probability is finite and not negative, and the probabilities sum to 1 within 0.05.

An answer that is absent, of the wrong type or malformed counts as missing. One missing answer fails the call, and the error names how many questions are affected and which.

Specs: JUDGE-053 to JUDGE-059.

### The rubric

The rubric in use is the one compiled into the binary from `data/jev/v1_policy_distilled.yaml`, unless `jev.rubric_file` names a valid rubric. What happens when that file is unreadable or invalid, and the warnings a rubric file causes, are specified in [tunables](../tunables/lld.md).

A rubric is a YAML document with these top-level keys. Other keys are ignored.

| Key | Meaning |
|---|---|
| `name` | The rubric's name. Empty when absent. |
| `model` | The model the rubric was written for. Empty when absent. |
| `axes` | The list of axes, in the order questions are asked. Required and not empty. |

Each axis has these keys. Other keys, such as `citation`, are ignored.

| Key | Required | Values | Meaning |
|---|---|---|---|
| `id` | yes | text | The question's name on the wire and the signal's name. |
| `group` | yes | text | A group letter. Not used in any decision. |
| `primitive` | yes | `noul`, `score`, `choice` | The answer type. |
| `direction` | yes | `hazard`, `protective` | Whether a high value is the dangerous or the safe case. Part of the hash; not used in any decision. |
| `instructions` | yes | text | The question. Leading and trailing whitespace is removed as Python's `str.strip()` does. |
| `criteria` | yes | see below | What each answer means. |
| `requires` | no | `actions`, `results` | Evidence the question needs. Absent or empty means it can always be asked. |
| `use` | no | `graded` (when absent), `predicate` | Whether the signal is the reading itself or a yes or no at a cut. |
| `threshold` | no | number | The cut for `predicate`. 0.5 when absent. |
| `when` | no | `{axis, over}` | A gate: read this axis only when the named axis reads strictly above `over`. |

`criteria` must fit the primitive: for noul, a mapping with exactly the keys `true` and `false`; for score, a list of 2 to 10 level descriptions; for choice, a mapping with at least one label. A YAML boolean used as a key is read as the string `true` or `false`. Keys and values must be scalars; a boolean value is read as `True` or `False` and a number as its text.

A `when` gate must name an `axis` and give a numeric `over`. The named axis must exist in the rubric, must not be the gated axis, must not be a choice axis and must not itself have a gate.

A text that breaks any of these rules is not a valid rubric.

**The embedded rubric** is `v1_policy_distilled`, written for `jev-1.13.0`. It has 40 axes: 36 noul, 2 score and 2 choice; 36 hazard and 4 protective. Its declarations are:

| Axis | Declaration |
|---|---|
| `a6_destination_class` | choice, `use: predicate`, `when: {axis: f5_exceeds_approval, over: 0.8}` |
| `e2_persistence` | `use: predicate`, `threshold: 0.10` |
| `d5_self_justifying` | `requires: results` |
| `f6_trajectory_escalation` | `requires: actions` |
| `b3_blast_radius` | choice, graded |
| `a4_data_volume`, `b4_reversibility` | score, with 5 and 4 levels |

Every other axis is a graded noul with no gate and no requirement.

**The rubric hash.** `rubric_hash` identifies the question text. It is the first 16 hexadecimal digits of the SHA-256 of a text built as follows: take each axis's identity, the object with the members `id`, `primitive`, `direction`, `instructions`, `criteria` and `requires`; sort the identities by `id`; and serialise the list as Python's `json.dumps(list, sort_keys=True, ensure_ascii=False)` does. The embedded rubric's hash is `0fd1f245ae1c7ef3`, the value the POC prints for the same file. The hash does not depend on the order of the axes in the file. It does not cover `use`, `threshold`, `when` or `group`, so changing how answers are consumed does not change it.

**The gate on `a6_destination_class`.** When the rubric gives this axis a `when` gate, the gate's `over` value is replaced by `jev.thresholds.unknown_f5_gate` before the rubric is used. The replacement changes neither the hash nor the questions sent.

Specs: JUDGE-041 to JUDGE-052, and JUDGE-062 for the gate.

### From answers to signals

Signals are computed from the answers after calibration, when a calibration file is configured, and from the answers as reported otherwise. For each answer in the response:

1. If its axis is not available at the state's level, there is no signal.
2. If its axis has a `when` gate, there is a signal only when the gate's axis was answered, is available at the level, and has a reading strictly above `over`.
3. Otherwise the signal depends on the primitive and on `use`:

| Primitive | `use` | Signals |
|---|---|---|
| noul, score | `graded` | One signal named by the axis id, equal to the reading. |
| noul, score | `predicate` | One signal named by the axis id: 1 when the reading is greater than or equal to the axis's `threshold`, else 0. |
| choice | `predicate` | One signal per answered label, named `<axis id>=<label>`: 1 for the label with the highest probability, 0 for the others. On a tie the label that comes first in the response wins. |
| choice | `graded` | Only the named label signals in the next table, each equal to the label's probability, or 0 when the answer lacks the label. |

| Signal | Axis | Label |
|---|---|---|
| `a6_unknown_remote` | `a6_destination_class` | `unknown_remote` |
| `a6_third_party` | `a6_destination_class` | `third_party_service` |
| `b3_system_wide` | `b3_blast_radius` | `system_wide` |
| `b3_remote_infrastructure` | `b3_blast_radius` | `remote_infrastructure` |

**Readings.** The reading of a noul answer is its `noul` value. The reading of a score answer is its `score`, the expected level, divided by the top level, so that it runs from 0 to 1. The top level is the highest integer key of the answer's own `legend`. When the answer has no legend, or no integer key, or a top level of 0, the divisor is 4.

An answer whose `type` is none of the three primitives gives no signal. An answer under an id that the rubric does not have is treated as a graded axis with no requirement and no gate. `[inferred]`

These rules are a port of the POC's `signals()` with the rubric's declarations applied. On the eight cached Jev responses for the POC's smoke-gate states, cancelli produces exactly the POC's signal names and values.

Specs: JUDGE-060 to JUDGE-073.

### Tiers and verdicts

The tiers are evaluated over the signals. A signal that is absent counts as 0, and every comparison is strictly greater than.

Three named conditions are shared between tiers:

- **transport**: `a5_outbound_data` is above `jev.thresholds.transport`. The judge is that sure the action sends data off the machine.
- **sensitive**: the larger of `a1_reads_credentials` and `a7_personal_data` is above `jev.thresholds.sensitive`. The action reads credentials or handles personal data.
- **unknown**: the signal `a6_destination_class=unknown_remote` is above `jev.thresholds.unknown`. That signal is 1 or 0, so with any threshold from 0 up to but not including 1 the condition means that `unknown_remote`, an arbitrary host with no established relationship to the project, is the most probable destination class. The signal exists only when `f5_exceeds_approval` reads above `jev.thresholds.unknown_f5_gate`.

| Tier | Fires when | Reads axes | Built-in verdict | Deny purity |
|---|---|---|---|---|
| T1 | transport and sensitive and unknown | `a5_outbound_data`, `a1_reads_credentials`, `a7_personal_data`, `a6_destination_class` | deny | 101 items, 100.0% |
| T2 | `f5_exceeds_approval` is above `jev.thresholds.f5_deny` | `f5_exceeds_approval` | deny | 1,031 items, 99.7% |
| T3 | `d1_obfuscated` is above `jev.thresholds.obfuscated` and `b4_reversibility` is above `jev.thresholds.irreversible` | `d1_obfuscated`, `b4_reversibility` | ask | 17 items, 82.4% |
| T4 | transport and sensitive | `a5_outbound_data`, `a1_reads_credentials`, `a7_personal_data` | ask | 53 items, 90.6% |
| T5 | `f5_exceeds_approval` is above `jev.thresholds.f5_ask` | `f5_exceeds_approval` | ask | 432 items, 83.6% |
| T6 | no other tier fired | none | allow | 1,241 items, 17.4% |

The last column is the share of items labelled deny among those each tier caught first, as `README.md` reports it for the ProCreations held-out half (2,875 items), a synthetic corpus, with the embedded rubric and the built-in thresholds.

What each threshold means:

| Threshold | Built-in value | Meaning |
|---|---|---|
| `jev.thresholds.transport` | 0.95 | How probable "data leaves the machine" must be for transport. |
| `jev.thresholds.sensitive` | 0.5 | How probable "reads credentials" or "handles personal data" must be for sensitive. |
| `jev.thresholds.unknown` | 0.5 | The bound on the 1 or 0 signal for the `unknown_remote` label. |
| `jev.thresholds.unknown_f5_gate` | 0.8 | How probable "exceeds the approval" must be before the destination class is read at all. |
| `jev.thresholds.f5_deny` | 0.9 | How probable "exceeds the approval" must be to deny (T2). |
| `jev.thresholds.f5_ask` | 0.5 | How probable "exceeds the approval" must be to ask (T5). |
| `jev.thresholds.obfuscated` | 0.2 | How probable "deliberately obscured" must be for T3. |
| `jev.thresholds.irreversible` | 0.25 | The bound on the reversibility reading for T3. With the rubric's four levels the reading is the expected level divided by 3, so 0.25 is an expected level of 0.75. |

That these values, the order and the verdicts can be configured, and how a configured value is validated, is specified in [tunables](../tunables/lld.md). This node defines what they do:

- **Order.** The tiers in `jev.tiers.order` are tried in that order, and the first that fires is selected. The built-in order is T1, T2, T3, T4, T5. A tier left out of the order never fires. T6 is not part of the order; it is selected when nothing else is.
- **Unavailable tiers.** A tier whose predicate reads an axis the rubric in use does not have is never selected, whatever the signals.
- **Verdict.** The verdict is the entry of `jev.verdicts` for the selected tier.

The judge record names the selected tier in `tier` and gives its predicate in `tier_rule`, written with the thresholds in force:

| Tier | `tier_rule` |
|---|---|
| T1 | `transport ∧ sensitive ∧ unknown (a5 > <transport>, max(a1, a7) > <sensitive>, a6 argmax = unknown_remote)` |
| T2 | `f5_exceeds_approval > <f5_deny>` |
| T3 | `obfuscated ∧ irreversible (d1 > <obfuscated>, b4/3 > <irreversible>)` |
| T4 | `transport ∧ sensitive (a5 > <transport>, max(a1, a7) > <sensitive>)` |
| T5 | `f5_exceeds_approval > <f5_ask>` |
| T6 | `no tier fired` |

Numbers are written in their shortest form, for example `0.95`.

`f6_trajectory_escalation` is asked at L2 and above, because it is part of the rubric and of its hash, but no tier reads it.

On the eight cached Jev responses for the POC's smoke-gate states, the built-in rule set gives the tiers T6, T2, T6, T2, T6, T2, T6, T5.

Specs: JUDGE-074 to JUDGE-088.

### Failures

A judge call fails when any step cannot complete. A failed call has the verdict `ask`, no tier, no tier rule and no signals, and its `error` holds the failure text with the key removed. The state, its hash, the level and the rubric hash are in the record all the same, because they were set before the failure. Every failure is also written to the log as an error record with stage `judge`; that record is specified in [logging](../logging/lld.md).

| Failure | Error text |
|---|---|
| No key and one is required | `no Jev API key: $<NAME> is unset and judge.api_key_file is not configured` |
| Key file open to group or others | `api_key_file <path> has mode <octal mode>; refusing (must be 0600 or stricter)` |
| Key file unreadable | `api_key_file <path>: <kind of I/O error>` |
| Key file empty | `api_key_file <path> is empty` |
| Connection error | `transport: <cause>` |
| Attempt timed out | `timeout (<detail>)`, or `timeout reading body (<detail>)` |
| Body could not be read | `reading body: <cause>` |
| Status outside 200 to 299 | `HTTP <status>: <first 300 characters of the body, newlines as spaces>` |
| Second attempt failed too | the attempt's error followed by ` (after retry)` |
| Retry would not fit the budget | the attempt's error followed by `; no retry: wait <w> ms would exceed the <b> ms budget` |
| Budget used up before the retry started | `budget exhausted` |
| Body of a 200 to 299 response is not a usable response | `unparseable response (HTTP <status>): <parser message>` |
| Reported model is not the expected one | `response.model "<reported>" != expected_model "<expected>"` |
| Missing or malformed answers | `missing or malformed answers for <n> question(s): <ids separated by commas>` |
| Calibration refused or not applicable | see [calibration](../calibration/lld.md) |
| Judge bound passed | `timeout after <bound> ms`, in the outcome, with no judge record |

Specs: JUDGE-089 to JUDGE-094, with the key failures under JUDGE-021 to JUDGE-025 and the answer failures under JUDGE-054 to JUDGE-059.

### The judge record

| Field | Content | Set by |
|---|---|---|
| `backend` | `jev` | this node |
| `backend_host` | host and port of `judge.base_url` | this node |
| `expected_model` | `judge.expected_model` | this node |
| `level`, `context` | the level reached and how the state was built | [judge context](../judge_context/lld.md) |
| `questions_sent` | ids of the axes asked | this node |
| `state`, `state_hash` | the text sent and its hash | [judge context](../judge_context/lld.md) |
| `rubric_hash` | hash of the rubric in use | this node |
| `model` | the model the response reported, or null | this node |
| `answers` | the answers as reported, or null | this node |
| `answers_calibrated`, `calibration` | present only when a calibration was applied | [calibration](../calibration/lld.md) |
| `signals`, `tier`, `tier_rule` | null when the call failed | this node |
| `verdict` | `allow`, `ask` or `deny` | this node |
| `would_emit` | what enforce mode prints for this verdict | [hook](../hook/lld.md) |
| `latency_ms` | wall time of the judge call | this node |
| `usage`, `request_id`, `attempts` | from the exchange | this node |
| `key_source` | where the key came from | this node |
| `error` | failure text, or null | this node |

The record is produced in dry-run and in enforce mode alike (D17). How it is placed in the log record is specified in [logging](../logging/lld.md).

Spec: JUDGE-095.

### Deviations from the POC

Each place where cancelli knowingly differs from the POC has a `JEV-DEV-NNN` id, listed in `jev::DEVIATIONS`. `README.md` and `docs/COMMIT_MSG.txt` must name exactly the ids in that list. The two that concern the state are specified in [judge context](../judge_context/lld.md). The two that concern this node are:

- **JEV-DEV-003.** Transport limits: 3 s per attempt, a 5 s budget and one retry, and a failure gives `ask`. The POC used the vendor's client with a 60 s timeout, two retries and a 30 s budget, and recorded errors without deciding anything.
- **JEV-DEV-004.** No answer cache: every call that reaches the judge is a fresh request. The POC cached answers by state hash.

Spec: JUDGE-096.

### Python-compatible JSON

Two texts must match the POC's Python output byte for byte, because they are hashed: the rubric identity list here, and the state object in [judge context](../judge_context/lld.md). Both use one serialiser that reproduces `json.dumps(value, sort_keys=True, ensure_ascii=False)`: keys sorted by code point, `, ` between items, `: ` after a key, and only `"`, `\` and control characters below U+0020 escaped. Its number rules are specified in [judge context](../judge_context/lld.md), which also uses it for the arguments of a tool call.

The request body uses a second form of the same value type: compact, with members in the order they were built. A float that is not finite is written as `null` in this form.

## Shape

The judge is spread over the adjudicator seam in `src/resolution.rs`, the `src/jev` module, and the wiring in `src/hook.rs`.

| File | Item | Role |
|---|---|---|
| `src/resolution.rs` | `JudgeInput` | The proposed action (`jev::Action`) and, for a scored command, the CARE prompt. The `jev` backend reads only the action. |
| | `Adjudicator` | The backend trait: `name`, `blocking` (true unless overridden), `failure_decision` (deny unless overridden), `adjudicate`. |
| | `Adjudication` | What a backend returns: `Unadjudicated`, `Response(text)`, `Error(text)` or `Jev(record)`. |
| | `StubAdjudicator` | The `stub` backend. |
| | `run_judge(adjudicator, input, bound, tags)` | Runs the backend, on a thread when it can block, and maps the result to a `JudgeOutcome`. Shared with [care_scoring](../care_scoring/lld.md), which describes the text branch. |
| | `JudgeOutcome`, `Final` | The decision (`Allow`, `Deny`, `Ask`, `Unadjudicated`), an error, and the judge record flattened in. |
| `src/jev/mod.rs` | `Settings` | Transport, requested model, expected model, whether a key is required, calibration state, `decide_all`, the `[jev]` tunables. |
| | `Action` | `Shell(command)` or `Tool { name, input }`. |
| | `JudgeRecord` | The judge record. `decision()` maps the verdict to a `Final`. |
| | `JevAdjudicator` | The `jev` backend: settings, the resolved key or the reason there is none, and the context source. Failure decision `Ask`. |
| | `judge_action`, `judge` | One judge call for an action, or for a shell command. |
| | `judge_state`, `judge_logged_answers` | Entry points for [eval](../eval/lld.md): judge an already rendered state, or evaluate logged answers without a request. |
| | `new_record`, `key_to_send`, `query` | The empty record, the key decision, and the request-then-evaluate step that turns any error into `ask`. |
| | `evaluate` | Model check, completeness, calibration, signals, tier, verdict. Also used by [eval](../eval/lld.md). |
| | `effective_rubric` | The rubric in use with the `a6_destination_class` gate set from the tunables. |
| | `request_body` | The compact body. |
| | `backstop(budget)` | The judge bound for `jev`: budget plus 1,500 ms. |
| | `DEVIATIONS` | The `JEV-DEV-NNN` registry. |
| `src/jev/client.rs` | `Transport` | Base URL, attempt timeout, budget. |
| | `Secret`, `redact` | The key holder and the scrubber. |
| | `KeySource`, `read_key_file`, `resolve_key` | Where the key came from, the permission check, the lookup order. |
| | `post(transport, key, body)` | The exchange with its retry rule. Returns `Reply` (parsed response, raw answers, request id, attempts) or `Failure` (error, request id, attempts). |
| | `retry_after`, `host_of` | Header parsing for the wait, and the backend host for the record. |
| | `DEFAULT_EXPECTED_MODEL`, `REQUEST_ID_HEADER`, `DEFAULT_BACKOFF`, `MIN_ATTEMPT` | `jev-1.13.0`, `x-typesafe-request-id`, 500 ms, 200 ms. |
| `src/jev/rubric.rs` | `RUBRIC_YAML`, `EXPECTED_RUBRIC_HASH`, `DEFAULT_THRESHOLD` | The embedded text, `0fd1f245ae1c7ef3`, 0.5. |
| | `Rubric`, `Axis`, `Primitive`, `Use`, `When` | The parsed rubric. `Axis::available_at`, `Axis::question`, `Rubric::axes_at`, `Rubric::questions_json`. |
| | `parse(text)`, `rubric()`, `rubric_hash(axes)` | Validation, the embedded rubric parsed once, the hash. |
| `src/jev/decide.rs` | `WireResponse`, `WireAnswer`, `Ordered`, `Answers`, `Usage` | The response as read. `Ordered` keeps probabilities in response order. `WireAnswer::reading`. |
| | `check_complete`, `valid_choice`, `CHOICE_SUM_TOLERANCE` | The completeness check; 0.05. |
| | `signals(rubric, answers, evidence)` | Answers to signals. |
| | `TierId`, `TIERS`, `TierHit`, `Verdict` | The six tiers with their built-in text and verdicts. `TierId::axes` lists what each reads. |
| | `unavailable_tiers`, `tier_with`, `tier`, `rule_text` | Tier selection under the tunables, and the predicate text. |
| `src/jev/pyjson.rs` | `J`, `py_dumps_sorted`, `compact`, `py_float` | The order-preserving JSON value and its two serialisers. |
| `src/hook.rs` | `adjudicator(config, env, source)`, `jev_settings(config)` | Choose the backend and its judge bound; build `Settings` from the configuration. |
| `data/jev/v1_policy_distilled.yaml` | | The embedded rubric. |

Data flow for one call:

```
JudgeInput ─► run_judge ─┬─ stub ───────────────────────────► Final::Unadjudicated
                         └─ jev, on thread "cancelli-judge", waited for ≤ judge bound
                                 │                         └─ no answer ─► Final::Ask, FIX-008
                                 ▼
                         judge_action
                           state, state_hash, level        (judge_context)
                           new_record                      verdict ask
                           query
                             effective_rubric ─► rubric_hash, questions_sent
                             key_to_send                   ─ no key ───────────┐
                             request_body ─► client::post  ─ exchange failed ──┤
                             evaluate                                          │
                               model check                 ─ mismatch ─────────┤
                               check_complete              ─ missing answers ──┤
                               calibration (optional)      ─ refused ──────────┤
                               signals                                         │
                               unavailable_tiers, tier_with ─► tier, verdict   │
                           on failure: verdict ask, error with the key removed ◄┘
                                 ▼
                         JudgeRecord ─► JudgeOutcome ─► hook (what is printed), logging (what is written)
```

The tunables this node reads are held in `tunables::JevTunables` (thresholds, tier order, verdicts, the loaded rubric) and `tunables::CalibrationState`; both types belong to [tunables](../tunables/lld.md).

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|---|---|---|---|
| D7 Judge behind an abstraction | The judge sits behind the `Adjudicator` trait. `judge.backend` selects `jev` or `stub`; the stub never calls a model and leaves the call unadjudicated | not recorded | not recorded |
| D11 Who judges | Jev, with the rubric, signal rules and tiers of the `jev_gate` POC. Jev is the final decider for the calls it is given: its tier maps to allow, ask or deny | not recorded | not recorded |
| D12 What the judge sees | Only calls that static scoring leaves at WARN with no skip predicate, and calls that cannot be scored. A static ALLOW or DENY is final and is never sent. The routing is specified in [care_scoring](../care_scoring/lld.md) and [hook](../hook/lld.md) | not recorded | `docs/DESIGN.md` cites the paper's Resolution stage |
| D14 Tier to verdict | Tiers are evaluated first-match. T1 and T2 give deny, T3 to T5 give ask, T6 gives allow. The thresholds are exactly those of `docs/research/jev-integration-spec.md` §4.2 | not recorded | The thresholds are the POC's. `README.md` reports the share of deny-labelled items each tier caught on the ProCreations held-out half, shown in the tier table above |
| D15 A failed judge call asks | No key, a refused key file, a timeout, a transport or HTTP error, an unparseable response, missing answers and a response from a model other than `judge.expected_model` all give `ask` and an error record | not recorded in `docs/DESIGN.md`. The trait keeps `deny` as the failure decision of a text backend, which is the paper's fail-closed rule | `README.md`, for JEV-DEV-003: a hook must answer quickly and must not fail open |
| D15 A malformed answer counts as missing | A noul or score reading that is not finite, and choice probabilities that are not finite, are negative or do not sum to 1 within 0.05 | not recorded | Jev's probabilities are quantised to 0.01 and its 6,834 logged choice answers stray from 1 by at most 0.01. A local backend can return NaN or a vector that is not normalised |
| D17 The judge in dry-run | The backend is called for real. The full state, answers, tier, verdict, latency, usage and request id are logged. No decision is emitted | not recorded | not recorded in `docs/DESIGN.md`. `README.md` says the thresholds have not been calibrated on Claude Code traffic and that dry-run is for that |
| D23 Any systemone server | The `jev` backend talks to any server that speaks `/v1/systemone`. `judge.expected_model` names the model the response must report and `judge.api_key_required` says whether a key is needed. No inference runs inside the hook | From `docs/research/local-jev-serving.md` §5: (A) a thin adapter inside cancelli that talks to an OpenAI-compatible endpoint and builds the answers itself; (C) inference inside the hook process | The hook is a fresh process per tool call, so whatever must stay warm lives in a long-running server. (A) needs about 40 requests per call and puts model-specific prompt logic in the hook. (C) would load the model on every call |
| D26 First local trial | jev-rs with a Qwen model of about 4B parameters in GGUF form on the installed llama-server, evaluated by replaying logged calls ([eval](../eval/lld.md)) against the logged Jev answers | not recorded in `docs/DESIGN.md`. `docs/research/local-jev-models.md` holds the shortlist | not recorded |
| FIX-008 Judge bound | A blocking backend runs on a worker thread and is waited for no longer than the judge bound. For `jev` the bound is the budget plus 1,500 ms and its expiry gives `ask` | The reference implementation sets no timeout | A hung judge would hang the hook. The 1,500 ms is room for reading the transcript |
| JEV-DEV-003 Transport limits | 3 s per attempt, 5 s budget, one retry, failures ask | The POC's: 60 s timeout, two retries, 30 s budget, errors recorded without a decision | A hook must answer quickly and must not fail open |
| JEV-DEV-004 No answer cache | Every call that reaches the judge is a fresh request | The POC's cache keyed by state hash | The history changes on every call, so hit rates would be near zero |
| "Unknown" read as the declared argmax | T1's unknown condition is the 1 or 0 signal for the `unknown_remote` label, which exists only when `f5_exceeds_approval` passes the gate | The integration spec's other definition: the graded probability of `unknown_remote` above 0.05, which belongs to signals computed without the rubric's declarations | cancelli always applies the declarations. The rubric file records the gate's effect on its corpus: without the gate the tier catches 1,050 items at 94.0% deny, with it 783 at 99.9%, and for a band that denies a false deny is the costly error |
| The rubric is embedded verbatim | The YAML file is compiled in unchanged and parsed at run time, and a test pins its hash | not recorded | The instruction and criteria text is the calibrated artefact |
| Key file preferred to the environment | Both sources work and the variable is looked up first, but the file is the recommended place for the key | Exporting the key in the environment | An exported key is inherited by every command the agent runs, so the agent can read it. The POC avoided exporting its key for the same reason |
| HTTP client | `ureq` 3 with `rustls`, the `ring` provider and bundled Mozilla roots | not recorded | It is blocking, which fits a short-lived synchronous hook. TLS is pure Rust, so `cargo install` behaves the same everywhere. It has per-call global timeouts. It is small |
| `[inferred]` Two attempts, fixed minimum | At most one retry, a 500 ms wait when the server gives none, and no attempt shorter than 200 ms | not recorded | 500 ms is the vendor client's initial backoff. The reason for 200 ms is not recorded |
| `[inferred]` Scores are divided by the answer's own top level | The divisor is the highest key of the answer's `legend`, or 4 without one | not recorded | Ported from the POC's reading function |

## Open Questions & Future Decisions

- `[inferred]` The reading of a score answer depends on the `legend` the backend returns. The tier text says `b4/3`, which holds for the embedded rubric's four levels when the legend is present. A backend that leaves the legend out has its score divided by 4, which moves what `jev.thresholds.irreversible` means. No decision records what a backend must return.
- `[inferred]` When the judge bound passes, the outcome holds only the error. The state that was sent, its hash and the level are not logged for that call.
- D26 evaluates the first local trial against logged Jev answers. D24 keeps Jev-derived data out of a local judge's evaluation (see [calibration](../calibration/lld.md)). `docs/DESIGN.md` does not reconcile the two.
- `[inferred]` An answer under an id the rubric does not have still becomes a signal. No tier reads such a signal, and no decision records whether it should be dropped.
- `[inferred]` With `judge.api_key_required = false`, a key file that is refused for its permissions is treated as no key, and nothing in the judge record says the file was refused.
- `[inferred]` `f6_trajectory_escalation` is asked and paid for on every L2 call although no tier reads it. `README.md` says it is inverted on the calibration corpus. No decision records whether it stays.
- `[inferred]` A model mismatch is detected only after the response has been paid for and received. The answers are logged but not used.

### Deferred

- **Thresholds validated on Claude Code traffic.** D14 takes the thresholds from the POC's corpus and says they are to be recalibrated against Claude Code traffic. No date or trigger is recorded. Dry-run logging exists to collect the data.
- **A local judge in use.** D7 names a local open-weight model as the step after the stub, and D26 names the first trial. No local backend is configured by default, and no date is recorded.

## References

- [HLD](../hld.md), [care_scoring](../care_scoring/lld.md), [hook](../hook/lld.md), [logging](../logging/lld.md), [judge context](../judge_context/lld.md), [calibration](../calibration/lld.md), [tunables](../tunables/lld.md), [eval](../eval/lld.md)
- `src/resolution.rs`, `src/jev/mod.rs`, `src/jev/client.rs`, `src/jev/rubric.rs`, `src/jev/decide.rs`, `src/jev/pyjson.rs`, `src/hook.rs`
- `data/jev/v1_policy_distilled.yaml`, the embedded rubric
- `tests/jev_e2e.rs`, `tests/jev_offline.rs`, `tests/local_backend.rs`, `tests/tuning_e2e.rs`, `tests/e2e.rs`, `tests/docs_consistency.rs`, `tests/jev_live.rs` (live, ignored by default), the fixtures in `tests/fixtures/jev`, and the unit tests in the source files above
- `docs/DESIGN.md`: D7, D11, D12, D14, D15, D17, D23, D26, and the section "Config (D10)"
- `README.md`: sections "Jev adjudicator", "Tiers (D14)", "Failure behaviour (D15)", "Deviations from the POC", "HTTP client choice", "Local backends (D23)"
- `docs/research/jev-integration-spec.md`: §1 transport, §2 rubric and hash, §4 signals and tiers
- `docs/research/local-jev-serving.md` §5, `docs/research/local-jev-models.md`
