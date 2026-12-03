---
type: EARS Specification
title: Calibration
description: EARS specs for the calibration file, its pinning to rubric and model, what a refused file does to judge calls, how a calibration changes answers before signals are read, the calibrate command, and the rule on reference data.
tags: [lid, specs, calibration]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: calibration
x-lid-prefix: CAL
---

# Calibration — specs

Design: [Calibration](lld.md). The terms calibration file, entry, pin, refused, reference, target, pair, item, fitting set, held-out set, Brier score and ECE are used here as that document defines them. The terms answer, axis, primitive, signal, tier, rubric in use, judge call and judge record are used as [Judge](../judge/lld.md) defines them. A judge call that fails ends as the Judge design specifies.

## The calibration file

- [x] **CAL-001**: cancelli shall accept as a calibration file a JSON object with the members `format`, `rubric_hash`, `model`, `fitted_at`, `source` and `axes`, in which `axes` maps an axis id to an entry with the members `type`, `method`, the parameters of that method, `n` and optionally `metrics`.
- [x] **CAL-002**: If the file named by `judge.calibration_file` cannot be read, then cancelli shall refuse it.
- [x] **CAL-003**: If the text of the calibration file is not valid JSON, then cancelli shall refuse the file.
- [ ] **CAL-004**: If the calibration file lacks `format`, `rubric_hash`, `model`, `fitted_at`, `source` or `axes`, or an entry lacks `type`, `method`, `n` or a parameter of its method, then cancelli shall refuse the file.
- [x] **CAL-005**: If an entry names a `method` other than `platt` or `temperature`, then cancelli shall refuse the file.
- [x] **CAL-006**: If `format` is not `cancelli-calibration/1`, then cancelli shall refuse the file.
- [x] **CAL-007**: If the file's `rubric_hash` differs from the hash of the rubric in use, then cancelli shall refuse the file.
- [x] **CAL-008**: If the file's `model` differs from `judge.expected_model`, then cancelli shall refuse the file.
- [ ] **CAL-009**: If the file's `model` is empty or holds only whitespace, then cancelli shall refuse the file.
- [x] **CAL-010**: If `axes` names an id that is not an axis of the rubric in use, then cancelli shall refuse the file.
- [ ] **CAL-011**: If an entry's `type` is not the primitive of its axis in the rubric in use, then cancelli shall refuse the file.
- [x] **CAL-012**: If an entry for a noul axis has the method `temperature`, then cancelli shall refuse the file.
- [ ] **CAL-013**: If an entry for a choice or score axis has the method `platt`, then cancelli shall refuse the file.
- [x] **CAL-014**: If a `temperature` entry has a `t` that is not greater than 0, then cancelli shall refuse the file.
- [ ] **CAL-015**: If a `platt` entry's `a` or `b`, or a `temperature` entry's `t`, is not a finite number, then cancelli shall refuse the file.
- [ ] **CAL-016**: cancelli shall identify a loaded calibration file by the first 16 hexadecimal digits of the SHA-256 of the file's text.

## A refused file

- [x] **CAL-017**: While the configured calibration file is refused, cancelli shall fail every judge call with the error `calibration_file <path> refused (<reason>); not using uncalibrated answers`.
- [x] **CAL-018**: While the configured calibration file is refused, cancelli shall derive no signal from the answers as the backend reported them.

## Applying a calibration

- [x] **CAL-019**: While no calibration file is configured, cancelli shall derive the signals from the answers as the backend reported them.
- [x] **CAL-020**: While a calibration file is loaded, cancelli shall derive the signals and the tier from the calibrated answers.
- [ ] **CAL-021**: While a calibration file is loaded, cancelli shall check the reported model and the completeness of the answers as reported before it applies the calibration.
- [ ] **CAL-022**: If the `rubric_hash` of a loaded calibration differs from the hash of the rubric a response was asked under, then cancelli shall fail the judge call and apply no calibration.
- [ ] **CAL-023**: If the `model` of a loaded calibration differs from the model the response reports, then cancelli shall fail the judge call and apply no calibration.
- [x] **CAL-024**: When it applies a `platt` entry to a noul answer with the value `p`, cancelli shall replace the value with `σ(a·logit(p) + b)`, where `logit(p)` is `ln(p / (1 − p))` and `σ(x)` is `1 / (1 + e^(−x))`.
- [ ] **CAL-025**: When it applies a `platt` entry, cancelli shall first limit `p` to the range from `1e-6` to `1 − 1e-6`.
- [x] **CAL-026**: When it applies a `temperature` entry to a choice or score answer, cancelli shall replace each probability `p_k` with `p_k^(1/t)` divided by the sum of `p_j^(1/t)` over all labels of the answer.
- [ ] **CAL-027**: When it applies a `temperature` entry, cancelli shall use `1e-6` in place of any reported probability smaller than `1e-6`.
- [ ] **CAL-028**: When it applies a `temperature` entry, cancelli shall keep the labels of the answer in the order in which the backend reported them.
- [x] **CAL-029**: When it calibrates a score answer, cancelli shall set the answer's `score` to the sum over the levels of the level number times the level's calibrated probability.
- [ ] **CAL-030**: When it calibrates a choice answer, cancelli shall set the answer's `choice` to the label with the highest calibrated probability, and to the first such label in reported order when several are equal.
- [ ] **CAL-031**: While a calibration file is loaded, cancelli shall use the answer of an axis the file does not list as the backend reported it.
- [ ] **CAL-032**: When the response holds no answer for an axis the calibration file lists, cancelli shall apply the other entries and shall leave that axis out of `calibration.axes`.
- [ ] **CAL-033**: If the `type` of an answer differs from the `type` of the entry for its axis, then cancelli shall fail the judge call.
- [ ] **CAL-034**: If a noul answer on an axis the file lists has no `noul` value, then cancelli shall fail the judge call.
- [ ] **CAL-035**: If a choice or score answer on an axis the file lists has no probabilities, then cancelli shall fail the judge call.
- [ ] **CAL-036**: If a label of a score answer on an axis the file lists is not a number, then cancelli shall fail the judge call.
- [x] **CAL-037**: When a calibration is applied, cancelli shall record in the judge record the answers as reported as `answers`, the answers after calibration as `answers_calibrated`, and an object `calibration` with the members `file`, `sha`, `rubric_hash`, `model`, `fitted_at` and `axes`.
- [x] **CAL-038**: cancelli shall record as `calibration.axes` the ids of the axes whose answers it transformed, sorted by id.
- [ ] **CAL-039**: While no calibration is applied, cancelli shall leave `answers_calibrated` and `calibration` out of the judge record.

## The calibrate command: reference lines

- [x] **CAL-040**: When a reference line has the members `reference` and `target`, cancelli shall take the two as one pair, with `target_model` as the model of the target, and shall send no request for it.
- [x] **CAL-041**: When a reference line has the member `state_rendered`, cancelli shall take `state_rendered` as the state and `answers` as the reference answers of one item.
- [x] **CAL-042**: When a reference line has a member `judge` that holds a `state`, cancelli shall take `judge.state` as the state and `judge.answers` as the reference answers of one item.
- [x] **CAL-043**: If a reference line carries a `rubric_hash` that differs from the hash of the rubric in use, then cancelli shall skip the line and count it under the reason `rubric_hash <hash of the line> (not <hash in use>)`.
- [x] **CAL-044**: If a reference line that is not a pair does not report the `model` `jev-1.13.0`, then cancelli shall skip the line and count it under the reason `reference is not jev-1.13.0`.
- [x] **CAL-045**: If a reference line that is not a pair has the same state as an earlier line that was kept, then cancelli shall skip the line and count it under the reason `duplicate state`.
- [ ] **CAL-046**: If a reference line is not valid JSON, then cancelli shall skip the line and count it under the reason `not JSON`.
- [ ] **CAL-047**: If a reference line is JSON but has none of the three recognised shapes, then cancelli shall skip the line and count it under the reason `not a pair, tte row or cancelli judge record`.
- [ ] **CAL-048**: If a reference line that is not a pair records a failed call, shown by an `error` member that is not null, then cancelli shall skip the line and count it.
- [ ] **CAL-049**: If the answers of a reference line are absent or cannot be read as answers, or its state is not a string, then cancelli shall skip the line and count it.
- [ ] **CAL-050**: If a `--reference` file cannot be opened or read, then cancelli shall stop without writing a calibration file.
- [ ] **CAL-051**: Where `--limit <n>` is given, cancelli shall keep only the first `n` items that were not skipped, in input order.

## The calibrate command: target answers

- [x] **CAL-052**: When an item has no target and `--offline` is not given, cancelli shall send the item's state to the configured backend with `judge.model` and with the questions of exactly those rubric axes that the item's reference answered, in rubric order.
- [x] **CAL-053**: When the backend answers such a request and reports the model `judge.expected_model`, cancelli shall take the answers as reported, with no calibration applied, as the item's target.
- [ ] **CAL-054**: If the backend must be queried and an API key is required but not available, then cancelli shall stop without sending a request.
- [x] **CAL-055**: Where `--offline` is given, cancelli shall send no request, shall skip every item that has no target and shall count those items under the reason `needs the backend (--offline)`.
- [x] **CAL-056**: If an item has no target, `--offline` is not given and `judge.expected_model` is `jev-1.13.0`, then cancelli shall stop with an error that names `judge.expected_model` and shall send no request.
- [ ] **CAL-057**: If the backend reports a model other than `judge.expected_model` for an item, then cancelli shall skip the item and count it under a reason that names the reported and the expected model.
- [ ] **CAL-058**: If the request for an item fails, then cancelli shall skip the item, count it under `backend error:` followed by the first 80 characters of the error with the API key removed, and continue with the next item.
- [ ] **CAL-059**: If no item with a target remains, then cancelli shall stop with an error that lists the skip reasons and shall write no calibration file.

## The calibrate command: the pinned model

- [x] **CAL-060**: When every item's target names the same model, cancelli shall write that model as the `model` of the calibration file.
- [ ] **CAL-061**: Where `--model <name>` is given, cancelli shall write `<name>` as the `model` of the calibration file whatever the items carry.
- [ ] **CAL-062**: If no item's target names a model and `--model` is not given, then cancelli shall stop with an error that asks for `--model`.
- [ ] **CAL-063**: If the items' targets name more than one model and `--model` is not given, then cancelli shall stop with an error that lists the models.

## The calibrate command: split and fit

- [ ] **CAL-064**: If `--holdout` is less than 0 or not less than 1, then cancelli shall stop with the error `--holdout must be in [0, 1)`.
- [x] **CAL-065**: Where `--holdout` is not given, cancelli shall hold out a fraction of 0.25.
- [ ] **CAL-066**: Where `--seed` or `--min-pairs` is not given, cancelli shall use the seed 42 and a minimum of 10 fitting pairs.
- [x] **CAL-067**: cancelli shall shuffle the items with the seed, take the first `round(N × holdout)` of the `N` shuffled items as the held-out set and the remaining items as the fitting set.
- [x] **CAL-068**: cancelli shall produce the same split whenever it is given the same items in the same order and the same seed.
- [x] **CAL-069**: When it fits a noul axis, cancelli shall choose the `platt` parameters `a` and `b` that minimise the cross-entropy between `σ(a·logit(p) + b)` and the reference probability over the fitting pairs, where `p` is the target probability.
- [x] **CAL-070**: When it fits a choice or score axis, cancelli shall choose the `temperature` parameter `t` that minimises, over the fitting pairs, the sum of the Kullback-Leibler divergences from the reference probabilities to the target probabilities after the temperature is applied.
- [ ] **CAL-071**: cancelli shall search for `t` only among values from 0.02 to 50.
- [ ] **CAL-072**: cancelli shall use an item as a pair for an axis only when both its reference and its target hold an answer for the axis whose `type` is the axis's primitive, with a finite value on both sides for noul and with probabilities on both sides for choice and score.
- [ ] **CAL-073**: When it pairs the probabilities of a choice or score answer, cancelli shall take the labels in the reference's order and shall count a label the target lacks as 0.
- [x] **CAL-074**: If an axis has fewer fitting pairs than `--min-pairs`, then cancelli shall leave the axis out of the calibration file and name it in the report.
- [x] **CAL-075**: cancelli shall record for each fitted axis the number of fitting pairs as `n` and as `metrics.n_train`, and the number of held-out pairs as `metrics.n_test`.
- [x] **CAL-076**: cancelli shall measure `brier_before`, `brier_after`, `ece_before` and `ece_after` of a fitted axis on the held-out pairs only, before and after the fitted parameters are applied to the target.
- [x] **CAL-077**: cancelli shall compute the Brier score as the mean, over the pairs, of the sum over the labels of the squared difference between the target's probability and the reference's probability, with a noul answer counted as one label.
- [x] **CAL-078**: cancelli shall compute the ECE by sorting every target probability of every pair into 10 bins of equal width and summing, over the bins that are not empty, the share of values in the bin times the absolute difference between the bin's mean target probability and its mean reference probability.
- [ ] **CAL-079**: While an axis has no held-out pair, cancelli shall write the four measures of that axis as `null`.

## The calibrate command: output

- [x] **CAL-080**: When fitting succeeds, cancelli shall write to the `--out` path a calibration file whose `format` is `cancelli-calibration/1`, whose `rubric_hash` is the hash of the rubric in use, and whose `axes` holds one entry for each fitted axis.
- [ ] **CAL-081**: cancelli shall write the time of the run as an RFC 3339 date-time in `fitted_at`.
- [ ] **CAL-082**: cancelli shall write as `source` the text `cancelli <version> calibrate --reference <names> (<N> pairs, holdout <h>, seed <s>)`, where `<names>` are the file names of the `--reference` paths separated by spaces.
- [x] **CAL-083**: Where `--pairs-out <path>` is given, cancelli shall write to that path one JSON line for each item used, with the members `id`, `rubric_hash`, `target_model`, `reference` and `target`.
- [x] **CAL-084**: When a file written through `--pairs-out` is the only `--reference` of an `--offline` run with the same `--holdout`, `--seed` and `--min-pairs`, cancelli shall write the same `axes` as the run that wrote the pairs.
- [x] **CAL-085**: When a calibration file written by the command is named by `judge.calibration_file` while the rubric in use is unchanged and `judge.expected_model` is the file's `model`, cancelli shall load it without refusing it.
- [x] **CAL-086**: When fitting succeeds, cancelli shall print as the first line of its report `wrote <out> (model "<model>", rubric_hash <hash>, <N> pairs, <Q> backend queries)`.
- [x] **CAL-087**: cancelli shall print one report line `skipped <n>: <reason>` for each reason under which it skipped lines or items.
- [x] **CAL-088**: cancelli shall print one report line for each axis of the rubric in use, in rubric order, including the axes it did not fit.
- [ ] **CAL-089**: cancelli shall give in the report line of a fitted axis the answer type, the number of fitting and of held-out pairs, the parameters to three decimal places, and the Brier score and the ECE before and after to four decimal places or `n/a`, and in the line of an axis it did not fit the text `skipped:` and the reason.

## Reference data

- [ ] **CAL-090**: cancelli shall not use answers that Jev reported, or data derived from them, as the reference when it fits a calibration file for a local judge.
- [D] **CAL-091**: Where a local judge is integrated, cancelli shall fit calibration files against reference labels that do not come from Jev.
