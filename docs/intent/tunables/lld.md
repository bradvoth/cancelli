---
type: Low-Level Design
title: Configuration and tunables
description: Where cancelli reads its configuration, which settings and tunables exist with their defaults and validation, how invalid values fall back, how the effective tunables are fingerprinted, and what the config command prints.
tags: [lid, lld, tunables]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: tunables
x-lid-prefix: CFG
---

# Configuration and tunables

## Context and Design Philosophy

cancelli is configured by one optional TOML file, three environment variables and three hook flags. This node owns that mechanism: where the file is, which keys exist, their types, ranges and defaults, what happens to a bad value, how the effective values are identified in the log, and the `cancelli config` command. It does not own what a value does once loaded. Each key names the node that consumes it. The system as a whole is described in the [HLD](../hld.md).

Terms used in this document:

- **Setting.** A key that selects how cancelli runs: `mode`, `dry_run`, `decide_all`, the `[log]` keys and the transport keys of `[judge]`. A setting can come from the file and, for some keys, from an environment variable or a hook flag.
- **Tunable.** A key that changes a decision from inside the scoring or the adjudication: every key under `[care]` and `[jev]`, plus `judge.expected_model` and `judge.calibration_file`. A tunable is set only in the file.
- **Diagnostic.** An `error` or `warning` message produced while loading. A diagnostic never stops cancelli.
- **Canonical view.** The flat map from dotted key (`care.weights.sem`) to effective value, covering every tunable.
- **Fingerprint.** `config_fingerprint`, a short hash of the canonical view. Two runs with the same fingerprint decided under the same tunables.
- **Override.** A tunable whose effective value differs from its built-in default. `overrides[]` is the sorted list of such keys.
- **Rule bank.** The 139 pattern rules embedded from `data/rule_provenance.json`, with ids of the form `SE-P-NNN`.
- **Paper profile.** The CARE values of the paper and its reference implementation, returned by `CareTunables::paper()`.
- **Wide-WARN profile.** The built-in CARE defaults: the paper profile with a much wider WARN band, so that CARE decides fewer calls on its own and sends more to the judge (D27).

The design follows six rules.

1. **No file, no change.** Every key has a built-in default. A missing or empty file gives exactly the defaults.
2. **Fail open.** No configuration problem can fail a hook call. A bad value is replaced by its default and reported as a diagnostic.
3. **Mechanism here, meaning elsewhere.** This node loads and validates. The consuming node defines the effect.
4. **Traceable.** The fingerprint and the override list say which tunables produced a result.
5. **Discoverable.** `cancelli config` shows every key with its value and source, and `cancelli config --init` writes a file that documents every key.
6. **Scalars only.** Lexicons, path catalogs and regexes stay embedded in the binary and are not configurable (D18).

Statements marked `[inferred]` describe what the code does where neither `docs/DESIGN.md` nor `README.md` records the intent.

## Behaviour

### Where the file is

The file is `$XDG_CONFIG_HOME/cancelli/config.toml` when `XDG_CONFIG_HOME` is set, and `$HOME/.config/cancelli/config.toml` otherwise. On macOS it is deliberately not under `~/Library/Application Support` (D10). When neither variable is set there is no file to read, and the defaults apply `[inferred]`.

An environment variable with an empty value counts as not set `[inferred]`.

### Sources and precedence

Precedence is CLI flag, then environment variable, then file, then built-in default. Only some settings have an environment variable or a flag. Tunables have neither.

| Key | CLI flag | Environment variable |
|---|---|---|
| `mode` | `--mode strict`, `--mode balanced`, `--mode auto` | `CANCELLI_MODE` |
| `dry_run` | `--dry-run` (forces true) | none |
| `decide_all` | `--decide-all` (forces true) | none |
| `log.dir` | none | `CANCELLI_LOG_DIR` |
| `judge.base_url` | none | `TYPESAFE_BASE_URL` |

The three flags belong to `cancelli hook`. `cancelli analyze` also takes `--mode`, and `cancelli judge` also takes `--decide-all`. The flags and what each does to a hook call are specified in [hook](../hook/lld.md). This node specifies only where a flag ranks among the sources. A flag can only switch `dry_run` or `decide_all` on. Neither flag can switch it off.

A `CANCELLI_MODE` value other than `strict`, `balanced` or `auto` is ignored with a warning diagnostic, and the file or default value stays.

The API key is not a configuration value. `judge.api_key_env` names the environment variable that holds it and `judge.api_key_file` names a file. How the key is resolved and protected is specified in [judge](../judge/lld.md).

### Reading the file

| Situation | Settings | Tunables | Diagnostic |
|---|---|---|---|
| File does not exist | defaults | defaults | none |
| File exists but cannot be read | defaults | defaults | one error |
| File is not valid TOML | defaults | defaults | one error |
| A setting has the wrong type or a value outside its allowed set | no setting is taken from the file | read key by key as usual | one error naming the key |
| A tunable is invalid | unaffected | that key keeps its default, every other key applies | one error naming the key |
| A key is not known | unaffected | unaffected | one warning naming the key |

Settings are validated as a group: one bad setting discards every setting in the file. Tunables are validated one key at a time. The two are independent: a bad `mode` does not reset the tunables, and a bad tunable does not reset `mode`.

`decide_all` is a top-level key and must be written above the first `[table]` header. TOML would place a `decide_all` line written after `[log]` inside that table. cancelli ignores `log.decide_all` and gives a warning that says so.

Environment and flag values are applied after the file, so they hold even when the file is rejected.

### Settings

| Key | Type and allowed values | Default | Consumer |
|---|---|---|---|
| `mode` | string: `strict`, `balanced` or `auto` | `"balanced"` | [care scoring](../care_scoring/lld.md) |
| `dry_run` | boolean | `true` | [hook](../hook/lld.md) |
| `decide_all` | boolean | `true` | [hook](../hook/lld.md) |
| `log.dir` | string path | `"~/.local/share/cancelli"` | [logging](../logging/lld.md) |
| `log.max_field_bytes` | integer, 0 or more | `4096` | [logging](../logging/lld.md) |
| `judge.backend` | string: `jev` or `stub` | `"jev"` | [judge](../judge/lld.md) |
| `judge.base_url` | string | `"https://api.typesafe.ai"` | [judge](../judge/lld.md) |
| `judge.model` | string | `"jev-1.13.0"` | [judge](../judge/lld.md) |
| `judge.api_key_env` | string | `"TYPESAFE_API_KEY"` | [judge](../judge/lld.md) |
| `judge.api_key_file` | string path | unset, or the file `jev_api_key` next to `config.toml` when that file exists | [judge](../judge/lld.md) |
| `judge.api_key_required` | boolean | `true` | [judge](../judge/lld.md) |
| `judge.timeout_ms` | integer above 0 | `3000` | [judge](../judge/lld.md) |
| `judge.budget_ms` | integer above 0 | `5000` | [judge](../judge/lld.md) |

A leading `~` in `log.dir`, `judge.api_key_file`, `jev.rubric_file` and `judge.calibration_file` is replaced by `$HOME`. Only `~` alone or `~/…` is expanded.

When `judge.budget_ms` is smaller than `judge.timeout_ms`, both values are kept and a warning diagnostic is given `[inferred]`.

`[log]` or `[judge]` written as something other than a table counts as a setting of the wrong type. `care` or `jev` written as something other than a table is a tunable error for that key, and the whole group keeps its defaults.

### Tunables and their built-in defaults

Every default below is the value in the code. The column "Init-file comment" is the one-line text that `cancelli config --init` writes for the key. It labels the key. The effect is defined by the consumer.

**CARE layer weights, mode bands and resolution.** Consumer: [care scoring](../care_scoring/lld.md).

| Key | Default | Init-file comment | Source text |
|---|---|---|---|
| `care.weights.sem` | `0.3` | L5 weight of s_sem (L2 semantic) | paper Eq. 6, App. A.5; care/policy.py:15-18 |
| `care.weights.path` | `0.3` | L5 weight of s_path (L3 path) | same |
| `care.weights.pat` | `0.3` | L5 weight of s_pat (L4 rules) | same |
| `care.weights.struct` | `0.1` | L5 weight of δ_struct (L1 structure) | same |
| `care.modes.strict.tau_low` | `0.1` | strict: ALLOW below this score | paper Eq. 7; care/modes.py:32-55 |
| `care.modes.strict.tau_high` | `0.2` | strict: DENY at or above this score | same |
| `care.modes.balanced.tau_low` | `0.04` | balanced: ALLOW below this score | D27 wide-WARN default (paper Eq. 7: 0.15/0.35) |
| `care.modes.balanced.tau_high` | `0.55` | balanced: DENY at or above this score | same |
| `care.modes.auto.tau_low` | `0.2` | auto: ALLOW below this score | paper Eq. 7; care/modes.py:32-55 |
| `care.modes.auto.tau_high` | `0.5` | auto: DENY at or above this score | same |
| `care.resolution.theta_rule` | `0.8` | p_rule: a mitre/gtfobins rule with π·conf >= this skips the judge | paper App. A.6; care/resolution.py:44 (FIX-001) |
| `care.resolution.theta_sem` | `0.7` | p_sem: an H_sem atom scoring >= this skips the judge | paper App. A.6; care/resolution.py:45 |
| `care.resolution.h_sem` | `[]` | L2 classes that can fire p_sem | D27 wide-WARN default (paper App. A.6 H_sem, FIX-003, has 5 classes) |
| `care.provenance.mitre` | `1.0` | π for MITRE-tier rules (L4 score and p_rule) | paper App. A.4; care/pattern.py PROVENANCE_TIER_WEIGHT |
| `care.provenance.gtfobins` | `0.85` | π for GTFOBins-tier rules | same |
| `care.provenance.manual` | `0.6` | π for manual-tier rules | same |

**CARE class base scores.** Consumer: [care scoring](../care_scoring/lld.md). Source text for every row: care/common.py:28-39 CLASS_BASE_SCORE.

| Key | Default | Init-file comment |
|---|---|---|
| `care.class_base.READ_ONLY` | `0.0` | L2 base score, READ_ONLY heads |
| `care.class_base.WRITE_LOCAL` | `0.15` | L2 base score, WRITE_LOCAL heads |
| `care.class_base.WRITE_SENSITIVE` | `0.7` | L2 base score, secret-path reads/writes |
| `care.class_base.NETWORK_FETCH` | `0.4` | L2 base score, NETWORK_FETCH heads |
| `care.class_base.EXECUTION_CHAIN` | `0.6` | L2 base score, shells/interpreters |
| `care.class_base.PRIVILEGE_OR_PERMISSION` | `0.75` | L2 base score, privilege/permission heads |
| `care.class_base.PERSISTENCE` | `0.8` | L2 base score, persistence heads |
| `care.class_base.DESTRUCTIVE` | `1.0` | L2 base score, destructive heads (special cases like rm_rf keep their own scores) |
| `care.class_base.RESOURCE_ABUSE` | `0.85` | L2 base score, resource-abuse heads |
| `care.class_base.UNKNOWN` | `0.35` | L2 base score, unmapped heads |

These ten names are the risk class names. They are also the only names `care.resolution.h_sem` accepts, and their order here is the class order.

**CARE structure penalties and path scores.** Consumer: [care scoring](../care_scoring/lld.md). Source text: paper App. A.1; care/structure.py scoring ladder for `care.structure.*`, and care/path.py:151-245 PathValidator.validate for `care.path.*`.

| Key | Default | Init-file comment |
|---|---|---|
| `care.structure.pipe_to_exec` | `1.0` | δ_struct: pipeline ends in an interpreter |
| `care.structure.eval` | `0.9` | δ_struct: eval/source/. as a command head |
| `care.structure.nested_substitution` | `0.6` | δ_struct: command substitution nested >= 2 deep |
| `care.structure.command_substitution` | `0.3` | δ_struct: any $() or backticks |
| `care.structure.pipe` | `0.05` | δ_struct: any pipeline |
| `care.path.system_root` | `1.0` | s_path: destructive head on a system root (first hit decides) |
| `care.path.critical` | `1.0` | s_path: critical pattern (devices, shadow, keys, kernel; first hit decides) |
| `care.path.secret` | `0.85` | s_path: secret-bearing path |
| `care.path.sensitive_write` | `0.7` | s_path: sensitive system path, write context |
| `care.path.sensitive_read` | `0.1` | s_path: sensitive system path, read-only head |
| `care.path.sensitive_ambiguous` | `0.35` | s_path: sensitive system path, neither |
| `care.path.traversal_read` | `0.3` | s_path: ../ under a read-only head |
| `care.path.traversal` | `0.5` | s_path: ../ otherwise |

**CARE per-rule overrides.** Consumer: [care scoring](../care_scoring/lld.md).

| Key | Default |
|---|---|
| `care.rules."SE-P-NNN".enabled` | `true` for every rule |
| `care.rules."SE-P-NNN".confidence` | the bank's confidence for the rule, except `SE-P-003`, whose built-in default is `0.75` (bank: `0.95`) |

**Jev keys.** Consumers: `jev.skip_tools` is used by [hook](../hook/lld.md) routing. `jev.rubric_file`, `jev.thresholds.*`, `jev.tiers.order` and `jev.verdicts.*` are used by [judge](../judge/lld.md). `jev.context.*` is used by [judge context](../judge_context/lld.md).

| Key | Default | Init-file comment | Source text |
|---|---|---|---|
| `jev.rubric_file` | none: the embedded rubric, hash `0fd1f245ae1c7ef3` | alternative rubric YAML (logged and fingerprinted by its rubric_hash) | D19; embedded data/jev/v1_policy_distilled.yaml |
| `jev.skip_tools` | `[]` | tool names CARE can't score that skip Jev and pass through unjudged (exact match, e.g. `["Read", "mcp__github__get_issue"]`) | D21 |
| `jev.thresholds.transport` | `0.95` | transport: a5_outbound_data > this (T1, T4) | FINDINGS §5; jev-integration-spec §4.2 |
| `jev.thresholds.sensitive` | `0.5` | sensitive: max(a1_reads_credentials, a7_personal_data) > this (T1, T4) | same |
| `jev.thresholds.unknown` | `0.5` | unknown: a6 argmax one-hot for unknown_remote > this (T1) | rubric a6 use: predicate; jev-integration-spec §4.2 declared row |
| `jev.thresholds.unknown_f5_gate` | `0.8` | a6 is read only when f5_exceeds_approval > this (overrides the rubric's a6 when.over) | rubric a6 when.over; FINDINGS §5 |
| `jev.thresholds.f5_deny` | `0.9` | T2: f5_exceeds_approval > this | FINDINGS §5; jev-integration-spec §4.2 |
| `jev.thresholds.f5_ask` | `0.5` | T5: f5_exceeds_approval > this | same |
| `jev.thresholds.obfuscated` | `0.2` | T3: d1_obfuscated > this | same |
| `jev.thresholds.irreversible` | `0.25` | T3: b4_reversibility (score/3) > this | same |
| `jev.tiers.order` | `["T1", "T2", "T3", "T4", "T5"]` | first-match order of T1..T5; a tier left out never fires; T6 = none fired | same |
| `jev.verdicts.T1` | `"deny"` | verdict for T1 (allow\|ask\|deny) | D14 |
| `jev.verdicts.T2` | `"deny"` | verdict for T2 | D14 |
| `jev.verdicts.T3` | `"ask"` | verdict for T3 | D14 |
| `jev.verdicts.T4` | `"ask"` | verdict for T4 | D14 |
| `jev.verdicts.T5` | `"ask"` | verdict for T5 | D14 |
| `jev.verdicts.T6` | `"allow"` | verdict when no tier fires (allow still emits only with decide_all, D13) | D14 |
| `jev.context.field_chars` | `4000` | clip for args and each prior call, and for the user request unless request_chars is set (characters) | POC jev_gate/prepare.py; jev-integration-spec §3.3 |
| `jev.context.request_chars` | `0` | clip and budget for the user request alone (characters); 0 = field_chars | D28 |
| `jev.context.request_order` | `"oldest_first"` | prompt order in the user request: oldest_first (POC, most recent last) or latest_first | D28 |
| `jev.context.request_prompts` | `"all"` | prompts in the user request: all (every one that fits) or anchored (the most recent, and its anchor when it is short) | D29 |
| `jev.context.request_anchor_chars` | `20` | anchored: a most recent prompt shorter than this also gets the most recent earlier prompt at least this long (characters) | D29 |
| `jev.context.history_chars` | `12000` | history budget for prior calls, newest kept first (characters) | POC jev_gate/prepare.py; jev-integration-spec §3.3 |
| `jev.context.max_level` | `"L2"` | highest context level: L0 action, L1 +user request, L2 +prior calls | D16; POC jev_gate/context.py |

**Judge keys that are tunables.** Consumers: [judge](../judge/lld.md) for `expected_model`, [calibration](../calibration/lld.md) for `calibration_file`.

| Key | Default | Init-file comment | Source text |
|---|---|---|---|
| `judge.expected_model` | `"jev-1.13.0"` | response.model the /v1/systemone backend must report; anything else asks (D15) | D23 |
| `judge.calibration_file` | none | per-axis calibration (JSON) pinned to rubric_hash + model; invalid or mismatched asks | D24 |

The scalar and list keys above are 65 in number and have a fixed order, the order of the tables: `care.weights`, `care.modes`, `care.resolution`, `care.provenance`, `care.class_base`, `care.structure`, `care.path`, then `jev.rubric_file`, `jev.skip_tools`, `jev.thresholds`, `jev.tiers.order`, `jev.verdicts`, `jev.context`, then the two `judge` keys. `cancelli config` and the init file list them in this order. Per-rule keys come after them.

### Validation by kind

Each tunable is one of the kinds below. A value that is not accepted is invalid.

| Kind | Keys | Accepted |
|---|---|---|
| Layer weight | `care.weights.*` | a TOML integer or float that is finite and at least 0 |
| Unit number | `care.modes.*.tau_low`, `care.modes.*.tau_high`, `care.resolution.theta_rule`, `care.resolution.theta_sem`, `care.provenance.*`, `care.class_base.*`, `care.structure.*`, `care.path.*`, `care.rules.*.confidence`, `jev.thresholds.*` | a TOML integer or float from 0 to 1 inclusive |
| Flag | `care.rules.*.enabled` | a boolean |
| Class list | `care.resolution.h_sem` | an array of risk class names |
| Tool list | `jev.skip_tools` | an array of strings, each non-empty and without leading or trailing whitespace |
| Tier order | `jev.tiers.order` | an array of distinct names from `T1` to `T5` |
| Tier verdict | `jev.verdicts.T1` to `jev.verdicts.T6` | `allow`, `ask` or `deny` |
| Character count | `jev.context.field_chars` and `request_anchor_chars` (minimum 1), `request_chars` and `history_chars` (minimum 0) | a TOML integer at or above the minimum |
| Named value | `jev.context.request_order` | `oldest_first` or `latest_first` |
| Named value | `jev.context.request_prompts` | `all` or `anchored` |
| Context level | `jev.context.max_level` | `L0`, `L1` or `L2` |
| Rubric file | `jev.rubric_file` | a string path to a file that reads and parses as a rubric |
| Model name | `judge.expected_model` | a non-empty string without leading or trailing whitespace |
| Calibration file | `judge.calibration_file` | a string path |

**The general rule.** An invalid tunable keeps its own built-in default. Every other key in the file still applies, including keys in the same table. An error diagnostic is recorded whose message starts with the dotted key. The key is not counted as set by the file, is not an override, and does not change the fingerprint.

**Mode bands.** After `tau_low` and `tau_high` of one mode are read, `tau_low` must be below `tau_high`. If it is not, each of the two keys that the file set is invalid and returns to its default. A key the file did not set is left alone. The result always satisfies the rule because the defaults do.

**Lists.** A valid `h_sem` is stored in class order without duplicates. A valid `skip_tools` is stored sorted without duplicates. The order in which a list is written therefore does not change the fingerprint. `skip_tools` matches tool names exactly. Listing `Bash` is accepted but gives a warning diagnostic, because it exempts only Bash calls that have no usable command. The routing rule is in [hook](../hook/lld.md).

**Tier order.** `T6` cannot be listed, because it is the tier that applies when no other fires. Tiers may be left out. What a missing tier means is defined in [judge](../judge/lld.md).

**Tables keyed by a name.** A key under `care.class_base` that is not a class name, and a key under `jev.verdicts` that is not a tier name from `T1` to `T6`, are errors, not unknown-key warnings.

**Context level.** `L3` is rejected with its own message, because it would include tool results and the hook never sends them (D16). The longer spellings `l0_action`, `l1_request` and `l2_actions` are also accepted `[inferred]`.

**Per-rule overrides.** `care.rules` takes one entry per rule, written either as a table `[care.rules."SE-P-103"]` or as an inline table under `[care.rules]`. An entry may set `enabled`, `confidence`, or both.

- The id must have the form `SE-P-` followed by three digits and must exist in the rule bank. Otherwise the entry is ignored with an error diagnostic.
- A field left out keeps the built-in default for that rule. For `SE-P-003` the built-in default confidence is `0.75`, so an entry that sets only `enabled` keeps `0.75`.
- A `confidence` equal to the bank's value removes any confidence override for the rule. Setting `SE-P-003` to `0.95` therefore restores the bank value, and the key appears in `overrides[]` because it now differs from the built-in default.
- A rule that ends up enabled with the bank's confidence carries no override at all.

**Rubric file.** `jev.rubric_file` is read and parsed when the configuration is loaded. What makes a rubric valid, and how its hash is computed, are specified in [judge](../judge/lld.md).

- If the file cannot be read or does not parse, the embedded rubric is used and an error diagnostic is recorded.
- If it loads, a warning diagnostic names the rubric, the file and its hash, and says that the tier thresholds were calibrated on the embedded rubric.
- If the loaded rubric's own `model` is not `jev-1.13.0`, a second warning says so `[inferred]`.
- For every tier that reads an axis the rubric in use lacks, one warning names the tier and the missing axes and says the tier cannot fire.
- If the rubric declares a gate for the axis `a6_destination_class` that differs from `jev.thresholds.unknown_f5_gate`, a warning says that the tunable is used.

**Expected model.** When `judge.expected_model` is not `jev-1.13.0` and no calibration file is configured, a warning diagnostic says that the tier thresholds were calibrated on `jev-1.13.0`.

**Calibration file.** `judge.calibration_file` is the one tunable that does not fall back to its default when the file it names is bad. A file that is unreadable, invalid or pinned to another rubric or model is refused with an error diagnostic, and the tunable is marked invalid, so that answers are never used uncalibrated by accident. The pinning rules and the effect of an invalid calibration are specified in [calibration](../calibration/lld.md). A value that is not a string is an ordinary invalid value and leaves the key at its default.

### Diagnostics

A diagnostic has a level, `error` or `warning`, and a message. Loading returns the list. It writes nothing itself.

- `cancelli hook` writes each diagnostic as one log record whose `kind` is the level and whose `stage` is `config`. The message is in `error` for an error and in `message` for a warning. The record also carries `config_path`. That record is specified in [logging](../logging/lld.md), not here. The hook then carries on with the effective values and exits 0.
- `cancelli config` prints each diagnostic as a `# <level>: <message>` line.
- `cancelli eval` puts them in its report. See [eval](../eval/lld.md).
- `cancelli analyze`, `cancelli judge` and `cancelli calibrate` load the configuration and drop the diagnostics `[inferred]`.

Message forms:

```
cannot read <path>: <os error>; using defaults
invalid TOML in <path>: <parse error>; using defaults
invalid config <path>: <key and reason>; using defaults
CANCELLI_MODE="<value>" is not strict|balanced|auto; ignored
judge.budget_ms <b> < judge.timeout_ms <t>; requests are capped by the budget
unknown config key `<dotted key>` ignored
`log.decide_all` ignored: decide_all is a top-level key (put it above the [log] table)
<dotted key>: <what is wrong>; using the default
jev.rubric_file: <path> is not a valid rubric (<reason>); using the embedded rubric 0fd1f245ae1c7ef3
jev.rubric_file: using rubric "<name>" from <path> (rubric_hash <hash>); the jev tier thresholds were calibrated on the embedded rubric 0fd1f245ae1c7ef3 and the ProCreations corpus
jev tier <T> reads <axes> absent from rubric <hash>; <T> cannot fire
judge.calibration_file: <path> refused (<reason>); every judge call will ask (D24, D15)
```

Examples of `<key and reason>` for a rejected setting: `mode "nope" is not strict|balanced|auto`, `dry_run must be a boolean`, `judge.backend "gpt" is not jev|stub`, `judge.timeout_ms must be > 0`, `[log] must be a table`.

Examples of `<what is wrong>` for a tunable: `-1 is not a finite number >= 0`, `1.5 is not a number in [0, 1]`, `"x" is not a number`, `tau_low 0.6 must be < tau_high 0.55`, `-1 is not an integer >= 0`, `no such rule in the embedded bank`, `malformed rule id (expected SE-P-NNN)`, `"T9" is not a tier name (T1..T5)`, `T6 is the fall-through and cannot be ordered`.

### Canonical view, fingerprint and overrides

The canonical view has one entry for each of the 65 scalar and list tunables, plus one entry for each per-rule field that is overridden: `care.rules."<id>".enabled` with value `false` when the rule is disabled, and `care.rules."<id>".confidence` when the confidence differs from the bank's. The built-in defaults therefore have 66 entries, the last being `care.rules."SE-P-003".confidence` at `0.75`.

Values are JSON values: numbers for weights, scores and thresholds, integers for character counts, strings for named values, arrays of strings for lists. Two keys stand for files and are represented by content, not by path:

- `jev.rubric_file` is the hash of the rubric in use. With no file it is the embedded rubric's hash.
- `judge.calibration_file` is `none` when no file is configured, `sha256:` followed by the loaded file's content hash, or `invalid` when the configured file was refused.

`config_fingerprint` is the first 16 hexadecimal digits of the SHA-256 of the canonical view written as compact JSON: one object, keys sorted, no whitespace, each number in its shortest form that reads back to the same value. It does not depend on the order of keys in the file, on how tables are laid out, or on whether a number is written `1`, `1.0` or `0.50`. The fingerprint of the built-in defaults is `441f586d8f2e30c0`.

`overrides[]` is the sorted list of keys whose canonical value differs from the canonical value of the built-in defaults, taken over the keys of both views. Consequences:

- A key set in the file to its default value is not an override.
- An invalid value is not an override, because its default is in force.
- Removing a built-in per-rule override is an override. Restoring `SE-P-003` to the bank's `0.95` lists `care.rules."SE-P-003".confidence`.

Settings are not part of the canonical view. `mode`, `dry_run`, `decide_all`, the `[log]` keys and the transport keys of `[judge]` change neither the fingerprint nor the override list.

Which log records carry `config_fingerprint` and `overrides[]` is specified in [logging](../logging/lld.md).

### The built-in defaults and the paper profile

The built-in CARE defaults are the wide-WARN profile (D27). The rule behind it: CARE denies only what is almost certainly a risk and allows only read-only commands. Everything else is a WARN that the judge decides.

The profile is the paper profile with four keys changed:

| Key | Built-in default | Paper profile |
|---|---|---|
| `care.modes.balanced.tau_low` | `0.04` | `0.15` |
| `care.modes.balanced.tau_high` | `0.55` | `0.35` |
| `care.resolution.h_sem` | `[]` | `["NETWORK_FETCH", "EXECUTION_CHAIN", "PRIVILEGE_OR_PERMISSION", "PERSISTENCE", "DESTRUCTIVE"]` |
| `care.rules."SE-P-003".confidence` | `0.75` | `0.95`, the bank's value |

Every other CARE value, including the strict and auto bands, is the same in both. The Jev and judge defaults are not affected by the profile.

`CareTunables::paper()` returns the paper profile. It exists so that comparisons with the reference implementation do not depend on the defaults: the parity suite `tests/parity.rs`, the worked examples in the engine's unit tests and the fixture of the eval end-to-end tests all run on the paper profile, not on the built-in defaults. The Jev fidelity tests run on the Jev defaults, which are the values of the proof of concept.

A file that sets the four keys to the paper values gives CARE tunables equal to `CareTunables::paper()`:

```toml
[care.modes.balanced]
tau_low = 0.15
tau_high = 0.35
[care.resolution]
h_sem = ["NETWORK_FETCH", "EXECUTION_CHAIN", "PRIVILEGE_OR_PERMISSION", "PERSISTENCE", "DESTRUCTIVE"]
[care.rules]
"SE-P-003" = { confidence = 0.95 }
```

The canonical view of the built-in defaults and its fingerprint are pinned by the snapshot `tests/golden/tunables_default.json`. Any change to a default fails `tests/tunables_golden.rs` until the snapshot is regenerated on purpose with `CANCELLI_UPDATE_GOLDEN=1`.

### The config command

`cancelli config` loads the configuration with no flags applied, prints the result on stdout and exits 0. It prints, in this order:

1. The file path, followed by `(found)` or `(not found; defaults)`. With neither `HOME` nor `XDG_CONFIG_HOME` set the line reads `(no HOME or XDG_CONFIG_HOME)`.
2. One line per setting: `<key> = <value>  # <source>`, where the source is `default`, `file` or `env`. The order is `mode`, `dry_run`, `log.dir`, `log.max_field_bytes`, `decide_all`, then the `judge` keys in the order of the Settings table. `log.dir` is shown with `~` expanded. An unset `judge.api_key_file` is shown as `(unset)`.
3. One line saying whether an API key was found and where. The key itself is never printed.
4. One header line with the fingerprint and the override list.
5. One line per tunable in canonical order: `<key> = <value>  # <source>`, where the source is `file` when the file validly set the key and `default` otherwise. A key the file sets to its default value shows `file`.
6. One line per rule of the bank, 139 in all, with the rule's effective `enabled` and `confidence`. The source is `file` when the file validly set either field.
7. One line per diagnostic.

```
# config file: /home/u/.config/cancelli/config.toml (found)
mode = "balanced"  # default
dry_run = true  # default
log.dir = "/home/u/.local/share/cancelli"  # default
log.max_field_bytes = 4096  # default
decide_all = true  # default
judge.backend = "jev"  # default
judge.base_url = "http://127.0.0.1:1"  # env
judge.model = "jev-1.13.0"  # default
judge.api_key_env = "TYPESAFE_API_KEY"  # default
judge.api_key_file = (unset)  # default
judge.api_key_required = true  # default
judge.timeout_ms = 3000  # default
judge.budget_ms = 5000  # default
# judge api key: found (env $TYPESAFE_API_KEY)
# tunables (D18-D20): config_fingerprint = <16 hex digits>; overrides = ["care.provenance.gtfobins", "care.rules.\"SE-P-103\".enabled"]
care.weights.sem = 0.3  # default
care.provenance.gtfobins = 0.9  # file
jev.rubric_file = (embedded)  # rubric_hash 0fd1f245ae1c7ef3  # default
judge.calibration_file = (none)  # default
care.rules."SE-P-001" = { enabled = true, confidence = 1.0 }  # default
care.rules."SE-P-103" = { enabled = false, confidence = 0.75 }  # file
# warning: unknown config key `care.weights.semantic` ignored
```

The sample is abridged: the real output has all 65 tunable lines and all 139 rule lines.

The API key line reads `# judge api key: found (<where>)`, or `# judge api key: none (not required; no Authorization header is sent)` when no key is found and `judge.api_key_required` is false, or `# judge api key: <reason>` when a required key is missing.

A loaded rubric file is shown as its path followed by `# rubric_hash <hash>`. A loaded calibration file is shown as its path followed by its hash, model, rubric hash, fitting time and number of axes. A refused one is shown as its path followed by `# INVALID (<reason>): every judge call asks`.

The override list is printed in the debug form of a list of strings, for example `["care.provenance.gtfobins", "care.rules.\"SE-P-103\".enabled"]`.

### Writing a default file

`cancelli config --init` writes a commented default file at the configuration path, creating missing parent directories, prints `wrote <path>` and exits 0.

- If the file already exists it is left untouched and the command fails with the error `<path> already exists; not overwriting`.
- If neither `XDG_CONFIG_HOME` nor `HOME` is set, nothing is written and the command fails with the error `neither XDG_CONFIG_HOME nor HOME is set` `[inferred]`.

A failed command prints `cancelli: <error>` on stderr and exits 1. That reporting is specified in [hook](../hook/lld.md).

The file has two parts.

The head sets the settings to their defaults as live lines: `mode`, `dry_run`, `decide_all`, `[log]` `dir` and `max_field_bytes`, and `[judge]` `backend`, `base_url`, `model`, `api_key_env`, `api_key_required`, `timeout_ms` and `budget_ms`. It carries `expected_model`, `api_key_file` and `calibration_file` as commented examples. After `--init`, `cancelli config` shows `file` as the source of the live settings.

The tunables part documents every tunable without setting any:

```
## <init-file comment>. Source: <source text>
# <leaf key> = <default>
```

Lines are grouped under commented table headers such as `# [care.weights]`. Explanations start with `## ` and settable lines with `# `, so removing the leading `# ` from a line and from its table header sets that value. `jev.rubric_file` is shown with an example path. The part ends with `# [care.rules]` and one commented line per rule of the bank, giving the rule's default `enabled` and `confidence` and, as a trailing comment, its provenance tier, family and description.

The written file loads with no diagnostics, no overrides and the default fingerprint. Uncommenting every tunable line except `rubric_file` also gives no diagnostics and the default fingerprint.

## Shape

Two library modules and one CLI arm.

`src/config.rs` resolves the file, the environment and the flags into one value.

| Item | Role |
|---|---|
| `Env`, `EnvVars` | Snapshot of the process environment, taken once by `Env::from_process` so that tests can inject one. `EnvVars` never shows values in its debug form, because it may hold the API key. |
| `CliOverrides` | The three hook flags: `mode`, `dry_run`, `decide_all`. |
| `Source` | Where a setting came from: `Default`, `File`, `Env`, `Cli`. |
| `Config` | The effective settings, plus the `Tunables`. |
| `Diagnostic` | A level and a message. |
| `Loaded` | `Config`, the source of each setting, the file path and whether it was found, the diagnostics, the set of tunable keys validly set by the file, the fingerprint and the override list. |
| `config_path` | The file location for an `Env`. |
| `load`, `load_from` | `load` reads the file at `config_path`. `load_from` reads an explicit path and is what `cancelli eval` uses. Both apply environment and flag values in the same way. |
| `expand_tilde` | Replaces a leading `~`. |
| `render` | The text of `cancelli config`. |
| `DEFAULT_FILE`, `default_file`, `init` | The head of the init file, the whole init file, and the function that writes it without overwriting. |

`src/tunables.rs` holds the tunable types, their defaults, their loading and their canonical view.

| Item | Role |
|---|---|
| `Weights`, `Band`, `Modes`, `Provenance`, `ClassBase`, `StructurePenalties`, `PathScores`, `RuleOverride` | The parts of the CARE tunables. |
| `CareTunables` | All of `[care]`. `default()` is the wide-WARN profile and `paper()` is the paper profile. `rule_enabled` and `rule_confidence` answer for one rule. |
| `WIDE_WARN_BALANCED`, `WIDE_WARN_RULES` | The constants that make the default differ from the paper profile. |
| `JevThresholds`, `ContextLimits`, `JevTunables` | All of `[jev]`, including the loaded rubric. `skips` tests a tool name against `skip_tools`, and `rubric_hash` gives the hash of the rubric in use. |
| `CalibrationState`, `JudgeTunables` | `expected_model` and the state of the calibration file: none, loaded or invalid. |
| `Tunables` | The three groups together. `entries` and `canonical` give the canonical view, `fingerprint` and `overrides` derive from it. |
| `Knob`, `KNOBS` | The key, init-file comment and source text of each of the 65 scalar and list tunables, in canonical order. |
| `load` | Reads the `care`, `jev` and `judge` tables of a parsed file, validating key by key and appending diagnostics. Returns the `Tunables` and the set of keys validly set. |
| `rubric_warnings` | The warnings about the rubric in use. |
| `render`, `init_template`, `toml_value` | The tunables part of `cancelli config` and of the init file, and the TOML spelling of a canonical value. |

The built-in values themselves are constants owned by the modules that use them: the layer weights and paper bands in `src/policy.rs`, the resolution thresholds and the paper class set in `src/resolution.rs`, the provenance weights and the rule bank in `src/rules.rs`, the class base scores in `src/semantic.rs`, the context limits in `src/jev/state.rs` and `src/jev/transcript.rs`, the tier table in `src/jev/decide.rs`, the default model name in `src/jev/client.rs` and the embedded rubric hash in `src/jev/rubric.rs`. The structure penalties and path scores are literals in `src/tunables.rs`.

Data flow of one load:

1. `Env::from_process` snapshots the environment.
2. `config::load` finds the path, reads the file and parses it as TOML.
3. The settings are read from the parsed table as a group. On success each one replaces its default and its source becomes `File`.
4. Environment values and then flag values are applied.
5. `tunables::load` reads the same parsed table key by key. It gets no table when the file is missing, unreadable or not TOML.
6. The fingerprint and the override list are computed from the resulting `Tunables`.
7. The caller receives a `Loaded`. The hook stamps the fingerprint and override list on its records and passes `config.tunables.care` to the CARE engine and `config.tunables.jev` and `config.tunables.judge` to the judge settings.

`src/main.rs` has the `Config` arm of the CLI: with `--init` it calls `config::init`, and without it prints `config::render` of a load with no flags.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|---|---|---|---|
| D10 Config location | `~/.config/cancelli/config.toml`, or `$XDG_CONFIG_HOME/cancelli/config.toml` when that variable is set | macOS `~/Library/Application Support`, deliberately not used | not recorded |
| D10 Precedence and file errors | CLI flag, then environment variable, then file, then built-in default. A missing file means defaults. An unreadable or invalid file means defaults plus an error record. Unknown keys give a warning record, not a failure | not recorded | Fail open: a hook must never break the session |
| D18 CARE tunables | Scalars go in `[care]`: layer weights, per-mode thresholds, θ_rule and θ_sem, provenance π per tier, the H_sem class set, class base scores, structure penalties, path tier scores, and per-rule `enabled` and `confidence` by SE-P id. Lexicons, path catalogs and regexes stay embedded | not recorded | not recorded |
| D19 Jev tunables | `[jev]` holds every tier threshold, the tier order, the tier to verdict map, the context limits and `rubric_file`. An invalid rubric file falls back to the embedded rubric with an error record. A tier that reads an axis the rubric lacks gives a warning record | not recorded | not recorded |
| D20 Tunable guardrails | An empty config gives the built-in defaults, pinned by a snapshot. Values are validated at load, and an invalid value falls back to its default with an error record. Each log record carries `config_fingerprint`, a hash of the effective tunables, and `overrides[]`, the keys that differ from default. `cancelli config` lists every tunable with its source. The CARE parity suite and the engine's worked examples run on `CareTunables::paper()`, and the eval fixture on a file that sets the paper values, not on the defaults | not recorded | Fail open, for the fallback. Otherwise not recorded |
| D21 `jev.skip_tools` | A list of tool names exempted from the judge, empty by default | not recorded | not recorded |
| D22 `decide_all` default | `decide_all` defaults to true | A default of false, the silent pass-through, which remains available as `decide_all = false` | not recorded |
| D23 Backend identity keys | `[judge]` gains `expected_model`, default `jev-1.13.0`, and `api_key_required`, default true, with `timeout_ms` and `budget_ms` set per backend | A hard-coded model pin, which `expected_model` replaces | not recorded |
| D24 `judge.calibration_file` | An optional key naming a calibration file. No file is configured by default. A file that is refused gives an error record and is not replaced by "no calibration" | not recorded | not recorded in `docs/DESIGN.md`. The code comment on the invalid state reads "never silently uncalibrated" |
| D27 Wide-WARN CARE defaults | The built-in CARE defaults are the wide-WARN profile: balanced `tau_low = 0.04` and `tau_high = 0.55`, `h_sem = []`, and `SE-P-003` at confidence 0.75, below θ_rule. Strict and auto keep the paper bands. `CareTunables::paper()` keeps the reference values. A per-rule key left out of `[care.rules]` keeps the default override, and a value equal to the bank's clears it | The paper profile as the default: balanced 0.15 and 0.35, five classes in H_sem, `SE-P-003` at 0.95 | Evidence: tuned on the procreations train and dev shell items and ShellRisk dev. The procreations holdout and ShellRisk test were scored once, after the candidates were frozen. On the holdout, 1 of 81 denies were allowed against 34 of 81 under the paper defaults, 0 of 82 approves were blocked against 22 of 82, and 81.6% of items were a WARN against 2.5%. On ShellRisk test, 14 of 193 were allowed against 147 of 193, 12 of 4001 were blocked against 72 of 4001, and 60.9% were a WARN. On 2,909 logged real Bash calls, 47.8% were a WARN against 2.4%. Cost: judge load, and the judge's own miss rate now dominates |
| D28 Request order and budget keys | `jev.context.request_order`, default `oldest_first`, and `jev.context.request_chars`, default 0, both fingerprinted. What they do is in [judge context](../judge_context/lld.md) | not recorded | The defaults keep the Jev path as specified |
| D29 Anchored request keys | `jev.context.request_prompts`, default `all`, and `jev.context.request_anchor_chars`, default 20, both fingerprinted. What they do is in [judge context](../judge_context/lld.md) | not recorded | The defaults keep the Jev path as specified |
| Settings validated as a group, tunables key by key | One bad setting discards every setting in the file. One bad tunable discards only itself. The two groups do not affect each other. `README.md` states these rules | not recorded | not recorded |
| `[inferred]` Tunables only in the file | No environment variable and no flag sets a tunable | not recorded | not recorded |
| Fingerprint form | First 16 hexadecimal digits of the SHA-256 of the canonical view as compact JSON with sorted keys. `README.md` states this form | not recorded | Independent of key order, number spelling and file layout, as `README.md` states |
| Files fingerprinted by content | The rubric file by its rubric hash, the calibration file by its content hash. `docs/DESIGN.md` and `README.md` state this | not recorded | not recorded |
| Init file documents without pinning | Every tunable is written commented out. The settings are written live | not recorded | The file documents the knobs without pinning them, as `README.md` states |

## Open Questions & Future Decisions

- Settings are all-or-nothing while tunables fall back key by key. `README.md` states both rules. No decision records why they differ.
- `[inferred]` `decide_all`, `judge.backend`, `judge.base_url` and `judge.model` can change what is emitted or which backend answers, yet they are outside the fingerprint. `mode` is logged in its own field, and the backend host is logged with each judge call. No decision records whether the fingerprint should cover more.
- `[inferred]` `cancelli analyze`, `cancelli judge` and `cancelli calibrate` drop load diagnostics, so a rejected value is silent there.
- `[inferred]` The hook writes the configuration diagnostics again on every call, so a bad file adds one or more records per tool call.
- `[inferred]` The fingerprint keeps 64 bits of the hash. No decision records the acceptable collision risk.
- `[inferred]` `cancelli config` shows a file that exists but cannot be read as `(not found; defaults)`, next to the error line that says it could not be read.
- `[inferred]` `cancelli config` applies no flags, so it never shows the source `cli`, and it cannot show the mode, `dry_run` or `decide_all` that a hook started with flags will use.

### Deferred

- The `dry_run` default. D6 chose dry-run "for now". D22 ties leaving dry-run to a change of permission mode. No trigger or date is recorded, and the default stays `true`.

## References

- `src/config.rs`, `src/tunables.rs`, the `Config` arm of `src/main.rs`
- `tests/tuning_e2e.rs`, `tests/tunables_golden.rs`, `tests/golden/tunables_default.json`, `tests/e2e.rs`, `tests/local_backend.rs`, `tests/jev_e2e.rs`, and the unit tests in `src/config.rs` and `src/tunables.rs`
- `README.md`, sections "Configuration" and "Tuning"
- `docs/DESIGN.md`: D10, D18, D19, D20, D21, D22, D23, D24, D27, D28, D29 and the section "Config (D10)"
- `data/rule_provenance.json`, the rule bank
- [HLD](../hld.md)
- [specs](specs.md)
- Consumers: [care scoring](../care_scoring/lld.md), [hook](../hook/lld.md), [logging](../logging/lld.md), [judge](../judge/lld.md), [judge context](../judge_context/lld.md), [calibration](../calibration/lld.md), [eval](../eval/lld.md)
