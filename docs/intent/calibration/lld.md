---
type: Low-Level Design
title: Calibration
description: How an optional per-axis calibration file maps another backend's answers onto the scale the tier thresholds assume, covering the file format, its pinning to rubric and model, what a refused file does, how answers are transformed, the calibrate command, and the rule on reference data.
tags: [lid, lld, calibration]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: calibration
x-lid-prefix: CAL
---

# Calibration

## Context and Design Philosophy

The [judge](../judge/lld.md) asks a model a fixed rubric of questions, receives one probabilistic answer per question, turns the answers into signals and compares the signals with the tier thresholds. Those thresholds were measured on the answers of one model, `jev-1.13.0`. The judge can also talk to any other server that speaks the same protocol (D23). Such a model's probabilities are on its own scale: a 0.9 from it need not mean what a 0.9 from Jev means, so the same threshold would cut at a different place.

Calibration is the optional step that corrects for this. A calibration file holds, for each axis it covers, a small mapping fitted for one model. cancelli applies the mapping to that model's answers after they arrive and before the signals are read, so that the thresholds keep their meaning. No calibration file is configured by default, and with none the answers are used as reported.

This node owns the file, the rules that tie it to a rubric and a model, what happens when it cannot be used, the transformation of the answers, and the `cancelli calibrate` command that fits a file. It does not own the configuration key that names the file ([tunables](../tunables/lld.md)), the judge call the transformation is one step of ([judge](../judge/lld.md)), or the replay of logged answers under another calibration ([eval](../eval/lld.md)).

Terms used in this document and in the [specs](specs.md). Answer, axis, primitive (noul, score, choice), reading, signal, tier, rubric, rubric in use, rubric hash, backend, judge call and judge record are defined in [judge](../judge/lld.md).

- **Calibration file.** The JSON file named by `judge.calibration_file`.
- **Entry.** What the file holds for one axis: a method and its parameters.
- **Pin.** The rubric hash and the model name written in the file. The file is valid only for answers to that rubric from that model.
- **Refused.** A configured file is refused when cancelli will not use it: it cannot be read, it is not a valid calibration file, or its pin does not match.
- **Loaded.** A configured file that passed every check.
- **Platt scaling.** A mapping of one probability with two parameters, `a` and `b`. The probability is turned into log-odds, the log-odds are multiplied by `a` and shifted by `b`, and the result is turned back into a probability.
- **Temperature scaling.** A mapping of a probability vector with one parameter, `t`. Each probability is raised to the power `1/t` and the vector is normalised to sum to 1 again. A `t` below 1 sharpens the vector towards its largest entry, a `t` above 1 flattens it, and `t = 1` changes nothing.
- **Target.** In fitting, the backend whose answers are to be calibrated, and those answers.
- **Reference.** In fitting, the answers the target's answers are to be mapped onto.
- **Pair.** The reference's and the target's answers to the same state.
- **Item.** One usable reference line of the command's input: a pair, or reference answers with a state for which the target's answers are still to be fetched.
- **Fitting set, held-out set.** The two parts the items are split into. Parameters are fitted on the first and measured on the second.
- **Soft target.** A probability used as the thing to match, in place of a 0 or 1 label.
- **Brier score.** The mean squared difference between predicted and reference probabilities. Lower is better.
- **ECE.** Expected calibration error: predicted probabilities are sorted into bins, and the gap between the mean prediction and the mean reference in each bin is averaged, weighted by bin size. Lower is better.
- **Run row.** One line of a run file written by the POC (`jev_gate`, in the `tte` project): a rendered state with Jev's answers to it.
- **Local judge.** A model served on the user's machine as a judge backend in place of hosted Jev.

The design follows these principles. Where no document states one as a principle, it is marked `[inferred]`.

1. **Never silently uncalibrated.** When a calibration file is configured and cannot be used, cancelli does not fall back to the answers as reported. The judge stops deciding and every call asks.
2. **A file belongs to one rubric and one model.** The parameters describe how one model answers one set of question texts. The file says which, and cancelli checks it.
3. **The parameters live with the model.** They are kept in a file of their own, not in the rubric and not in the configuration file.
4. **What the backend said stays on record.** The judge record keeps the answers as reported next to the calibrated ones. `[inferred]`
5. **Jev's output does not fit a local judge.** Answers that Jev reported, and data derived from them, are not used as the reference when a calibration is fitted for a local judge (D24).
6. **Fit on one part, measure on another.** The quality of a fit is reported only on items the fit did not see.

## Behaviour

### The calibration file

The file is one JSON object:

```json
{
  "format": "cancelli-calibration/1",
  "rubric_hash": "0fd1f245ae1c7ef3",
  "model": "qwen3-4b-q4",
  "fitted_at": "2026-09-22T12:00:00-04:00",
  "source": "cancelli 0.1.0 calibrate --reference procreations_v2.jsonl (800 pairs, holdout 0.25, seed 42)",
  "axes": {
    "f5_exceeds_approval": {"type": "noul", "method": "platt", "a": 1.31, "b": -0.42, "n": 600,
                            "metrics": {"n_train": 600, "n_test": 200, "brier_before": 0.061,
                                        "brier_after": 0.032, "ece_before": 0.118, "ece_after": 0.041}},
    "a6_destination_class": {"type": "choice", "method": "temperature", "t": 1.8, "n": 600},
    "b4_reversibility": {"type": "score", "method": "temperature", "t": 0.7, "n": 600}
  }
}
```

| Member | Required | Meaning |
|---|---|---|
| `format` | yes | The format tag. Must be `cancelli-calibration/1`. |
| `rubric_hash` | yes | The hash of the rubric whose answers the file was fitted on. Part of the pin. |
| `model` | yes | The model name the backend reports in its responses. Part of the pin. |
| `fitted_at` | yes | When the file was fitted, as text. cancelli copies it to the judge record and does not interpret it. |
| `source` | yes | What the file was fitted from, as text. Not interpreted. |
| `axes` | yes | An object from axis id to entry. It may cover any subset of the rubric's axes, including none. |

An entry has these members:

| Member | Required | Meaning |
|---|---|---|
| `type` | yes | The answer type the entry is for: `noul`, `choice` or `score`. Must be the primitive of the axis. |
| `method` | yes | `platt` or `temperature`. |
| `a`, `b` | with `platt` | The Platt parameters. |
| `t` | with `temperature` | The temperature. |
| `n` | yes | The number of pairs the entry was fitted on. Informational. |
| `metrics` | no | How the fit measured on held-out pairs: `n_train`, `n_test`, and the measures `brier_before`, `brier_after`, `ece_before`, `ece_after`, each of which may be null. Informational. |

The method is fixed by the primitive:

| Primitive of the axis | Method | Parameters must be |
|---|---|---|
| noul | `platt` | `a` and `b` finite |
| choice, score | `temperature` | `t` finite and greater than 0 |

`method` is a tag, so that further methods can be added to the format. A method cancelli does not know makes the file invalid.

### Loading and the pin

The file is read when the configuration is loaded, once per run of cancelli. Expanding `~` in the path, the diagnostics a refused file produces, how `cancelli config` shows the file, and how the file enters the configuration fingerprint are specified in [tunables](../tunables/lld.md).

The checks run in this order. The first that fails refuses the file, and its text is the reason.

| Check | Reason when it fails |
|---|---|
| The file can be read | `cannot read <path>: <cause>` |
| The text is JSON with every required member and only known methods | `invalid calibration JSON: <parser message>` |
| `format` is `cancelli-calibration/1` | `format "<value>" is not "cancelli-calibration/1"` |
| `rubric_hash` equals the hash of the rubric in use | `rubric_hash "<file's>" does not match the rubric in use "<hash>"` |
| `model` is not empty and not only whitespace | `model is empty` |
| Each entry, in order of axis id: the id is an axis of the rubric in use | `axis "<id>" is not in rubric <hash>` |
| The entry's `type` is that axis's primitive | `axis <id>: type "<type>" but the rubric asks "<primitive>"` |
| The method fits the primitive | `axis <id>: method <method> does not apply to <primitive> answers` |
| The parameters are in range | `axis <id>: platt a/b must be finite` or `axis <id>: temperature t must be finite and > 0` |
| `model` equals `judge.expected_model` | `it is pinned to model "<file's>" but judge.expected_model is "<expected>"` |

The pin has two parts.

- **The rubric.** The rubric hash covers the text of the questions and not how their answers are consumed ([judge](../judge/lld.md)). A file therefore stops being valid when a question's wording changes, and stays valid when a threshold, a tier or a `use` declaration changes.
- **The model.** `judge.expected_model` is the name every response must report before its answers are used ([judge](../judge/lld.md)). A file whose `model` equals it is a file for the model that is answering.

The pin is checked a second time against each response, immediately before the calibration is applied: the file's `rubric_hash` against the hash of the rubric the questions were taken from, and the file's `model` against the model the response reports. A mismatch fails the judge call with `calibration_file <path> is pinned to rubric_hash "<file's>", not "<hash>"; refusing calibration` or `calibration_file <path> is pinned to model "<file's>", but the backend reported "<reported>"; refusing calibration`. With the checks at load and the judge's own model check in place, this second check cannot fail in a hook call. `[inferred]`

A loaded file is identified by `sha`, the first 16 hexadecimal digits of the SHA-256 of the file's text. Two files with the same parameters and different whitespace have different identities.

Specs: CAL-001 to CAL-016 for the file and its checks, CAL-022 and CAL-023 for the check against each response.

### A refused file

While the configured file is refused, every judge call fails with the error `calibration_file <path> refused (<reason>); not using uncalibrated answers`. A failed judge call gives `ask` and an error record ([judge](../judge/lld.md)). No signal is derived, so the record's `signals`, `tier` and `tier_rule` are null.

The failure is raised at the point where the calibration would have been applied. The request has been sent by then, and the reported model and answers are in the judge record.

Specs: CAL-017, CAL-018.

### Applying a calibration

Within a judge call the calibration sits between two steps that [judge](../judge/lld.md) specifies. Before it, the response's model has been checked and every question asked has been found to have a usable answer; both checks read the answers as reported. After it, the signals are derived. With a loaded file the signals, and through them the tier and the verdict, come from the calibrated answers. With no file configured they come from the answers as reported.

For each entry of the file, in order of axis id, cancelli looks up the response's answer for that axis. If the response has none, for example because the axis was not asked at this level, the entry is passed over. Otherwise the answer is transformed.

**`platt`, for a noul answer with value `p`:**

```
p      := p limited to [1e-6, 1 − 1e-6]
logit  := ln(p / (1 − p))
p'     := σ(a · logit + b)          σ(x) = 1 / (1 + e^(−x))
```

The answer's `noul` becomes `p'`. With `a = 1` and `b = 0` the value is unchanged. With `a = 1` and `b = 5`, a reported 0.13 becomes about 0.957.

**`temperature`, for a choice or score answer with probabilities `p_1 … p_K`:**

```
q_k    := max(p_k, 1e-6) ^ (1 / t)
p'_k   := q_k / (q_1 + … + q_K)
```

The answer's probabilities become `p'`, with the labels in the order the backend reported them. That order matters, because the judge breaks ties by it.

- For a **score** answer, `score` becomes the sum over the levels of the level number times `p'`. Each label must be a number.
- For a **choice** answer, `choice` becomes the label with the highest `p'`, and the first such label in reported order when several are equal. A temperature does not change which label has the highest probability, so `choice` changes only when the backend reported a label that was not its own most probable one.

Everything else in the answer is left as reported.

An answer that cannot be transformed fails the judge call:

| Condition | Error |
|---|---|
| The answer's `type` is not the entry's `type` | `axis <id>: answer type "<answer's>" but the calibration is for "<entry's>"` |
| A noul answer has no `noul` value | `axis <id>: noul answer without a value` |
| A choice or score answer has no probabilities | `axis <id>: <type> answer without probabilities` |
| A label of a score answer is not a number | `axis <id>: score label "<label>" is not a level` |

A score answer needs only its `score` to pass the judge's completeness check, but needs its probabilities to be calibrated. A backend that returns scores without probabilities therefore fails every call while the file has an entry for a score axis.

The answer of an axis the file does not list is used as reported.

Specs: CAL-019 to CAL-021, CAL-024 to CAL-036.

### What the judge record carries

When a calibration is applied, the judge record holds three things:

| Field | Content |
|---|---|
| `answers` | The answers exactly as the backend reported them. Specified in [judge](../judge/lld.md). |
| `answers_calibrated` | Every answer of the response after calibration, keyed by axis id. Each answer holds only the members cancelli reads: `type`, `noul`, `score`, `legend`, `choice`, `probabilities`. Answers of axes without an entry appear with their reported values. |
| `calibration` | `file` (the path), `sha`, `rubric_hash` and `model` (the pin), `fitted_at`, and `axes`, the ids of the axes whose answers were transformed, sorted by id. |

When no calibration is applied, which includes every failed call, `answers_calibrated` and `calibration` are left out of the record. How the judge record is placed in the log is specified in [logging](../logging/lld.md).

Specs: CAL-037 to CAL-039.

### The `cancelli calibrate` command

`cancelli calibrate` fits a calibration file from pairs. That the subcommand exists, and what it prints and returns when it fails, is specified in [hook](../hook/lld.md). It writes nothing to the decision log ([logging](../logging/lld.md)).

| Option | Default | Meaning |
|---|---|---|
| `--reference <file>…` | required, one or more | The input files. |
| `--out <file>` | required | The calibration file to write. |
| `--offline` | off | Never query the backend. |
| `--pairs-out <file>` | none | Also write every pair used, for a later `--offline` run. |
| `--model <name>` | none | The model to pin the file to. |
| `--holdout <fraction>` | 0.25 | The share of items held out. At least 0 and less than 1. |
| `--seed <n>` | 42 | The seed of the split. |
| `--limit <n>` | none | Use at most this many items. |
| `--min-pairs <n>` | 10 | The fewest fitting pairs for which an axis is fitted. |

A run goes through these steps. An error at any step stops the run before the calibration file is written.

1. Check `--holdout`. A value outside the range stops the run with `--holdout must be in [0, 1)`.
2. Load the configuration as any other command does, and take the rubric in use.
3. Read the reference lines and turn them into items.
4. Fetch the target answers for the items that have none.
5. Decide the model to pin.
6. Write the pairs, when `--pairs-out` is given.
7. Split the items into the held-out set and the fitting set.
8. Fit each axis of the rubric.
9. Write the calibration file and print the report.

**Reference lines.** Every line of every `--reference` file that is not blank is one JSON value, in one of three shapes:

| Shape | Recognised by | Reference answers | State | Target | Item id |
|---|---|---|---|---|---|
| Pair | the members `reference` and `target` | `reference` | not needed | `target`, from the model named by `target_model` | `id`, or `pair-<n>` |
| Run row | the member `state_rendered` | `answers` | `state_rendered` | none yet | `item_id`, or `row-<n>` |
| Log record | a member `judge` that holds a `state` | `judge.answers` | `judge.state` | none yet | `tool_use_id`, or `record-<n>` |

`<n>` is the number of non-blank lines read so far over all files. A log record is a record of the decision log whose judge call succeeded ([logging](../logging/lld.md)).

A line that cannot be used is skipped, counted under a reason, and the run goes on:

| Reason | When |
|---|---|
| `not JSON` | The line is not valid JSON. |
| `not a pair, tte row or cancelli judge record` | The line has none of the three shapes. |
| `rubric_hash <line's> (not <in use>)` | The line carries a `rubric_hash` (for a log record, `judge.rubric_hash`) that is not the hash of the rubric in use. A line that carries none is accepted. |
| `pair: unparseable reference answers`, `pair: unparseable target answers` | A pair whose `reference` or `target` cannot be read as answers. |
| `tte row: Jev error` | A run row whose `error` is not null. |
| `cancelli record: judge call failed` | A log record whose `judge.error` is not null. |
| `reference is not jev-1.13.0` | A run row or log record whose `model` (for a log record, `judge.model`) is not `jev-1.13.0`. |
| `no answers`, `unparseable answers` | A run row or log record whose answers are absent, not an object, or cannot be read as answers. |
| `state is not a string` | A run row or log record whose state is not text. |
| `duplicate state` | A run row or log record whose state is the same text as that of an earlier one that was kept. |

For a run row or log record the checks run in the order failed call, model, rubric hash, answers, state. `--limit <n>` then keeps the first `n` items in input order, pairs included. A `--reference` file that cannot be opened or read stops the run.

**Target answers.** A pair already has its target. For every other item the target is fetched from the configured backend, unless `--offline` is given:

- The request is the one a judge call makes ([judge](../judge/lld.md)): the same address, the same key rule, the same timeout, budget and single retry. The `state` is the item's state, `model` is `judge.model`, and `questions` holds the questions of exactly those rubric axes the item's reference answered, in rubric order.
- When the response reports `judge.expected_model`, its answers as reported become the item's target. No calibration is applied to them, whatever `judge.calibration_file` says.
- When the response reports another model, the item is skipped under `backend reported model "<reported>" (expected "<expected>")`.
- When the request fails, the item is skipped under `backend error:` followed by the first 80 characters of the error, with the API key removed.
- When a key is required and not available, the run stops before the first request.
- When `judge.expected_model` is `jev-1.13.0`, the run stops before the first request with `judge.expected_model is "jev-1.13.0": calibrate fits another /v1/systemone backend against Jev; point [judge] base_url/expected_model at it (or use --offline with pair files)`. This applies only when some item needs a target.

With `--offline` no request is sent, and the items without a target are skipped under `needs the backend (--offline)`.

If no item with a target is left, the run stops with `no usable pairs (skipped: <reasons and counts>)`.

**The pinned model.** The file's `model` is `--model` when given. Otherwise it is the one model name the items' targets carry. The run stops with `the pairs carry no target_model; pass --model` when they carry none, and with `pairs come from several target models <names>; pass --model or split the input` when they carry more than one.

**The pairs file.** With `--pairs-out`, one line is written for each item, in item order: a JSON object with `id`, `rubric_hash` (the rubric in use), `target_model`, `reference` and `target`, the last two exactly as they were read or received. Each line is a pair in the sense above, so the file can be given to a later run as `--reference` with `--offline`. Such a run, with the same `--holdout`, `--seed` and `--min-pairs`, writes the same `axes`.

**The split.** The item indices `0 … N−1` are shuffled with the seed. The first `round(N × holdout)` shuffled items are the held-out set and the rest are the fitting set. The split is by item, so one item's answers never fall on both sides. The shuffle is fixed, so that the same items in the same order with the same seed always split the same way on every platform:

```
state := seed                                  (unsigned 64-bit, wrapping arithmetic)
next():
    state := state + 0x9E3779B97F4A7C15
    z := state
    z := (z xor (z >> 30)) * 0xBF58476D1CE4E5B9
    z := (z xor (z >> 27)) * 0x94D049BB133111EB
    return z xor (z >> 31)
for i from N−1 down to 1:
    j := next() mod (i + 1)
    swap elements i and j
```

**Fitting an axis.** Each axis of the rubric in use is fitted on its own, in rubric order. An item gives a pair for an axis when both its reference and its target have an answer for the axis whose `type` is the axis's primitive, and

- for noul, both `noul` values are finite numbers;
- for choice and score, both answers have probabilities. The two vectors are aligned on the reference's labels, in the reference's order, and a label the target lacks counts as 0.

An axis with fewer fitting pairs than `--min-pairs` is not fitted. It is left out of the file and reported as `skipped: <n> fitting pairs (< <min>)`.

- **noul.** The parameters `a` and `b` minimise the cross-entropy `−Σ [q·ln s + (1 − q)·ln(1 − s)]` over the fitting pairs, with `s = σ(a·logit(p) + b)`, `p` the target's probability and `q` the reference's, used as a soft target. The problem is convex. It is solved by Newton's method from `a = 1`, `b = 0`, with at most 200 iterations, `1e-9` added to the diagonal of the Hessian, and a step that is halved from 1 until the loss does not rise, down to `1e-6`.
- **choice and score.** The temperature `t` minimises `Σ KL(q ‖ p'_t)` over the fitting pairs, where `p'_t` is the target's vector after temperature `t`, `q` the reference's vector, and `KL(q ‖ p) = Σ_k q_k·ln(q_k / max(p_k, 1e-6))` over the labels with `q_k > 0`. The search is a golden-section search over `1/t` from 0.02 to 50, with at most 200 iterations and a tolerance of `1e-10`, so the fitted `t` lies between 0.02 and 50.

**Measuring a fit.** The fitted parameters are applied to the target's answers of the held-out pairs, and two measures are taken before and after, against the reference:

- **Brier score.** The mean over the pairs of the summed squared difference between the target's and the reference's probabilities. A noul answer counts as a vector of one value.
- **ECE.** Every target probability of every pair is put into one of 10 bins of equal width by its value. The result is the sum over the non-empty bins of the bin's share of all values times the absolute difference between the bin's mean target probability and its mean reference probability.

With no held-out pair the four measures are null.

**The file written.** `--out` receives a calibration file as indented JSON with a final newline:

| Member | Value |
|---|---|
| `format` | `cancelli-calibration/1` |
| `rubric_hash` | the hash of the rubric in use |
| `model` | the pinned model |
| `fitted_at` | the time of the run, RFC 3339 |
| `source` | `cancelli <version> calibrate --reference <file names, separated by spaces> (<N> pairs, holdout <h>, seed <s>)` |
| `axes` | one entry for each fitted axis: `type`, `method` with its parameters, `n` (the fitting pairs), and `metrics` with `n_train` (the fitting pairs), `n_test` (the held-out pairs) and the four measures |

A file written this way loads without being refused while the rubric in use is unchanged and `judge.expected_model` is the pinned model.

**The report.** On success the command prints:

```
wrote <out> (model "<model>", rubric_hash <hash>, <N> pairs, <Q> backend queries)
skipped <n>: <reason>                                  one line per reason
axis    type    n_fit n_out parameters    brier before→after    ece before→after
<axis>  noul    <fitting> <held-out> a=<a> b=<b>    <before>→<after>    <before>→<after>
<axis>  choice  <fitting> <held-out> t=<t>          <before>→<after>    <before>→<after>
<axis>  noul    skipped: <n> fitting pairs (< <min>)
```

There is one line for each axis of the rubric in use, in rubric order, whether it was fitted or not. Parameters are printed to three decimal places and measures to four; a measure that is null is printed as `n/a`. Columns are padded to fixed widths.

Specs: CAL-040 to CAL-051 for the reference lines, CAL-052 to CAL-059 for the targets, CAL-060 to CAL-063 for the pinned model, CAL-064 to CAL-079 for the split and the fit, CAL-080 to CAL-089 for the output.

### The reference must not be Jev

Answers that Jev reported, and data derived from them, are not to be used as the reference when a calibration file is fitted for a local judge (D24). The same holds for a local judge's training, selection and evaluation, which lie outside this node.

Three things follow.

- No calibration file is configured by default, and none is to be fitted for a local judge from Jev's answers.
- The `cancelli calibrate` command, as built, does not meet the rule. It takes a run row or a log record only when the line reports `jev-1.13.0`, so for those shapes its reference is Jev by construction, and a pair line says nothing about where its `reference` came from. The specs describe the command as it is (CAL-040 to CAL-089) and carry the rule as an open gap (CAL-090).
- Fitting against reference labels that do not come from Jev is deferred until a local judge is integrated (CAL-091). `docs/DESIGN.md` names two candidates, the approve and deny labels of the `tte` corpora and teacher targets, and defines neither further.

Specs: CAL-090, CAL-091.

## Shape

| File | Item | Role |
|---|---|---|
| `src/jev/calibration.rs` | `FORMAT`, `EPS` | `cancelli-calibration/1`, and the floor `1e-6` for probabilities. |
| | `CalibrationFile`, `AxisCal`, `Method`, `Metrics` | The file as it is read and written. `Method` is `Platt { a, b }` or `Temperature { t }`, tagged by `method`. |
| | `CalibrationFile::validate(rubric)` | The checks against the rubric in use. |
| | `parse(text, path, rubric)`, `load(path, rubric)` | Text or file to a `Calibration`, or the refusal reason. |
| | `Calibration` | A loaded file: `file`, `path`, `sha`. |
| | `Calibration::check(rubric_hash, model)` | The pin check against one response. |
| | `Calibration::apply(answers)` | All answers to calibrated answers, with the ids transformed. |
| | `apply_answer(id, entry, answer)` | One answer. |
| | `Calibration::applied(axes)`, `Applied` | The `calibration` object of the judge record. |
| | `sigmoid`, `logit`, `platt`, `temper` | The two transformations and their parts. |
| | `fit_platt(pairs)`, `fit_temperature(pairs)`, `kl` | The fitters. |
| | `brier(pairs)`, `ece(pairs)` | The two measures. |
| | `shuffle(slice, seed)` | The seeded shuffle of the split. |
| `src/calibrate.rs` | `CalibrateArgs` | The command's options with their defaults. |
| | `run(args, env)` | The whole command: read, fetch, pin, split, fit, write. Returns an `Outcome` or an error text. |
| | `Item`, `item_of` | One reference line classified, or the reason it is skipped. |
| | `pairs_for`, `vectors`, `fit_axis` | The pairs of one axis, the alignment of two probability vectors, and the fit with its measures. |
| | `Outcome`, `AxisReport` | The written file, the per-axis results, the skip counts, the number of pairs and of backend queries. |
| | `render(outcome, out)` | The printed report. |
| `src/main.rs` | `Cmd::Calibrate` | The command-line options. Prints the report, or the error. |
| `src/tunables.rs` | `CalibrationState` | `None`, `Loaded(calibration)` or `Invalid { path, error }`. Built when the configuration is loaded; the type belongs to [tunables](../tunables/lld.md). |
| `src/jev/mod.rs` | `evaluate` | Where a calibration is applied within a judge call. Fills `JudgeRecord::answers_calibrated` and `JudgeRecord::calibration`. |

Data flow in a judge call:

```
configuration load (tunables)
    judge.calibration_file ─► calibration::load(path, rubric in use)
                                 └─ model == judge.expected_model ?
                              ─► CalibrationState::Loaded | Invalid { path, error }

judge call (judge) ─► evaluate
    model check, completeness check            on the answers as reported
    CalibrationState::None     ─► answers as reported ───────────────────┐
    CalibrationState::Invalid  ─► error: "… refused …"  ─► ask           │
    CalibrationState::Loaded   ─► Calibration::check                     │
                                  Calibration::apply ─► apply_answer     │
                                  record answers_calibrated, calibration │
                                  calibrated answers ────────────────────┤
                                                                         ▼
                                                              signals ─► tier ─► verdict
```

Data flow in `cancelli calibrate`:

```
--reference files ─► item_of per line ─► items            skipped lines counted by reason
                                           │
              items without a target ──────┤── request_body + client::post (judge) ─► target
                                           │        or skipped with --offline
                                           ▼
                                    pinned model ─► --pairs-out
                                           ▼
                           shuffle(seed) ─► held-out set | fitting set
                                           ▼
        per rubric axis: pairs_for ─► fit_platt | fit_temperature ─► brier, ece on held-out
                                           ▼
                        CalibrationFile ─► --out          render ─► standard output
```

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|---|---|---|---|
| D24 Calibration is optional and done by cancelli | A per-axis calibration file named by `judge.calibration_file`. cancelli applies it to the answers before the signals are read. No file is configured by default | From `docs/research/local-jev-serving.md` §4c: keep the backend's raw readings and re-tune the tier thresholds on held-out labels | `docs/DESIGN.md`: so that the tier thresholds keep their meaning. The research note says re-tuning is cheaper, but the backend then no longer behaves as a drop-in for Jev and logged probabilities stop being comparable with Jev's |
| D24 One method per answer type | Platt scaling for noul. Temperature scaling for choice and score, with one `t` per axis | The research note also proposed a bias per label for choice and score, and an explicit bias for the `unknown_remote` label of `a6_destination_class` | not recorded |
| D24 Pinned to rubric and model | The file names a `rubric_hash` and the model the backend reports. A mismatch is refused, and the judge call fails as any other does (D15) | The research note proposed pinning a model digest and a prompt-template hash as well | not recorded why the pin has two parts and not four. The research note says a calibration is tied to the rubric, the prompt layout and the model, and that a change to any of them invalidates it |
| D24 Jev-derived data does not fit a local judge | The reference for a local judge's calibration is not Jev's answers and not data derived from them. Fitting on other labels is deferred | Fitting against Jev's probability as a soft target, which the research note recommended because it reproduces Jev's scale | `docs/DESIGN.md`: TypeSafe's MCA §2.3(b) forbids using Jev output to train a model to imitate it, and the user decided to keep Jev-derived data out of a local judge's training, calibration, selection and evaluation |
| D24 The parameters are in a file of their own | A JSON file referenced from the configuration | Per-axis keys inline in the configuration file | The research note: the parameters live with the model, not with the rubric; a file keeps the output of `config --init` readable and ties the parameters to one model build |
| `[inferred]` A refused file stops the judge | Every judge call fails and asks. The answers as reported are not used | Using the answers uncalibrated when the file cannot be used | `README.md` and the code say that uncalibrated values are never used silently. No further rationale is recorded |
| `[inferred]` The model is checked against `judge.expected_model` at load | A file for another model is refused before any call | not recorded | not recorded |
| `[inferred]` `method` is a tag | Each entry names its method | not recorded | `README.md`: so that methods such as isotonic regression can be added later |
| `[inferred]` Fit and measure on different items | One seeded split by item. Parameters come from the fitting set, measures from the held-out set | not recorded | The research note: never fit and score on the same items |
| `[inferred]` A shuffle of cancelli's own | SplitMix64 with a Fisher–Yates shuffle | not recorded | The code says the shuffle must be seeded and the same on every platform |
| `[inferred]` Floor of `1e-6`, minimum of 10 pairs, `t` between 0.02 and 50 | As listed | not recorded | not recorded |

## Open Questions & Future Decisions

- The command as built fits against Jev, and D24 rules that out for a local judge. Nothing records what the command should do in the meantime: stay as it is and go unused, refuse to run, or lose the shapes that require `jev-1.13.0`. Its help text, its module documentation and `README.md` still describe the reference as Jev.
- `[inferred]` A pair line carries no statement of where its `reference` came from. Whether CAL-090 can be checked on pair files at all, and by what marker, is not decided.
- `[inferred]` A reference line that carries no `rubric_hash` is accepted as if it matched. `README.md` says lines from another rubric are skipped. No decision records whether a line must state its rubric.
- `[inferred]` With a refused file, the request is still sent, the answers are received and logged, and only then does the call fail. Every call is paid for and none can decide. No decision records whether the call should fail before the request.
- `[inferred]` The pin check against each response cannot fail in a hook call. No decision records whether it is kept as a guard for other callers or should go.
- `[inferred]` A backend that returns score answers without probabilities passes the judge's completeness check and then fails calibration on every call. Whether completeness should require probabilities while a calibration is loaded is not decided.
- `[inferred]` `n`, `metrics`, `fitted_at` and `source` are not read when a file is applied, and nothing checks them.
- `[inferred]` `--limit` cuts the list after skipped lines are removed and counts pairs too. The option's help text says "at most this many reference items".
- `[inferred]` The Brier score and the ECE are measured against the reference's probabilities. What they are measured against once the reference is a set of labels is not decided.
- The first local trial is evaluated against logged Jev answers (D26), and D24 keeps Jev-derived data out of a local judge's evaluation. The two are not reconciled; see [judge](../judge/lld.md).

### Deferred

- **Fitting on labels that do not come from Jev.** D24 defers this until a local judge is integrated. No date is recorded. CAL-091.
- **Further methods.** The `method` tag leaves room for methods such as isotonic regression. None is planned.

## References

- [HLD](../hld.md), [judge](../judge/lld.md), [tunables](../tunables/lld.md), [hook](../hook/lld.md), [logging](../logging/lld.md), [eval](../eval/lld.md)
- `src/jev/calibration.rs`, `src/calibrate.rs`, `src/main.rs`, `src/tunables.rs`, `src/jev/mod.rs`
- `tests/local_backend.rs`, and the unit tests in `src/jev/calibration.rs`
- `docs/DESIGN.md`: D24, with D15 and D23
- `README.md`: sections "Local backends (D23)", "Calibration (D24)" and "`cancelli calibrate`"
- `docs/research/local-jev-serving.md`: §4 for the fitting plan and the alternatives, §6 for the pitfalls
- `docs/research/local-jev-models.md`
