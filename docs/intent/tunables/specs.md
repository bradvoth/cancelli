---
type: EARS Specification
title: Configuration and tunables
description: EARS specifications for the configuration file location, source precedence, file errors, tunable validation and fallback, load diagnostics, the fingerprint and override list, the built-in defaults, and the config command.
tags: [lid, specs, tunables]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: tunables
x-lid-prefix: CFG
---

# Configuration and tunables — specs

Design: [Configuration and tunables](lld.md). The terms setting, tunable, diagnostic, canonical view, fingerprint, override, rule bank, paper profile and wide-WARN profile are used here as that document defines them. Its tables list every key with its kind, range and default. The specs below state one rule per kind of value and do not repeat the keys.

## Location of the file

- [x] **CFG-001**: While `XDG_CONFIG_HOME` is set, cancelli shall read its configuration from `$XDG_CONFIG_HOME/cancelli/config.toml`.
- [x] **CFG-002**: While `XDG_CONFIG_HOME` is not set and `HOME` is set, cancelli shall read its configuration from `$HOME/.config/cancelli/config.toml`.
- [ ] **CFG-003**: While neither `XDG_CONFIG_HOME` nor `HOME` is set, cancelli shall read no configuration file and use the built-in default of every setting and tunable.
- [ ] **CFG-004**: When `HOME`, `XDG_CONFIG_HOME`, `CANCELLI_LOG_DIR`, `CANCELLI_MODE` or `TYPESAFE_BASE_URL` is set to an empty string, cancelli shall treat that variable as not set.

## Reading the file

- [x] **CFG-005**: When the configuration file does not exist, cancelli shall use the built-in default of every setting and tunable and produce no diagnostic.
- [ ] **CFG-006**: If the configuration file exists but cannot be read, then cancelli shall use the built-in default of every setting and tunable and produce one error diagnostic of the form `cannot read <path>: <os error>; using defaults`.
- [x] **CFG-007**: If the configuration file is not valid TOML, then cancelli shall use the built-in default of every setting and tunable and produce one error diagnostic of the form `invalid TOML in <path>: <parse error>; using defaults`.
- [x] **CFG-008**: If a setting in the file has the wrong type or a value outside its allowed set, then cancelli shall keep that setting at its default and produce one error diagnostic of the form `invalid config <path>: <key and reason>; using defaults`.
- [ ] **CFG-009**: If a setting in the file is rejected, then cancelli shall take no other setting from that file.
- [ ] **CFG-010**: If a setting in the file is rejected, then cancelli shall still apply every valid tunable of that file.
- [x] **CFG-011**: If a tunable in the file is invalid, then cancelli shall still apply every valid setting of that file.
- [x] **CFG-012**: If the file holds a key cancelli does not know, then cancelli shall ignore that key and produce one warning diagnostic that names the key by its dotted path.
- [x] **CFG-013**: If `decide_all` is written inside the `[log]` table, then cancelli shall ignore it and produce a warning diagnostic saying that `decide_all` is a top-level key.

## Sources and precedence

- [x] **CFG-014**: While no flag, environment variable or file sets a setting, cancelli shall use the default that the design's Settings table lists for it.
- [x] **CFG-015**: When `CANCELLI_MODE` is `strict`, `balanced` or `auto`, cancelli shall use that mode in place of the file's `mode`.
- [x] **CFG-016**: When a command is given a mode flag while `CANCELLI_MODE` is set, cancelli shall use the flag's mode.
- [ ] **CFG-017**: If `CANCELLI_MODE` holds a value other than `strict`, `balanced` or `auto`, then cancelli shall keep the mode of the file or the default and produce a warning diagnostic.
- [x] **CFG-018**: When `TYPESAFE_BASE_URL` is set, cancelli shall use its value for `judge.base_url` in place of the value in the file.
- [ ] **CFG-019**: If the settings of the file are rejected, or the file cannot be read or parsed, then cancelli shall still apply the values given by environment variables and flags.
- [x] **CFG-020**: When the value of `judge.api_key_file`, `jev.rubric_file` or `judge.calibration_file` is `~` alone or starts with `~/`, cancelli shall replace the `~` with the value of `HOME`.
- [x] **CFG-021**: While `judge.api_key_file` is not set, when a file named `jev_api_key` exists next to the configuration file, cancelli shall use that file as `judge.api_key_file`.
- [ ] **CFG-022**: If `judge.budget_ms` is smaller than `judge.timeout_ms`, then cancelli shall keep both values and produce a warning diagnostic.

## Tunable validation

In this group and the next, "reject" means the handling that CFG-023 and CFG-024 define.

- [x] **CFG-023**: If a tunable in the file is rejected, then cancelli shall keep that key at its built-in default, apply every other key of the file, and produce an error diagnostic of the form `<dotted key>: <what is wrong>; using the default`.
- [x] **CFG-024**: If a tunable in the file is rejected, then cancelli shall leave the key out of `overrides[]` and compute `config_fingerprint` as if the key were absent from the file.
- [x] **CFG-025**: If a `care.weights` value is not a TOML integer or float that is finite and at least 0, then cancelli shall reject it.
- [ ] **CFG-026**: If a tunable of the kind unit number is not a TOML integer or float from 0 to 1 inclusive, then cancelli shall reject it.
- [x] **CFG-027**: If `tau_low` is not below `tau_high` for a mode once both keys are read, then cancelli shall reject each of the two keys that the file set and leave a key that the file did not set at its default.
- [ ] **CFG-028**: If `care.resolution.h_sem` is not an array of risk class names, then cancelli shall reject it.
- [ ] **CFG-029**: If a key under `care.class_base` is not a risk class name, then cancelli shall produce an error diagnostic that starts with `care.class_base.` and that key, and apply the other keys of the table.
- [x] **CFG-030**: If an entry under `care.rules` has an id that is not `SE-P-` followed by three digits, or an id that is not in the rule bank, then cancelli shall ignore the entry and produce an error diagnostic that starts with the entry's dotted key.
- [x] **CFG-031**: When a `care.rules` entry leaves out `enabled` or `confidence`, cancelli shall keep the built-in default of that field for the rule, including a built-in default that differs from the rule bank's value.
- [x] **CFG-032**: When a `care.rules` entry sets `confidence` to the rule bank's value for the rule, cancelli shall use the bank's value and hold no confidence override for the rule.
- [x] **CFG-033**: If `jev.skip_tools` is not an array of strings that are each non-empty and free of leading and trailing whitespace, then cancelli shall reject it.
- [x] **CFG-034**: When `care.resolution.h_sem` or `jev.skip_tools` is valid, cancelli shall store its items without duplicates in a fixed order, so that the order and repetition of the items in the file change neither the effective value nor `config_fingerprint`.
- [x] **CFG-035**: When `jev.skip_tools` lists `Bash`, cancelli shall accept the list and produce a warning diagnostic.
- [x] **CFG-036**: If `jev.tiers.order` is not an array of distinct tier names from `T1` to `T5`, then cancelli shall reject it.
- [x] **CFG-037**: If a key under `jev.verdicts` is not a tier name from `T1` to `T6`, then cancelli shall produce an error diagnostic that starts with `jev.verdicts.` and that key, and apply the other keys of the table.
- [ ] **CFG-038**: If a `jev.verdicts` value is not `allow`, `ask` or `deny`, then cancelli shall reject that key.
- [x] **CFG-039**: If a tunable of the kind character count is not a TOML integer at or above its minimum, then cancelli shall reject it.
- [x] **CFG-040**: If `jev.context.request_order` is not `oldest_first` or `latest_first`, or `jev.context.request_prompts` is not `all` or `anchored`, then cancelli shall reject it.
- [ ] **CFG-041**: If `jev.context.max_level` is not `L0`, `L1` or `L2`, then cancelli shall reject it.
- [x] **CFG-042**: If `judge.expected_model` is not a non-empty string free of leading and trailing whitespace, then cancelli shall reject it.
- [ ] **CFG-043**: When `judge.expected_model` is not `jev-1.13.0` and no calibration file is configured, cancelli shall produce a warning diagnostic saying that the tier thresholds were calibrated on `jev-1.13.0`.

## Rubric and calibration files

- [x] **CFG-044**: If the file named by `jev.rubric_file` cannot be read or is not a valid rubric, then cancelli shall use the embedded rubric and produce an error diagnostic that starts with `jev.rubric_file`.
- [x] **CFG-045**: When the file named by `jev.rubric_file` loads as a rubric, cancelli shall use that rubric and produce a warning diagnostic that names the file and the rubric's hash.
- [x] **CFG-046**: When a tier reads an axis that the rubric in use lacks, cancelli shall produce one warning diagnostic for that tier of the form `jev tier <T> reads <axes> absent from rubric <hash>; <T> cannot fire`.
- [ ] **CFG-047**: When the loaded rubric declares a gate for the axis `a6_destination_class` that differs from `jev.thresholds.unknown_f5_gate`, cancelli shall produce a warning diagnostic saying that the tunable is used.
- [ ] **CFG-048**: When the loaded rubric names a model other than `jev-1.13.0`, cancelli shall produce a warning diagnostic naming the rubric's model.
- [x] **CFG-049**: If the file named by `judge.calibration_file` is refused, then cancelli shall mark the tunable invalid instead of using no calibration, and produce an error diagnostic that starts with `judge.calibration_file` and gives the reason.

## Failing open

- [x] **CFG-050**: If loading the configuration gives an error diagnostic, then `cancelli hook` shall still handle the call with the effective values and exit with status 0.

## Fingerprint and overrides

- [x] **CFG-051**: cancelli shall compute `config_fingerprint` as the first 16 hexadecimal digits of the SHA-256 of the canonical view written as one compact JSON object with sorted keys.
- [x] **CFG-052**: When two files set the same tunable values, cancelli shall give them the same `config_fingerprint`, whatever the order of their keys, the layout of their tables and the spelling of their numbers.
- [x] **CFG-053**: cancelli shall set `overrides[]` to the sorted list of the tunable keys whose effective value differs from the built-in default.
- [x] **CFG-054**: When the file sets a tunable to its built-in default value, cancelli shall leave the key out of `overrides[]` and leave `config_fingerprint` unchanged.
- [x] **CFG-055**: When the file sets a per-rule field that has a built-in override back to the rule bank's value, cancelli shall list that per-rule key in `overrides[]`.
- [x] **CFG-056**: When the file sets a setting to a value other than its default, cancelli shall leave that setting out of `overrides[]`.
- [ ] **CFG-057**: When the file sets a setting to a value other than its default, cancelli shall leave `config_fingerprint` unchanged.
- [x] **CFG-058**: cancelli shall represent `jev.rubric_file` in the canonical view by the hash of the rubric in use, which is the embedded rubric's hash when no rubric file is loaded.
- [ ] **CFG-059**: cancelli shall represent `judge.calibration_file` in the canonical view as `none` when no file is configured, as `sha256:` followed by the file's content hash when a file is loaded, and as `invalid` when the configured file was refused.

## Built-in defaults

- [x] **CFG-060**: While the file sets no tunable, cancelli shall use the built-in default that the design lists for every tunable, which gives the `config_fingerprint` `441f586d8f2e30c0` and an empty `overrides[]`.
- [x] **CFG-061**: cancelli shall make the built-in CARE defaults equal to the paper profile except for `care.modes.balanced.tau_low` at 0.04, `care.modes.balanced.tau_high` at 0.55, an empty `care.resolution.h_sem`, and `care.rules."SE-P-003".confidence` at 0.75.
- [x] **CFG-062**: cancelli shall keep the paper profile available as `CareTunables::paper()`, with the balanced band at 0.15 and 0.35, five classes in `h_sem` and no per-rule override, whatever the built-in defaults are.
- [x] **CFG-063**: When the file sets the four keys in which the built-in defaults differ from the paper profile to their paper values, cancelli shall produce CARE tunables equal to `CareTunables::paper()`.

## The config command

- [x] **CFG-064**: When `cancelli config` is run, cancelli shall print the configuration file path followed by `(found)` when the file was read and `(not found; defaults)` when it was not, and exit with status 0.
- [x] **CFG-065**: When `cancelli config` is run, cancelli shall print one line per setting of the form `<key> = <value>  # <source>`, where the source is `default`, `file` or `env`.
- [x] **CFG-066**: When `cancelli config` is run, cancelli shall print whether an API key was found and where it was found, and shall not print the key.
- [x] **CFG-067**: When `cancelli config` is run, cancelli shall print a header line holding `config_fingerprint` and `overrides[]`, followed by one line per tunable in canonical order of the form `<key> = <value>  # <source>`, where the source is `file` when the file validly set the key, even to its default value, and `default` otherwise.
- [x] **CFG-068**: When `cancelli config` is run, cancelli shall print one line per rule of the rule bank, giving the rule's effective `enabled` and `confidence` and the source `file` when the file validly set either field.
- [x] **CFG-069**: When `cancelli config` is run, cancelli shall show `jev.rubric_file` as `(embedded)` with the rubric hash while no rubric file is loaded, and shall mark a refused calibration file with `INVALID` and the reason.
- [x] **CFG-070**: When the loaded configuration has diagnostics, `cancelli config` shall print each one as a line of the form `# <level>: <message>`.

## Writing a default file

- [x] **CFG-071**: When `cancelli config --init` is run and no configuration file exists, cancelli shall write the default file at the configuration path, creating missing parent directories, print `wrote <path>` and exit with status 0.
- [x] **CFG-072**: If the configuration file already exists, then `cancelli config --init` shall leave the file unchanged and fail with the error `<path> already exists; not overwriting`.
- [ ] **CFG-073**: If neither `XDG_CONFIG_HOME` nor `HOME` is set, then `cancelli config --init` shall write nothing and fail with the error `neither XDG_CONFIG_HOME nor HOME is set`.
- [x] **CFG-074**: When `cancelli config --init` writes the file, cancelli shall write `mode`, `dry_run`, `decide_all`, the two `[log]` keys and the `[judge]` keys `backend`, `base_url`, `model`, `api_key_env`, `api_key_required`, `timeout_ms` and `budget_ms` at their defaults as live lines, and `expected_model`, `api_key_file` and `calibration_file` as commented lines.
- [x] **CFG-075**: When `cancelli config --init` writes the file, cancelli shall write every tunable as a commented line of the form `# <leaf key> = <default>` under a commented table header, and one commented line per rule of the rule bank.
- [x] **CFG-076**: When the file written by `cancelli config --init` is loaded, cancelli shall produce no diagnostic, an empty `overrides[]` and the default `config_fingerprint`.
- [x] **CFG-077**: When every commented tunable line of the written file except `rubric_file` is uncommented together with its table header, cancelli shall load the file with no diagnostic and the default `config_fingerprint`.
