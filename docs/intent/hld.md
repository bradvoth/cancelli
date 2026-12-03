---
type: High-Level Design
title: cancelli high-level design
description: Why cancelli exists, how a tool call flows through CARE scoring and the judge to a logged decision, and which node owns each part.
tags: [lid, hld]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
sources:
  - id: care-paper
    resource: https://arxiv.org/abs/2607.21642
    title: "CARE: Pre-Execution Command Verification for Shell-Executing LLM Agents"
  - id: care-reference
    resource: https://github.com/prisma-research/CARE
    title: CARE reference implementation, pinned at commit e8166db0c39fa058285b203305649a13eb31fc0b
---

# High-Level Design: cancelli

## Problem

A coding agent such as Claude Code runs shell commands and other tools on the user's machine. Its permission system decides by tool and by pattern. It does not judge what one specific command would do: an obfuscated `rm -rf /`, a download piped into a shell, a write to a credentials file. The user is left choosing between approving every call by hand and allowing whole classes of calls unseen. `[inferred]`

CARE (the Canonicalization, Attribution, and Resolution Engine[^care-paper]) is a published design for scoring a shell command before it runs. Its reference implementation[^care-reference] is a Python research artifact, not something that can sit in front of every tool call of a live session, and it disagrees with its own paper in places.

A guard that blocks an agent's work is also a risk in its own right. Before it enforces anything, its user needs to see what it would have decided on their own traffic.

## Approach

cancelli is a Rust port of CARE packaged as a Claude Code `PreToolUse` hook, the hook Claude Code runs before each tool call.

- **Static scoring first.** A Bash command is scored from its text alone: canonicalized into views, scored by four layers, aggregated, and placed in an ALLOW, WARN or DENY band. ALLOW and DENY are final.
- **A judge for what scoring cannot settle.** A WARN that no skip predicate resolves goes to a judge, and so does every call CARE cannot score (any non-Bash tool, or a Bash call with no command). The judge is Jev, a hosted model that answers a fixed rubric about the proposed action in the context of the user's request and the agent's earlier tool calls. Its answers place the call in a tier, and the tier is allow, ask or deny.
- **Observe before enforcing.** cancelli runs in dry-run by default: it scores, calls the judge for real, writes one JSONL record per call, and emits no decision. Logged calls can be replayed under another configuration to see which decisions would change.
- **Everything measurable is tunable.** Thresholds, weights, tier rules and context limits are configuration. Each log record carries a fingerprint of the effective values, so a record can always be tied to the configuration that produced it.
- **The judge is replaceable.** Any server that speaks the same protocol can stand in for hosted Jev, with an optional calibration that maps its answers onto the scale the tier thresholds assume.

## Target Users

A developer who runs Claude Code on their own machine, wants a command-level guard between "ask me everything" and "allow everything", and wants evidence from their own sessions before turning enforcement on. `[inferred]`

The same developer when evaluating a local judge model as a replacement for hosted Jev.

## Goals

- Score every Bash command as the CARE paper specifies, with every departure from the reference implementation named, tested and visible in the log.
- Reach a decision of allow, ask or deny for every tool call, whether or not CARE can score it.
- Never break the agent's session: an internal error in cancelli lets the call through to Claude Code's normal permission flow, and a judge that fails yields ask.
- Record enough about each call to audit the decision and to replay it under another configuration.
- Stay fast enough to run before every tool call: no model inference inside the hook process, and every judge call bounded by a timeout and a total budget.
- Send off the machine only what the judge needs: the proposed action, the user's prompts and the agent's prior tool calls. Tool results and the agent's prose never leave.

## Non-Goals

- **A sandbox.** cancelli is a pre-execution signal. It does not confine what a command can do once it runs.
- **Cross-turn correlation.** Each call is judged on its own, as in the paper. A download, `chmod` and execute spread over three commands is out of scope.
- **Outcome tracking.** Only `PreToolUse` is handled. There is no join with what the tool call later did.
- **CARE scoring of non-Bash tools.** A `Write` or `Edit` is judged by the judge alone and has no static fallback.
- **Filesystem inspection.** Path sensitivity is decided from the path's text. Nothing is `stat`ed and no symlink is resolved.
- **Full macOS coverage.** CARE targets Linux bash and sh. macOS is covered only by the listed `EXT-` path extensions.
- **Reproducing the paper's headline results.** Its evaluation datasets and harness are not released.
- **Fitting a local judge on Jev's output.** Jev-derived data is kept out of a local judge's training, calibration, selection and evaluation.

## Tenets

These are distilled from the recorded decisions. None was written down as a tenet. `[inferred]`

1. **The paper is the specification.** Where the paper and the reference implementation disagree, the paper wins. The implementation supplies only what the paper omits: rule text, lexicons, path catalogs, weights.
2. **Every divergence has a name.** A departure from the reference gets an id, a regression test and a tag in the log record of each call it affects. An unattributed difference is a test failure.
3. **The hook must not be the thing that breaks.** cancelli's own faults fail open. When the judge cannot answer, the human is asked.
4. **The cheapest sufficient decider goes first.** Text-only scoring settles what it can. A model is called only for what remains.
5. **Defaults move on evidence.** A default that departs from the paper or from the judge's original behaviour is recorded together with the measurements that justified it.
6. **Minimum egress.** Nothing leaves the machine unless a judge call needs it, and tool results never do.

## System Design

```
PreToolUse JSON on stdin
          │
        hook ─────────────── any internal error: fail open
          │
  Bash with a command?
     │ yes            │ no
care_scoring      unscorable: treated as WARN
views → L1–L4       (a tool in skip_tools passes through)
 → L5 aggregate           │
 → band per mode          │
     │                    │
 ALLOW ── final           │
 DENY ─── final           │
 WARN + skip predicate    │
     └── final DENY       │
 WARN, no skip predicate  │
     └────────┬───────────┘
        judge_context      state: proposed action, user prompts, prior tool calls
              │
            judge          answers → (calibration) → tier → allow / ask / deny
              │            any failure → ask
          ┌───┘
        hook               emits the decision, or nothing in dry-run
          │
       logging             one JSONL record per call
```

`tunables` supplies the effective configuration to every step and the fingerprint written to each record. `eval` reads log records back and re-runs them through the same scoring and judging code under another configuration.

The rule bank (`data/rule_provenance.json`), the CARE judge prompt (`data/judge_system.txt`, `data/judge_user.txt`) and the Jev rubric (`data/jev/v1_policy_distilled.yaml`) are vendored and compiled into the binary. The installed binary needs nothing from the source checkout.

### Node map

Each node is one directory with a low-level design and its EARS specs. A behaviour is specified in exactly one node.

| Node | Spec prefix | Owns |
|---|---|---|
| [care_scoring](care_scoring/lld.md) | `CARE` | The static pipeline for a Bash command: canonicalization into views, layers L1 to L4, L5 aggregation, bands per mode, skip predicates, the `FIX-`/`EXT-` divergence registry, parity with the reference |
| [hook](hook/lld.md) | `HOOK` | The stdin contract, routing of scorable and unscorable calls, dry-run and enforce, what is emitted to Claude Code, failing open, the command surface, install |
| [logging](logging/lld.md) | `LOG` | The JSONL log: location, file handling, the record schema, truncation of long fields, error and warning records |
| [judge](judge/lld.md) | `JUDGE` | Judge backends, the request and response, timeouts and budget, the rubric, tiers and their verdicts, the failure paths |
| [judge_context](judge_context/lld.md) | `CTX` | The state the judge is shown: reading the transcript, rendering the proposed action, clipping, request order and anchoring |
| [calibration](calibration/lld.md) | `CAL` | The calibration file, its pinning to rubric and model, applying it to answers, fitting it |
| [tunables](tunables/lld.md) | `CFG` | The config file and precedence, which values are tunable, validation and fallback, the fingerprint, the built-in defaults, `cancelli config` |
| [eval](eval/lld.md) | `EVAL` | Replaying logged calls under another configuration and reporting which decisions change |

## Key Design Decisions

The `D<n>` numbers are the project's decision numbers. Each node's decisions table carries the ones it owns, with alternatives and rationale.

| Decision | Chosen | Detailed in |
|---|---|---|
| D1 Paper or reference when they disagree | The paper wins; the reference supplies what the paper omits | [care_scoring](care_scoring/lld.md) |
| D2 Bugs in the reference | Ported with the bug fixed, under a `FIX-NNN` id with a regression test | [care_scoring](care_scoring/lld.md) |
| D4 Bash parser | brush-parser, replacing the reference's bashlex | [care_scoring](care_scoring/lld.md) |
| D5 Data recorded | JSONL, `PreToolUse` only | [logging](logging/lld.md) |
| D6, D17 Default mode | Dry-run: the judge is called for real, everything is logged, nothing is emitted | [hook](hook/lld.md) |
| D8, D9 Packaging | A library with a thin binary, installed with `cargo install`, with all data embedded | [hook](hook/lld.md) |
| D10 Configuration | One TOML file under `~/.config/cancelli/`; CLI flag over environment over file over default | [tunables](tunables/lld.md) |
| D11, D12 Judge | Jev decides, and sees only the WARNs that no skip predicate resolves; static ALLOW and DENY are final | [judge](judge/lld.md), [care_scoring](care_scoring/lld.md) |
| D14, D15 Judge verdicts | Tiers map to allow, ask or deny; every judge failure is ask | [judge](judge/lld.md) |
| D16 Judge context | The proposed action, the user's prompts and prior tool calls; never tool results | [judge_context](judge_context/lld.md) |
| D18–D20 Tunables | CARE and judge parameters are configuration, validated at load, fingerprinted in every record | [tunables](tunables/lld.md) |
| D21 Calls CARE cannot score | Treated as WARN and sent to the judge, unless the tool is in `skip_tools` | [hook](hook/lld.md) |
| D22 What cancelli decides | Everything: with `decide_all` on, a static ALLOW and a judge allow are emitted as allow | [hook](hook/lld.md) |
| D23 Judge backends | Any `/v1/systemone`-compatible server; no inference inside the hook | [judge](judge/lld.md) |
| D24 Calibration | Optional per-axis calibration, pinned to rubric and model; never fitted on Jev's output | [calibration](calibration/lld.md) |
| D25 Evaluation | Replay of logged calls under another configuration | [eval](eval/lld.md) |
| D27 CARE defaults | The wide-WARN profile: deny only near-certain risk, allow only read-only commands, send the rest to the judge | [tunables](tunables/lld.md) |
| D28, D29 Context for local judges | Configurable request order, budget and anchoring | [judge_context](judge_context/lld.md) |

## Success Metrics

No document names success metrics. The measures below are the ones the project already records. `[inferred]`

- **Parity.** On the reference corpus, every record either matches the pinned reference exactly or diverges under a listed `FIX-`/`EXT-` id. The parity suite enforces this.
- **No missed rule.** No rule the reference fires on the corpus is missed. The README states this; no test enforces it yet (CARE-156).
- **Session safety.** No internal error produces a non-zero exit or output on stdout.
- **Static error rates under the default profile.** On held-out labelled commands: how many commands labelled deny are allowed statically, how many labelled approve are blocked statically, and the share sent to the judge.
- **Judge agreement.** For a local judge: agreement with held-out labels on states built from real sessions, under the configured context settings.
- **Replay stability.** Replaying a log under the configuration that produced it reports no changed decision.

## References

- The CARE paper[^care-paper] and its reference implementation[^care-reference].
- `README.md`: the user manual. Install, hook registration, the configuration reference, the log schema, the `FIX-`/`EXT-` and `JEV-DEV-` tables, known limitations.
- `docs/DESIGN.md`: the original decision log, where the `D<n>` numbers were assigned.
- `docs/research/care-paper-report.md`, `docs/research/care-repo-report.md`: analysis of the paper and of the reference implementation.
- `docs/research/jev-integration-spec.md`: the Jev protocol, state template and tier rules.
- `docs/research/local-jev-models.md`, `docs/research/local-jev-serving.md`: research on local judge models and how to serve them.
- `NOTICE`: attribution for the vendored rule bank, judge prompt and rubric.

[^care-paper]: "CARE: Pre-Execution Command Verification for Shell-Executing LLM Agents", arXiv:2607.21642.
[^care-reference]: `prisma-research/CARE` at commit `e8166db0c39fa058285b203305649a13eb31fc0b`, MIT.
