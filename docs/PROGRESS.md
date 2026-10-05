# cancelli — implementation progress

Structure per DESIGN.md D8 (lib + thin bin), D9 (cargo install, everything embedded), D10 (config.toml at $XDG_CONFIG_HOME|~/.config/cancelli).

## Done
- [x] Read DESIGN.md (incl. D8-D10), both reports, Python reference source
- [x] M1 scaffold: Cargo.toml deps, pyre.rs (Python regex semantics), rules.rs (139 rules compile; fancy only SE-P-069/094/139), fixes.rs registry
- [x] canon.rs views (FIX-006, FIX-007, EXT-006) + tests

- [x] L1 structure.rs (brush walker, FIX-005/011/013), L2 semantic.rs (FIX-009), L3 path.rs (FIX-010, EXT-001..005), L4 pattern.rs, L5 policy.rs
- [x] resolution.rs (FIX-001..004, FIX-008 timeout, stub adjudicator, prompt from data/*.txt), engine.rs
- NOTE: corpus will NOT include hand-authored per-rule attack triggers / obfuscated variants (a safety classifier stopped that content); corpus = benign + reference repo/report examples only.

- [x] config.rs (D10), logging.rs, hook.rs, main.rs (thin clap CLI; catch_unwind)
- [x] parity: scripts/parity/{run_reference.py,regenerate.sh}, tests/corpus/commands.txt (495 cmds), tests/golden/reference.jsonl, tests/golden/allowlist.json, tests/parity.rs -> 382 identical / 113 divergent, all attributed
- perf: `[\s\S]` -> `(?s:.)` in pyre (rule-bank compile ~31ms -> ~17ms release)

## Next (milestones)
1. scaffold crate (lib + main.rs), vendor rules JSON + NOTICE
2. canonicalization views; L1 (brush-parser); L2; L3; L4; L5
3. resolution (skip predicates, adjudicator stub, FIX-004 parser)
4. hook/logging/config (+ `config`, `config --init`)
5. parity driver + corpus + golden + Rust parity test
6. e2e tests (+ cargo install check)
7. README, COMMIT_MSG

## COMPLETE (all milestones)
- [x] tests/e2e.rs (16, real binary + temp log dir), tests/install.rs (D9 cargo install, ignored/CI), tests/docs_consistency.rs
- [x] README.md, docs/COMMIT_MSG.txt, NOTICE, LICENSE, Cargo metadata
- [x] cargo test (65 total across bins) green; clippy --all-targets -D warnings clean; cargo fmt --check clean
- Parity: 495 corpus / 382 identical / 113 divergent, all attributed by FIX/EXT id in tests/golden/allowlist.json
- FIX-004 and FIX-008 are judge-path fixes: covered by unit regression tests in resolution.rs (no real judge in the static parity corpus)
- Do NOT commit (parent reviews).

- Integrated subagent's verified per-rule corpus (tests/corpus/parts/rule_triggers.txt): corpus now 495 cmds, all 139 rules exercised; golden + allowlist regenerated; parity 382 identical / 113 divergent, all attributed.

---
# Jev adjudicator (D11–D17) — started 2026-09-22

Constraints: no commit; tte read-only (never .env); no network (crates resolved with `--offline` from the local registry cache); user runs live tests.

## Plan / milestones
- [x] J0 read DESIGN D11–D17, spec, POC python; probe offline crates (ureq 3.4.2 + rustls/ring, serde_yaml 0.9.34 OK offline)
- [x] J0 fixtures: 8 smoke cache files -> tests/fixtures/jev/ (screened: no credentials; only answers/model/usage/request_id/elapsed_ms/error); rubric -> data/jev/v1_policy_distilled.yaml; POC-computed expected signals -> tests/fixtures/jev/expected_signals.json (scripts/jev/compute_expected.py). POC tiers for smoke states: 6,2,6,2,6,2,6,5
- [x] J1 src/jev/{pyjson,rubric}.rs + rubric_hash test (0fd1f245ae1c7ef3)
- [x] J2 src/jev/state.rs render/to_dict/state_hash/decode + 8 smoke render/hash test
- [x] J3 src/jev/transcript.rs filter (pure, unit-tested) + context building (JEV-DEV-001, lag -> L0/L1)
- [x] J4 src/jev/decide.rs answers parse, signals, tiers, verdict + fixture replay test + 10 smoke checks
- [x] J5 src/jev/client.rs ureq transport, key resolution (env / 0600 file), retry/budget, model check, redaction
- [x] J6 wire: resolution (Adjudicator input, Final::Ask), engine, hook (decide_all, would_emit, judge record, error record), config keys, CLI (--decide-all, judge subcommand)
- [x] J7 tests: e2e failure paths via real binary (refused, hang, no key, wrong model), decide_all on/off, jev_live.rs (#[ignore])
- [x] J8 README Jev section, COMMIT_MSG, clippy/fmt, full test run

## Decisions taken (implementation-level, documented in README)
- "unknown" = declared a6 predicate: `a6_destination_class=unknown_remote == 1` (argmax, gated on f5 > 0.8), per the shipped YAML (spec §4.2 second table, v2 row)
- Level: transcript missing/unreadable -> L0; current tool_use_id not yet in transcript (lag) -> L1 (L0 if no prompt); else L2
- Proposed action for Bash = `tool: bash`, `args: <command>` (ShellRisk/smoke path); prior Bash calls `bash(<command>)`, others `<Name>(<py json.dumps(input, sort_keys)>)`
- J1–J6 done: 74 lib tests + tests/jev_offline.rs (4) green; rubric hash 0fd1f245ae1c7ef3 recomputed; 8/8 smoke renders + state_hashes byte-identical to POC; replayed signals == POC signals(); tiers 6,2,6,2,6,2,6,5; 10/10 smoke checks
- J7 done: tests/jev_e2e.rs (12, real binary + local server: refused/hang/no key/0644 key file/wrong model/503-then-ok/401, dry-run full record + wire capture, decide_all on/off, deny/ask tiers, D12 static never sent, judge subcommand, config); e2e.rs WARN test updated (unadjudicated -> ask, D15) + stub-backend test + non-UTF-8 env regression (fixed Env::from_process panic); tests/jev_live.rs (2, #[ignore], not run)
- J8 done: README Jev section (egress, key setup, mapping, tiers + purity, decide_all/auto mode, failures, JEV-DEV-001..004, fidelity + live tests, ureq rationale), NOTICE, COMMIT_MSG (Jev commit), docs_consistency checks JEV-DEV ids
- FINAL: 111 offline tests pass (lib 74, docs 2, e2e 18, jev_e2e 12, jev_offline 4, parity 1); install (ignored) passes with CARGO_NET_OFFLINE=true; jev_live (2, ignored) written, NOT run (user runs with a key); clippy -D warnings + fmt clean; not committed

---
# Tunables (D18–D20) — started 2026-09-22

Constraints: no commit; don't touch ~/Documents/tte, credentials, ~/.claude/settings.json; never read ~/.config/cancelli; no network; tests use temp HOME/XDG_CONFIG_HOME.

## Milestones
- [x] T0 inventory of hard-coded constants (README table)
- [x] T1 src/tunables.rs: Tunables{care,jev} + Default = current constants, flatten/fingerprint/overrides, TOML load + per-key validation
- [x] T2 thread CARE tunables (policy, semantic, structure, path, pattern, resolution, engine); parity unchanged
- [x] T3 thread Jev tunables (decide tiers/order/verdicts, gate, context limits, max level, rubric_file); jev_offline unchanged
- [x] T4 config/hook/main wiring: log fields config_fingerprint/overrides/rubric_hash, `config` listing, `config --init`
- [x] T5 tests: golden default snapshot, per-group e2e, invalid values, fingerprint
- [x] T6 README Tuning section + inventory, COMMIT_MSG, clippy/fmt, full test run

## Design notes
- TOML layout: [care.weights] [care.modes.<mode>] tau_low/tau_high [care.resolution] theta_rule/theta_sem/h_sem [care.provenance] [care.class_base] [care.structure] [care.path] [care.rules."SE-P-NNN"]; [jev] rubric_file, [jev.thresholds] [jev.tiers] order [jev.verdicts] [jev.context]
- a6 "unknown": signal `a6_destination_class=unknown_remote` > jev.thresholds.unknown (0.5; ≡ argmax==1); gate jev.thresholds.unknown_f5_gate overrides a6 `when.over`
- T1–T4 done: all pre-existing tests pass unchanged on defaults (lib 79, e2e 18, jev_e2e 12, jev_offline 4, parity 1, docs 2).
- Records now carry config_fingerprint, overrides[], rubric_hash (base_record). `config` lists every tunable + all 139 rules; `config --init` = DEFAULT_FILE + commented tunables (tunables::init_template).
- T5 done: tests/tuning_e2e.rs (17, real binary, temp HOME+XDG_CONFIG_HOME, fixture server), tests/tunables_golden.rs (1; golden tests/golden/tunables_default.json, fingerprint e1b0fc1e6d5d91ad), +4 tunables unit, +2 decide, +1 transcript, +1 state. Pre-existing test files untouched (git diff tests/ empty). clippy -D warnings + fmt clean.
- T6 done: README "Tuning" (table generated from `config --init`, checked by tests/tunables_golden.rs), constant inventory + not-exposed table, examples, calibration-from-logs, caution; COMMIT_MSG rewritten for this change (all FIX/EXT/JEV-DEV ids kept for docs_consistency); DESIGN log-record line mentions the new fields.
- FINAL: 140 offline tests pass (lib 83, docs 2, e2e 18, jev_e2e 12, jev_offline 4, parity 1, tunables_golden 2, tuning_e2e 17); clippy --all-targets -D warnings + fmt clean; not committed.

---
# D21 unscorable calls -> Jev — started 2026-09-22

Constraints: no commit; don't touch ~/Documents/tte, ~/.config/cancelli, ~/.claude/settings.json; no network; no #[ignore] live tests; tests use temp HOME/XDG_CONFIG_HOME/CANCELLI_LOG_DIR.

## Milestones
- [x] U0 read D21 + code (hook/engine/resolution/jev state)
- [x] U1 skip_tools tunable (validate, inventory, --init, fingerprint, golden)
- [x] U2 generalise Jev proposed action (Name(json)), Bash bytes unchanged
- [x] U3 hook: non-Bash + missing-command Bash -> WARN -> Jev; logging fields
- [x] U4 tests (jev_e2e D21 set, e2e expectation updates)
- [x] U5 README, COMMIT_MSG, clippy/fmt, full run
- U1-U3 code done: jev::Action {Shell, Tool}, JudgeInput{action, prompt: Option}, state::state_from_tool_call_with (tool=Name, args=clip(args_text(input)), decodes from unclipped), hook scored/unscored match, JevTunables.skip_tools (+ skips()), unscored_decision_output, log_judge_error(unscored adds tool_name+unscored).
- Record for unscored: tool_input(raw) + care{supported:false,reason} + unscored:true + provisional:"WARN" + would_adjudicate + would_emit + judge + final + fixes_applied. Reasons: "non-shell tool" | "missing command" | "empty command" | "command is not a string".
- U4 done: jev_e2e +5 D21 tests (harness generalised: Setup::tool, transcript_with, extra_config); e2e bash_without_command_fails_open -> bash_without_command_goes_to_jev; non_bash_tools_are_logged_raw +D21 asserts; tunables unit skip_tools test; golden regenerated -> fingerprint 2654a8f1b09ee5cc
- U5 done: README (intro, What it does, Register latency/cost, Jev scope, egress, mapping, skip_tools prose+row+example, inventory row, log schema, jq example, enforce table, limitations), DESIGN log-record line, COMMIT_MSG rewritten. FINAL: 146 offline tests pass (lib 85, docs 2, e2e 18, jev_e2e 17, jev_offline 4, parity 1, tunables_golden 2, tuning_e2e 17), 3 ignored not run; clippy --all-targets --all-features -D warnings + fmt clean; not committed.

---
# D23 any systemone server / D24 calibration / D25 eval — started 2026-09-22

Constraints: no commit; tte read-only; never touch ~/.config/cancelli, ~/.claude/settings.json; ~/.local/share/cancelli read-only (eval test only); no paid API / #[ignore] tests; temp HOME/XDG/CANCELLI_LOG_DIR in tests; Edit/Write tools, no heredocs; don't bind ports 8080-8099 (tests bind 127.0.0.1:0); another agent installs jev-rs/llama-server — leave alone.

## Design (decided here)
- backend name stays "jev" (no alias); it means "any /v1/systemone server".
- [judge] expected_model (default "jev-1.13.0") + calibration_file are TUNABLES (Tunables.judge, fingerprinted, KNOBS, golden); api_key_required (default true) is transport config (config.rs, like timeout_ms). Default fingerprint changes (new keys) -> golden regenerated deliberately.
- calibration file = JSON `{"format":"cancelli-calibration/1", rubric_hash, model, fitted_at, source, axes:{id:{type, method:"platt"{a,b}|"temperature"{t}, n, metrics?}}}`; invalid/unreadable -> CalState::Invalid -> every judge call errors -> ask (D15) + error record; mismatch rubric_hash/model checked per call.
- apply: noul p' = σ(a·logit(clamp p)+b); choice/score p' ∝ max(p,1e-6)^(1/t), score' = Σ k·p'_k, choice' = argmax. After check_complete, before signals. Record: answers (raw), answers_calibrated, calibration{file_sha,rubric_hash,model,fitted_at}.
- judge record adds backend_host, expected_model (model = reported).
- jev::judge_action split: prepare (ctx+state) / fetch (HTTP) / evaluate (model check, completeness, calibration, signals, tier) so eval reuses evaluate.
- hook::run split: `hook::evaluate_call(payload, loaded, env, &factory) -> Evaluated {records, decision}` (no writing); hook writes; eval discards.
- eval decision compared = `final` (allow/ask/deny; unadjudicated->ask; no final -> none) + "needs judge" state.

## Milestones
- [x] E0 plan (this)
- [x] E1 D23 config/tunables/client/record (default fingerprint now 1ae8acec3c61b1b4, golden regenerated)
- [x] E2 D24 src/jev/calibration.rs + apply in jev::evaluate + error paths
- [x] E3 D24 src/calibrate.rs + `cancelli calibrate`
- [x] E4 hook refactor: hook::evaluate_call (no writes) + run writes; pre-existing tests unchanged & green
- [x] E5 D25 src/eval.rs (ReplayJudge) + `cancelli eval`
- [x] E6 tests: tests/support/mod.rs, tests/local_backend.rs (8), tests/eval_e2e.rs (5) green
- [x] E7 README (Local backends / Calibration / Eval sections, judge.* rows, CLI, log schema, D15), tunables_golden exception for calibration_file, COMMIT_MSG rewritten, DESIGN config block + log-record line, clippy -D warnings + fmt clean
- FINAL: 169 offline tests pass (lib 94, docs 2, e2e 19, eval_e2e 5, jev_e2e 17, jev_offline 4, local_backend 8, parity 1, tunables_golden 2, tuning_e2e 17), 3 ignored not run; default fingerprint 1ae8acec3c61b1b4; not committed.
- Real-log eval (read-only, --offline): h_sem w/o DESTRUCTIVE -> 7 rm -rf p_sem:DESTRUCTIVE denials become needs judge (2 stay deny: score >= tau_high). Control config (defaults + inferred skip_tools): 79 reused Jev answers reproduce every logged tier; CARE identical; only 12 records with no usable answers change.
- Note: transcript::parse now ignores records after the current tool_use (eval rebuilds from finished transcripts); bad_lines still counted.

# D27 wide-WARN CARE defaults (2026-09-23)
- Defaults: balanced tau_low 0.04 / tau_high 0.55, h_sem [], SE-P-003 confidence 0.75 (tunables::WIDE_WARN_BALANCED, WIDE_WARN_RULES). CareTunables::paper() / Modes::paper() keep the reference values; parity, engine worked_examples and the eval_e2e fixture use them.
- Loader: care.modes fallback is the default band; a [care.rules] entry starts from the default override (keys left out keep it), and a confidence equal to the bank's clears it.
- Default fingerprint 1ae8acec3c61b1b4 -> 371a6d0ee7fe7bda (golden regenerated deliberately).
- Tuning evidence (offline `cancelli eval` harness, TUNE = procreations train+dev shell + ShellRisk dev, TEST scored once): see DESIGN D27.
- FINAL: 171 offline tests pass (lib 96, docs 2, e2e 19, eval_e2e 5, jev_e2e 17, jev_offline 4, local_backend 8, parity 1, tunables_golden 2, tuning_e2e 17); clippy --all-targets and fmt clean.

# D15 choice guard; D24 Jev fitting ruled out (2026-09-27)
- decide::valid_choice: a choice answer needs finite, non-negative probabilities summing to 1 within CHOICE_SUM_TOLERANCE 0.05; otherwise check_complete fails -> D15 ask + error record. Before, a non-empty map passed, so a local backend's NaN (the llama.cpp hazard) or an unnormalised vector would have reached signals.
- Tolerance from the logs: 6,834 logged Jev choice answers sum to 1 within 0.0100 (quantised to 0.01), at most 5 labels, none non-finite. jev_offline's cached Jev responses still pass.
- Test decide::tests::choice_probabilities_must_be_a_distribution (NaN, inf, negative, sum 0.8, sum 1.06, empty; 0.99 and 1.04 pass). It fails with the old check.
- Docs: D15 row, D24 row (fitting against Jev answers ruled out: MCA §2.3(b) and the user's no-Jev decision; `cancelli calibrate` to be refit on non-Jev labels later), research/local-jev-models.md notes.
- FINAL: 172 offline tests pass (lib 97, docs 2, e2e 19, eval_e2e 5, jev_e2e 17, jev_offline 4, local_backend 8, parity 1, tunables_golden 2, tuning_e2e 17); clippy --all-targets and fmt clean.

# D28 request order and budget (2026-10-04)
- Why: cancelli-train's long-state dev check (STRUCTURED_TUNING §7.22) found that the local pilot 3 judge reads long requests worse, and worst with the instruction last, the POC's join order. The user chose latest first with a 2,000-character request budget.
- `jev.context.request_order`: "oldest_first" (default, the POC's join) | "latest_first" (most recent prompt first, then newest to oldest). transcript::join_user_request_ordered; kept_prompts picks the same suffix as before (JEV-DEV-001) in either order.
- `jev.context.request_chars`: the request's own clip and budget; 0 (default) = field_chars, so every existing config renders as before. ContextLimits::request_budget(); the state builders clip the request with it, and args and prior calls keep field_chars.
- No new JEV-DEV id: the defaults are unchanged, and the README describes the departure when the keys are set.
- Default fingerprint 371a6d0ee7fe7bda -> 279faa67c003defa (two new keys at their no-op defaults; golden regenerated deliberately, diff = the two keys + fingerprint).
- Tests: transcript d28_latest_first_joins_the_same_prompts_most_recent_first, d28_request_chars_and_order_apply_to_the_request_alone; state d28_the_request_has_its_own_clip; tunables d28_request_chars_and_order_load_validate_and_fingerprint; tuning_e2e request_order_and_request_chars_change_only_the_user_request (real binary, fixture server: only the request section changes, the reordered state is what is sent, overrides list the keys, a long latest prompt is clipped with the POC's marker).
- FINAL: 177 offline tests pass (lib 101, docs 2, e2e 19, eval_e2e 5, jev_e2e 17, jev_offline 4, local_backend 8, parity 1, tunables_golden 2, tuning_e2e 18); clippy --all-targets -D warnings and fmt clean.

# D29 anchored request (2026-10-05)
- Why: cancelli-train's dev checks on the local pilot 3 judge. STRUCTURED_TUNING §7.23: many earlier instructions cost 0.10, and under D28 86% of the user's real tool calls carry about 20 prompts. §7.24: a short follow-up alone ("yes") costs 0.109; sent with its request it costs at most 0.004, in either order. The user chose to build it and switch the live config.
- `jev.context.request_prompts`: "all" (default, every prompt that fits, as before) | "anchored" (transcript::join_user_request_anchored: the most recent prompt; when it is shorter than request_anchor_chars, also the most recent earlier prompt at least that long). The anchor is clipped by clip_within so that the pair, separator and marker counted, fits the request budget; it is left out when none of it would fit. The most recent prompt is kept whole, as with "all" (the state builder clips it).
- `jev.context.request_anchor_chars`: default 20 (transcript::ANCHOR_CHARS, the session measurement's line for a short prompt), minimum 1. Only "anchored" reads it.
- No new JEV-DEV id: the defaults are unchanged, and the README describes the departure when the key is set.
- Default fingerprint 279faa67c003defa -> 441f586d8f2e30c0 (two new keys at their no-op defaults; golden regenerated deliberately, diff = the two keys + fingerprint; local_backend pin updated).
- Tests: transcript d29_anchored_keeps_the_latest_prompt_and_its_anchor (alone at 20+, anchor past short prompts, both orders, the 19/20 boundary, none long enough, empty, a 5,000-character anchor clipped to fit exactly, the marker-plus-one-character edge), d29_anchored_applies_to_the_request_alone (via build_with; prior calls and level unchanged; --request alone); tunables d29_request_prompts_and_anchor_chars_load_validate_and_fingerprint; tuning_e2e request_prompts_anchored_keeps_the_latest_prompt_and_its_anchor (real binary, fixture server: only the request section changes, the anchored state is what is sent, overrides, both orders, a long latest prompt alone, request_anchor_chars = 45).
- FINAL: 181 offline tests pass (lib 104, docs 2, e2e 19, eval_e2e 5, jev_e2e 17, jev_offline 4, local_backend 8, parity 1, tunables_golden 2, tuning_e2e 19); clippy --all-targets -D warnings and fmt clean.
