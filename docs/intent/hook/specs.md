---
type: EARS Specification
title: Hook and command surface specs
description: EARS specifications for the hook's stdin contract, routing, dry-run and enforce, decisions and their reason texts, failing open, the command surface and packaging.
tags: [lid, specs, hook]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: hook
x-lid-prefix: HOOK
---

# Hook and command surface — specs

Design: [Hook and command surface](lld.md). The terms scorable, unscorable, final verdict, decision, judge record, dry-run, enforce and `decide_all` are used here as that document defines them.

## Invocation and payload

- [x] **HOOK-001**: When `cancelli hook` has handled a payload, cancelli shall exit with status 0 whatever the final verdict or the decision.
- [x] **HOOK-002**: When the payload is a JSON object that lacks `session_id`, `transcript_path`, `cwd`, `permission_mode`, `hook_event_name` and `tool_use_id`, cancelli shall handle the call as it does when they are present.
- [ ] **HOOK-003**: When the payload carries a field cancelli does not use, cancelli shall route and decide the call as if that field were absent.
- [x] **HOOK-004**: If stdin is not valid JSON, then cancelli shall make no decision, print nothing on stdout and exit with status 0.
- [ ] **HOOK-005**: If stdin is valid JSON but not a JSON object, then cancelli shall make no decision, print nothing on stdout and exit with status 0.

## Routing

- [x] **HOOK-006**: When `tool_name` is exactly `Bash` and `tool_input.command` is a string with at least one non-whitespace character, cancelli shall score that command with the CARE pipeline and take the call's final verdict from it.
- [x] **HOOK-007**: When `tool_name` is a string other than `Bash`, cancelli shall treat the call as unscorable with the reason `non-shell tool`.
- [ ] **HOOK-008**: If the payload has no `tool_name`, or `tool_name` is not a string, then cancelli shall treat the call as unscorable with the reason `non-shell tool`.
- [x] **HOOK-009**: When `tool_name` is `Bash` and `tool_input` is an object with no `command` key, cancelli shall treat the call as unscorable with the reason `missing command`.
- [ ] **HOOK-010**: When `tool_name` is `Bash` and `tool_input` is absent, is not an object, or has a `command` that is JSON null, cancelli shall treat the call as unscorable with the reason `missing command`.
- [x] **HOOK-011**: When `tool_name` is `Bash` and `tool_input.command` is a string that is empty or holds only whitespace, cancelli shall treat the call as unscorable with the reason `empty command`.
- [x] **HOOK-012**: When `tool_name` is `Bash` and `tool_input.command` is neither a string nor null, cancelli shall treat the call as unscorable with the reason `command is not a string`.
- [x] **HOOK-013**: When a call is unscorable and its tool is not listed in `[jev] skip_tools`, cancelli shall treat the call as a WARN and ask the judge exactly once, giving it `tool_name` and the whole `tool_input` as the proposed action.
- [x] **HOOK-014**: When the judge has answered for an unscorable call, cancelli shall take the judge's decision of `allow`, `ask` or `deny` as the call's final verdict.
- [ ] **HOOK-015**: While `judge.backend` is `stub`, when an unscorable call is not exempted by `skip_tools`, cancelli shall give the call the final verdict `unadjudicated`.
- [x] **HOOK-016**: When a call is unscorable and its `tool_name` matches an entry of `[jev] skip_tools` exactly and case-sensitively, cancelli shall not contact the judge, shall reach no final verdict and shall make no decision.
- [ ] **HOOK-017**: While `Bash` is listed in `[jev] skip_tools`, when a scorable Bash call arrives, cancelli shall still score it with the CARE pipeline as if the list were empty.
- [x] **HOOK-018**: When cancelli builds the judge for a call, cancelli shall give it the payload's `transcript_path`, when that is a non-empty string, and the payload's `tool_use_id`, when that is a string, as the source of the judge's context.

## Dry-run and enforce

- [x] **HOOK-019**: While `dry_run` is in effect, cancelli shall print nothing on stdout whatever the call's decision.
- [x] **HOOK-020**: When `--dry-run` is given to `cancelli hook`, cancelli shall run in dry-run even if the configuration sets `dry_run = false`.
- [x] **HOOK-021**: While `dry_run` is in effect, cancelli shall still call the judge backend for real for every call that is routed to the judge.
- [x] **HOOK-022**: While `dry_run` is false, when the call has a decision, cancelli shall print exactly one line on stdout holding the JSON object `{"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": <decision>, "permissionDecisionReason": <reason>}}`.
- [x] **HOOK-023**: While `dry_run` is false, when the call has no decision, cancelli shall print nothing on stdout.
- [x] **HOOK-024**: When a call reaches a final verdict, cancelli shall record the decision's `permissionDecision`, or null when there is no decision, as `would_emit` in the call's event record, with the same value in dry-run as in enforce mode.
- [x] **HOOK-025**: When `--mode` is given to `cancelli hook`, cancelli shall use that mode for the call in place of the configured one.

## Decisions

- [x] **HOOK-026**: When CARE gives a scored Bash call the final verdict `deny` without a judge record, cancelli shall decide `deny`.
- [x] **HOOK-027**: While `decide_all` is on, when CARE gives a scored Bash call the final verdict `allow` without a judge record, cancelli shall decide `allow`.
- [x] **HOOK-028**: While `decide_all` is off, when a call's final verdict is `allow`, cancelli shall make no decision.
- [x] **HOOK-029**: When the judge record of a scored or an unscorable call has the verdict `deny` or `ask`, cancelli shall decide that verdict whether `decide_all` is on or off.
- [x] **HOOK-030**: While `decide_all` is on, when the judge record of a scored or an unscorable call has the verdict `allow`, cancelli shall decide `allow`.
- [x] **HOOK-031**: If the judge call for a scored or an unscorable call fails, then cancelli shall decide `ask`.
- [x] **HOOK-032**: When a scored Bash call ends with the final verdict `unadjudicated`, cancelli shall decide `ask`.
- [ ] **HOOK-033**: When an unscorable call ends with the final verdict `unadjudicated`, cancelli shall decide `ask`.
- [x] **HOOK-034**: When `--decide-all` is given to `cancelli hook`, cancelli shall treat `decide_all` as on even if the configuration sets `decide_all = false`.

## Reason text

- [x] **HOOK-035**: When cancelli decides `allow` for a scored Bash call that has no judge record, cancelli shall give the reason `cancelli (CARE): ALLOW, score <aggregate> [<provisional verdict of the effective mode>], rules <fired rule ids joined by commas, or none>`.
- [x] **HOOK-036**: When cancelli decides `deny` for a scored Bash call that has no judge record, cancelli shall give the reason `cancelli (CARE): DENY, score <aggregate> [<provisional verdict of the effective mode>], skip <skip predicate, or none>, rules <fired rule ids joined by commas, or none>`.
- [ ] **HOOK-037**: When cancelli decides `ask` for a scored Bash call whose final verdict is `unadjudicated`, cancelli shall give the reason `cancelli (CARE): WARN, score <aggregate>, no judge configured; rules <fired rule ids joined by commas, or none>`.
- [ ] **HOOK-038**: If the judge call for a scored Bash call ends in `ask` without a judge record, then cancelli shall give the reason `cancelli (CARE): WARN, score <aggregate>, judge failed; rules <fired rule ids joined by commas, or none>`.
- [x] **HOOK-039**: When the judge record behind a decision names a tier, cancelli shall give the reason `cancelli: Jev <tier>: <tier rule> -> <verdict>; <CARE part>`.
- [x] **HOOK-040**: If the judge record behind a decision carries an error, then cancelli shall give the reason `cancelli: Jev unavailable (<error>) -> ask; <CARE part>`.
- [ ] **HOOK-041**: When the reason of a scored Bash call has a CARE part, cancelli shall write it as `CARE WARN score <aggregate>, rules <fired rule ids joined by commas, or none>`.
- [x] **HOOK-042**: When the reason of an unscorable call has a CARE part, cancelli shall write it as `CARE cannot score this call (<unscorable reason>), treated as WARN (D21)`.
- [ ] **HOOK-043**: When cancelli decides `ask` for an unscorable call that has no judge record, cancelli shall give the reason `cancelli: no judge configured -> ask; <CARE part>` for an `unadjudicated` verdict and `cancelli: <backend name> failed -> ask; <CARE part>` for a failed judge call.

## Failing open

- [ ] **HOOK-044**: If the CARE analysis of a Bash command returns an error, then cancelli shall make no decision, print nothing on stdout and exit with status 0.
- [ ] **HOOK-045**: If cancelli panics while handling a hook call, then cancelli shall print nothing on stdout or stderr and exit with status 0.
- [ ] **HOOK-046**: If stdin cannot be read, then cancelli shall make no decision, print nothing on stdout and exit with status 0.
- [ ] **HOOK-047**: If `cancelli hook` is given a flag it cannot parse, then cancelli shall print nothing on stdout and exit with status 0.
- [x] **HOOK-048**: If the process environment holds a variable that is not valid UTF-8, then cancelli shall ignore that variable, exit with status 0 and print nothing on stderr.

## Command surface

- [x] **HOOK-049**: cancelli shall provide the subcommands `hook`, `analyze`, `judge`, `config`, `eval` and `calibrate`.
- [x] **HOOK-050**: When `cancelli analyze <command>` is run, cancelli shall print the full CARE analysis of the command as JSON on stdout and exit with status 0.
- [ ] **HOOK-051**: While running `cancelli analyze`, cancelli shall not contact a judge backend and shall report an unresolved WARN with the final verdict `unadjudicated`.
- [ ] **HOOK-052**: When `--mode` is given to `cancelli analyze`, cancelli shall analyze the command under that mode in place of the configured one.
- [x] **HOOK-053**: When `cancelli judge <command>` is run, cancelli shall send the command to the Jev backend whatever CARE would decide about it, print the judge record as JSON on stdout and exit with status 0 when the record has no error.
- [x] **HOOK-054**: If the judge record printed by `cancelli judge` carries an error, then cancelli shall exit with status 1.
- [x] **HOOK-055**: When `cancelli judge` is given `--transcript` or `--request`, cancelli shall build the judge's context from that transcript and use the request text in place of the transcript's prompts.
- [ ] **HOOK-056**: If `analyze`, `config --init`, `eval` or `calibrate` fails, then cancelli shall print `cancelli: <error>` on stderr and exit with status 1.
- [ ] **HOOK-057**: If a subcommand other than `hook` is given arguments it cannot parse, then cancelli shall print the usage error on stderr and exit with status 2.
- [ ] **HOOK-058**: When `--help` or `--version` is given, cancelli shall print the requested text on stdout and exit with status 0.

## Packaging

- [ ] **HOOK-059**: cancelli shall keep all pipeline, hook, logging and configuration logic in its library crate, leaving the `cancelli` binary to parse arguments, read stdin, guard the hook against panics, print results and set the exit status.
- [x] **HOOK-060**: When installed with `cargo install --path .` and run from a directory unrelated to the source checkout, cancelli shall handle a hook call without reading any file of the checkout, because the rule bank, the CARE judge prompt and the Jev rubric are compiled into the binary.
