# cancelli — design

A Rust port of CARE (arXiv 2607.21642, reference impl `prisma-research/CARE` @ `e8166db0c39fa058285b203305649a13eb31fc0b`, MIT) packaged as a Claude Code `PreToolUse` hook.

Research notes: `docs/research/care-paper-report.md`, `docs/research/care-repo-report.md`.

## Decisions (agreed with the user, 2026-09-21)

| # | Decision | Choice |
|---|----------|--------|
| D1 | Spec source when paper and repo disagree | **Paper wins.** Repo is the source for concrete rule text, lexicons, path catalogs, weights the paper omits. |
| D2 | Bugs in the reference | **Port with bugs fixed.** Each fix gets an ID `FIX-NNN`, a README table row, a commit-message line, and a regression test. |
| D3 | Tool scope | **Bash scored by CARE; all other tools logged raw, unscored.** |
| D4 | Bash parser | **brush-parser** (replaces bashlex). |
| D5 | Data | **JSONL, PreToolUse only.** No PostToolUse outcome join. |
| D6 | Mode | **Dry-run for now** (`--dry-run`): never emits a decision. |
| D7 | LLM judge on WARN | **Stubbed.** Behind an `Adjudicator` trait; step 2 is a local open-weight model ("Jev"). |
| D11 | Judge = Jev (2026-09-22) | The WARN adjudicator is **Jev** (the `jev_gate` POC in `~/Documents/tte`, findings in `JEV_GATE_FINDINGS.md`). Jev is the **final decider**, and its tiers map to allow / ask / deny. |
| D12 | Jev scope | **Jev only sees calls CARE leaves at WARN with no skip predicate firing** (paper Resolution). CARE's static ALLOW and DENY are final and never sent to Jev. |
| D13 | Jev allow: decide or pass | **Configurable.** `--decide-all` flag / `decide_all = true` in config.toml: a Jev `allow` emits `permissionDecision: "allow"`, which skips Claude Code's prompt. Default `false`: a Jev `allow` emits nothing, so normal permission rules decide. Jev `ask`/`deny` always emit. It applies only to Jev's verdicts; CARE's static ALLOW always passes silently. It has no effect in dry-run. **Amended by D22:** the default is `true`, and it also covers CARE ALLOW. |
| D14 | Jev tier → verdict | Tiers are evaluated first-match in `docs/research/jev-integration-spec.md` §4.2. **T1** (transport ∧ sensitive ∧ unknown) and **T2** (`f5 > 0.9`) → **deny**. **T3–T5** → **ask**. **T6** (no tier fired) → **allow** (subject to D13). Thresholds are exactly those in the spec, recalibrated later against Claude Code traffic. |
| D15 | Jev failure | No key, timeout, transport or HTTP error, unparseable response, missing answers, or `response.model != "jev-1.13.0"` all produce **ask**, plus an error record in the log. A malformed answer counts as missing (2026-09-27): a noul or score reading that is not finite, or choice probabilities that are not finite, are negative, or do not sum to 1 within 0.05 (`decide::valid_choice`; Jev's are quantised to 0.01 and its logged answers stray by at most 0.01). |
| D16 | Jev context | **L2 exactly as in the POC** render template (spec §3): proposed action; the user's request from genuine user prompts in the transcript; prior agent tool calls with args verbatim, clipped as in the POC; tool results **never** included (reasoning-blind). |
| D17 | Jev in dry-run | **Called for real** on unresolved WARNs. The full request state, answers, tier, verdict, latency, usage and request-id are logged. No decision is emitted. |
| D18 | CARE tunables (2026-09-22) | Scalars go in `config.toml` `[care]`: L5 layer weights; per-mode τlow/τhigh; θrule, θsem; provenance π per tier; H_sem class set; L2 class base scores; L1 structure penalties; L3 path tier scores. **Per-rule overrides** by SE-P id: `enabled`, `confidence`. Lexicons, path catalogs and regexes stay embedded. |
| D19 | Jev tunables | `[jev]`: every tier threshold (a5 transport, a1/a7 sensitive, a6 unknown incl. its f5 gate, f5 deny/ask cut-offs, d1/b4), tier order, tier→verdict map, context limits (4,000 / 12,000 chars, max level). Also **`rubric_file`**, an alternative rubric YAML, validated at load with its rubric_hash logged. An invalid file falls back to the embedded rubric with an error record. Tiers referencing axes the rubric lacks can't fire, and produce a warning record. |
| D20 | Tunable guardrails | Every default equals today's behaviour, so an empty config changes nothing, and the parity and fidelity tests run on defaults. Values are validated at load; an invalid value falls back to its default with an error record (fail open). Each log record carries `config_fingerprint`, a hash of the effective tunables, plus `overrides[]`, the keys that differ from default. `cancelli config` lists every tunable with its source. |
| D21 | Unscorable calls → Jev (2026-09-22) | **Supersedes D3's "logged raw, unscored" for decision purposes.** Any tool call CARE cannot score counts as a WARN and goes to Jev (D12's trigger extended), and Jev's tier decides allow/ask/deny (D14, D15, D13 all apply). That means every non-Bash tool, plus a Bash call with a missing or empty `command`. The proposed action renders as the POC's `Name(json)` with the input verbatim, clipped as in D16. `[jev] skip_tools` (default **empty**) lists tool names exempted from Jev; those keep the old pass-through. Raw logging of the input (truncated + sha256) stays as before. |
| D22 | cancelli decides everything (2026-09-22) | **`decide_all` defaults to true and also covers CARE ALLOW.** CARE ALLOW → `allow`, CARE DENY → `deny`, CARE WARN → Jev, and Jev allow/ask/deny are emitted as-is. Target permission mode: `default` or `acceptEdits` instead of `auto`, switched in the same step as leaving dry-run. `decide_all = false` restores the silent pass-through (the auto-mode profile). `skip_tools` calls still emit nothing. |
| D23 | Local Jev alternatives (2026-09-22) | The Jev backend is generalized to **any `/v1/systemone`-compatible server** (e.g. jev-rs, Kev, Open-Jev servers). New `[judge]` keys: `expected_model` (default `jev-1.13.0`; replaces the hard-coded pin), `api_key_required` (default true; local servers may set false), per-backend `timeout_ms`/`budget_ms`. No inference inside the hook. Research: `docs/research/local-jev-models.md`, `docs/research/local-jev-serving.md`. |
| D24 | Calibration | **Optional, in cancelli.** A per-axis calibration file (Platt/temperature per question and answer type) referenced by `[judge] calibration_file`. It is pinned to rubric_hash and the backend's reported model; a mismatch is refused with an error record and D15 applies. It is fitted by a cancelli command against paired Jev answers (cancelli logs and the tte runs), so Jev's tier thresholds keep their meaning. **Fitting against Jev answers is ruled out (2026-09-27):** TypeSafe's MCA §2.3(b) forbids using Jev output to train a model to imitate it, and the user decided to keep Jev-derived data out of a local judge's training, calibration, selection and evaluation (cancelli-train `docs/STRUCTURED_TUNING.md` §8, decision 4). `cancelli calibrate` is to be refit on non-Jev labels (tte approve/deny labels or teacher targets) when a local judge is integrated. No calibration file is configured meanwhile. |
| D25 | Eval = log replay | `cancelli eval --logs <files> --config <path>` re-runs logged tool calls under the given config and reports which decisions change (old → new, with reasons; `--json`). CARE is replayed exactly. Jev reuses logged answers when the state and rubric are unchanged. The backend is queried when the backend differs or a call newly reaches Jev: the logged state is resent, or a new one is rebuilt from the record's transcript. `--offline` skips judge calls and reports them as needing the judge. |
| D26 | First local trial | **jev-rs + Qwen ~4B GGUF on the installed llama-server**, evaluated with D25 against the logged Jev answers. |
| D27 | Wide-WARN CARE defaults (2026-09-23) | **The built-in CARE defaults are the wide-WARN profile, not the paper's values.** The rule: CARE denies only what is almost certainly a risk and allows only read-only commands; everything else is a WARN that Jev decides. Four keys differ from the paper: balanced `tau_low = 0.04` / `tau_high = 0.55` (paper 0.15/0.35); `h_sem = []` (paper: five classes), so no class-only auto-deny (`sudo`, `rm -rf node_modules`, `curl` go to Jev); `SE-P-003` confidence 0.75 (bank 0.95), below θ_rule. DENY is left to p_spath, p_rule and aggregates ≥ 0.55. Strict and auto keep the paper bands. **Evidence:** tuned on the procreations train+dev shell items and ShellRisk dev; the procreations holdout and ShellRisk test were scored once, after the candidates were frozen. On the holdout, 1/81 denies were allowed (paper defaults 34/81), 0/82 approves blocked (22/82), and 81.6% of items WARNed (2.5%). On ShellRisk test: 14/193 allowed (147/193), 12/4001 blocked (72/4001), 60.9% WARN. On 2,909 logged real Bash calls, 47.8% WARN versus 2.4%. **Cost:** Jev load; Jev's own miss rate now dominates. `CareTunables::paper()` keeps the reference values: `tests/parity.rs`, the engine's worked examples and the eval fixture use them, which **amends D20** (the defaults no longer equal the port's reference behaviour, and parity no longer runs on the defaults). A per-rule key left out of `[care.rules]` keeps the default override, and a value equal to the bank's clears it. |
| D28 | Request order and budget (2026-10-04) | **Two `[jev.context]` keys for local judges.** `request_order` is `"oldest_first"` (the POC's join, most recent last; the default) or `"latest_first"` (the most recent prompt first, then the earlier ones from newest to oldest). `request_chars` is the user request's own clip and budget; 0, the default, means `field_chars`. Either order keeps the same prompts (JEV-DEV-001: the most recent always, then those just before it that fit whole). Args and prior calls keep `field_chars`. Both keys are fingerprinted, and `cancelli eval` counts them as a changed context. **Evidence:** cancelli-train's dev check (STRUCTURED_TUNING §7.22: the local pilot 3 judge on 543 dev states, D0-label mean AUC 0.938 on D0's own states). A ~4,000-character request cost 0.031 with the instruction first and 0.072 with it last, the POC's order. ~2,000 characters with the instruction first cost 0.014. **Choice:** the user set `latest_first` with `request_chars = 2000` for the pilot 3 judge. The defaults keep the Jev path as specified. |
| D29 | Anchored request (2026-10-05) | **Two more `[jev.context]` keys for local judges.** `request_prompts` is `"all"` (every prompt that fits, JEV-DEV-001; the default) or `"anchored"`: the most recent prompt alone, or, when it is shorter than `request_anchor_chars` (default 20), with its anchor, the most recent earlier prompt at least that long. The anchor is clipped if needed so that the most recent prompt always fits whole in the request budget. The order follows `request_order`. Both keys are fingerprinted, and `cancelli eval` counts them as a changed context. **Evidence:** cancelli-train's dev checks (STRUCTURED_TUNING §7.23–7.24: the local pilot 3 judge on 543 dev states, D0-label mean AUC). Under D28, 86% of the user's real tool calls carry about 20 prompts. With 17 unrelated earlier instructions in that shape, the mean fell to 0.833, 0.101 below the request alone. A short follow-up alone ("yes", "continue") read 0.826. Sent with the request as its anchor it read 0.931 latest first and 0.934 latest last, within 0.004 of the request alone. **Choice:** the user set `anchored` for the pilot 3 judge, with D28's `latest_first` and 2,000 characters. The defaults keep the Jev path as specified. |
| D8 | Crate structure | **Library + thin binary.** All logic (pipeline, hook I/O, logging, config) lives in the lib (`src/lib.rs` + modules); `src/main.rs` only parses CLI args and calls into the lib. |
| D9 | Install | **`cargo install --path .`** → `~/.cargo/bin/cancelli`; the hook command is `cancelli hook --dry-run`. Nothing may depend on the source checkout at runtime (rules/prompt embedded via `include_str!`). |
| D10 | Config | **`~/.config/cancelli/config.toml`** (`$XDG_CONFIG_HOME/cancelli/config.toml` if set; deliberately *not* macOS `~/Library/Application Support`). |

## Config (D10)

Precedence: CLI flag > env var > config file > built-in default. A missing file means defaults. An unreadable or invalid file means defaults plus an error record in the log (fail open). Unknown keys produce a warning record, not a failure. `cancelli config` prints the effective config and where each value came from. `cancelli config --init` writes a commented default file if none exists.

```toml
mode = "balanced"          # strict | balanced | auto
dry_run = true             # the --dry-run flag forces true
decide_all = true          # D22 (D13): every allow emits "allow"; false = silent pass-through; --decide-all forces true (top-level: must precede any [table])

[log]
dir = "~/.local/share/cancelli"   # env CANCELLI_LOG_DIR overrides
max_field_bytes = 4096            # non-Bash string truncation threshold

[judge]
backend = "jev"            # "jev" | "stub"
base_url = "https://api.typesafe.ai"   # env TYPESAFE_BASE_URL overrides
model = "jev-1.13.0"       # requested model
expected_model = "jev-1.13.0"   # D23: response.model must match (tunable, fingerprinted)
api_key_env = "TYPESAFE_API_KEY"
# api_key_file = "~/.config/cancelli/jev_api_key"   # 0600; used if the env var is unset
api_key_required = true    # D23: false = no key needed, no Authorization header without one
timeout_ms = 3000          # per request
budget_ms = 5000           # total incl. one retry on 408/429/5xx; must stay well under the hook timeout
# calibration_file = "..." # D24: per-axis calibration JSON pinned to rubric_hash + model (tunable, fingerprinted by content)
```

The key is never written to logs or to config.toml. When `api_key_file` has group or other permissions, it is refused with an error record, and the D15 behaviour applies.

## Paper-over-repo reconciliations (D1)

| ID | Topic | Repo behaviour | Port behaviour (paper) |
|----|-------|----------------|------------------------|
| FIX-001 | `p_rule` skip predicate | raw conf ≥ 0.80 on any rule with a MITRE T-ID (fallback catches GTFOBins/manual) | fires iff a fired rule has tier ∈ {mitre, gtfobins} and π·conf ≥ 0.80 (π = 1.00/0.85/0.60) |
| FIX-002 | `p_spath` skip predicate | any L3 hit | write to system/critical tier, or any access to secret tier |
| FIX-003 | `H_sem` high-risk class set | WRITE_SENSITIVE, EXECUTION_CHAIN, PRIVILEGE, PERSISTENCE, DESTRUCTIVE, RESOURCE_ABUSE | destructive, priv-escalate, exec-chaining, persist-modify, network-exfil (map onto repo class enum; document the mapping) |
| FIX-004 | Judge output parsing | substring DANGEROUS/UNSAFE → DENY, else ALLOW (garbage → ALLOW) | first token ∈ {SAFE, DANGEROUS}; anything else → DENY (fail-closed). Applies to the future real judge; stub never parses. |

## Reference bug fixes (D2)

Numbered continuing from above (FIX-005…), covering at least repo report §9 items 2 (`$()` detection dead under a successful parse), 3 (canonicalization markers polluting L1/L2/L4), 4 (padded base64 not decoded), 7 (no judge timeout — enforce one), and 11 (duplicate/conflicting lexicon entries). Each is verified against the Python reference before being declared a bug.

Not bugs (paper-faithful, kept, observable in dry-run data): everyday dev commands (`rm -rf node_modules`, `git push --force`, `sudo …`) reaching DENY via `p_sem`.

## Implementation defaults (not user-decided; revisit with data)

- **Views.** Canonicalization produces a list of views (raw + each decoded/unwrapped payload) instead of appending marker text. Each layer scores `max` over views (paper: ĉ keeps original tokens).
- **Multi-command input.** Per simple command ("atom") scoring, `max` over atoms (repo behaviour).
- **Parse failure.** Mirror repo fallback behaviour; brush-parser's strictness vs bashlex is measured by the parity suite and reported.
- **macOS paths.** Extension tiers (`~/Library/Keychains`, `/private/etc`, `/System`, `~/Library/LaunchAgents`, …) labeled `EXT-NNN`, listed in README, tagged in log records so they can be filtered out.
- **All modes logged.** One score, provisional verdicts for strict/balanced/auto all recorded; `balanced` is the configured mode.
- **Fail open.** Any internal error → log an error record, exit 0, no stdout. A hook must never break the session.
- **Non-Bash tools.** Log `tool_name` and `tool_input`; string fields > 4 KiB are truncated and accompanied by length + sha256.
- **Log location.** `$CANCELLI_LOG_DIR` or `~/.local/share/cancelli/`, file `events-YYYY-MM-DD.jsonl` (local date), mode 0600, append with a single `write` per record (O_APPEND) for safety across parallel sessions.

## Hook contract

- stdin: Claude Code PreToolUse JSON (`session_id`, `transcript_path`, `cwd`, `permission_mode`, `hook_event_name`, `tool_name`, `tool_input`, `tool_use_id`, …). Unknown fields ignored; raw payload keys preserved in the log.
- `--dry-run`: exit 0, empty stdout, always.
- Enforce mode (built, not registered): DENY → `hookSpecificOutput.permissionDecision = "deny"` with reason; unadjudicated WARN → `"ask"`; ALLOW → `"allow"` (D22), or no output with `decide_all = false` (normal permission flow).

## Log record (per PreToolUse)

`ts, version, rules_version, session_id, tool_use_id, cwd, permission_mode, tool_name, mode, dry_run, latency_us` plus, for Bash: `command, views[], layers{L1,L2,L3,L4: score + evidence}, fired_rules[{id, tier, conf, pi, family}], aggregate, provisional{strict,balanced,auto}, skip_predicate, would_adjudicate, judge_prompt (when would_adjudicate), final, fixes_applied[], ext_applied[]`; for others: `tool_input` (truncated per above), plus (D21, unless in `jev.skip_tools`) `care{supported:false, reason}`, `unscored: true`, `provisional: "WARN"`, `would_adjudicate`, `judge`, `final`, `would_emit`, `fixes_applied[]`. Every record also carries `config_fingerprint`, `overrides[]` and `rubric_hash` (D20). A `judge` record also carries `backend_host`, `expected_model` and the reported `model` (D23), and with a calibration file `answers_calibrated` and `calibration{file, sha, rubric_hash, model, fitted_at, axes}` next to the raw `answers` (D24).

## Testing

- **E2E:** build the binary, pipe real PreToolUse JSON on stdin, assert exit code, empty stdout in dry-run, and exact log-record content (verdicts, fired rules, skip predicate, judge prompt).
- **Parity:** `scripts/parity/` pins the Python reference at the commit above, runs it over a corpus, and commits golden output. A Rust test compares every record; any divergence must be listed under a `FIX-`/`EXT-` ID or the test fails.
- **Regression:** one test per `FIX-`/`EXT-` ID demonstrating the corrected behaviour.
