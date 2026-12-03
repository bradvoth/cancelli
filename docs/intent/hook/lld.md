---
type: Low-Level Design
title: Hook and command surface
description: How cancelli runs as a Claude Code PreToolUse hook and as a command, covering the stdin payload, routing, dry-run and enforce, what it prints, failing open, exit codes, the subcommands and install.
tags: [lid, lld, hook]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: hook
x-lid-prefix: HOOK
---

# Hook and command surface

## Context and Design Philosophy

cancelli is one binary with six subcommands. The one that matters at run time is `cancelli hook`. Claude Code runs it before every tool call, and it routes the call, logs it and, when enforcing, answers. This node owns that contract from the outside in: what arrives on stdin, which path a call takes, what is printed, which exit status is returned, which subcommands exist, and how the binary is built and installed.

It does not own how a command is scored ([care_scoring](../care_scoring/lld.md)), how the judge reaches a verdict ([judge](../judge/lld.md)), what the judge is shown ([judge_context](../judge_context/lld.md)), what is written to the log ([logging](../logging/lld.md)) or how configuration is loaded ([tunables](../tunables/lld.md)). The [HLD](../hld.md) shows how the nodes fit together.

Terms used here:

- **PreToolUse hook.** A command Claude Code runs before it executes a tool call. Claude Code writes a JSON description of the call to the command's stdin and reads the command's stdout and exit status.
- **Payload.** That JSON object.
- **Decision.** What cancelli tells Claude Code about a call: a `permissionDecision` of `allow`, `ask` or `deny`, with a reason. `allow` lets the call run without Claude Code's permission prompt, `ask` makes Claude Code prompt the user, and `deny` blocks the call. cancelli can also make **no decision**: it prints nothing, and Claude Code's normal permission rules decide as if the hook were not there.
- **Scorable, unscorable.** CARE scores the text of a shell command. A call is scorable when it is a `Bash` call whose command is a string that is not blank. Every other call is unscorable.
- **Provisional verdict.** The band (ALLOW, WARN or DENY) that CARE's score falls in under one mode's thresholds, before a skip predicate or the judge resolves a WARN. Defined by care_scoring.
- **Final verdict.** The outcome of a call after CARE and the judge: `allow`, `deny`, `ask`, or `unadjudicated`. `unadjudicated` is a WARN that no judge decided, which happens only with the `stub` judge backend. It is logged as `final`.
- **Judge.** The model backend that decides what CARE leaves open. The default backend is Jev.
- **Judge record.** The structured result the Jev backend produces for one call, whether it reached a verdict or failed. A judge call can also end with no judge record, when its worker thread times out or cannot start.
- **Dry-run, enforce.** In dry-run cancelli does everything except print the decision. In enforce mode it prints it.
- **`decide_all`.** The setting that says whether an `allow` is printed or left to Claude Code's normal permission rules.
- **`skip_tools`.** The `[jev] skip_tools` list of tool names whose unscorable calls are logged and passed through without the judge.

The design rests on five positions.

1. **The hook must never break the session.** Any internal error ends in an error record, exit status 0 and empty stdout. Claude Code then behaves as if cancelli were not installed.
2. **Observe before enforcing.** Dry-run is the default and the registered configuration (D6). It runs the whole decision path, including the real judge call (D17), so the log shows what enforce mode would have done.
3. **One decision path.** A single function computes the log records and the decision for a call and performs no I/O. The hook writes and prints its result. `cancelli eval` reuses the same function, so replay measures what the hook does. `[inferred]` from the code comment on `hook::evaluate_call`.
4. **cancelli decides everything, unless told to stand back.** By default every final verdict becomes a decision (D22). `decide_all = false` leaves allows to Claude Code, and `skip_tools` exempts whole tools (D21).
5. **A thin binary and a self-contained install.** All logic is in the library (D8). The installed binary reads nothing from the source checkout (D9).

cancelli does not register itself. The user adds the hook entry to Claude Code's settings by hand.

## Behaviour

### Registration and invocation

The user registers cancelli in `~/.claude/settings.json`. The matcher `*` sends every tool call to it, and `--dry-run` keeps it from changing any decision:

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "*",
        "hooks": [
          { "type": "command", "command": "cancelli hook --dry-run" }
        ]
      }
    ]
  }
}
```

Each invocation of `cancelli hook` handles exactly one call. It reads all of stdin, loads the configuration, routes the call, writes its log records, prints the decision if it is enforcing, and exits with status 0.

### The payload

The payload must be a JSON object. Every field is optional.

| Field | Used for |
|---|---|
| `tool_name` | Routing. For an unscorable call it is also the tool name given to the judge. |
| `tool_input` | For `Bash`, its `command` is the text CARE scores. For an unscorable call the whole value is the action given to the judge and the input written to the log. |
| `transcript_path`, `tool_use_id` | Handed to the judge as the source of its context. `transcript_path` counts only when it is a non-empty string, `tool_use_id` only when it is a string. What the judge does with them is defined by [judge_context](../judge_context/lld.md). |
| `session_id`, `cwd`, `permission_mode`, `hook_event_name` | Copied to the log. They do not affect routing or the verdict. |
| anything else | Ignored. Only its key name is recorded (see [logging](../logging/lld.md)). |

A field of the wrong type is treated as absent for routing. A `tool_name` that is missing or not a string makes the call an unscorable non-shell call. `hook_event_name` is not checked: a payload is handled as a `PreToolUse` call whatever it says. `[inferred]`

### Routing

| `tool_name` | `tool_input.command` | Route | Reason recorded |
|---|---|---|---|
| exactly `Bash` | a string with at least one non-whitespace character | scored by CARE | none |
| exactly `Bash` | absent or JSON null, including when `tool_input` is absent or is not an object | unscorable | `missing command` |
| exactly `Bash` | a string that is empty or holds only whitespace | unscorable | `empty command` |
| exactly `Bash` | any other JSON value | unscorable | `command is not a string` |
| anything else | not looked at | unscorable | `non-shell tool` |

**Scored calls.** The command string, exactly as received, goes through the CARE pipeline under the effective mode. CARE returns the final verdict. Its static ALLOW and DENY are final, and only a WARN that no skip predicate resolves is sent to the judge (D12, owned by [care_scoring](../care_scoring/lld.md)). The hook supplies the judge to call and its timeout.

**Unscorable calls.** An unscorable call is treated as a WARN (D21). There is no score, so the WARN holds by rule in every mode. Unless the tool is in `skip_tools`, the judge is asked once. The action it is given is the tool name and the whole `tool_input`, untouched by the truncation that applies to the log. The judge's decision becomes the final verdict: `allow`, `ask` or `deny`, or `unadjudicated` with the `stub` backend.

**Skipped tools.** When an unscorable call's `tool_name` equals an entry of `skip_tools` (an exact, case-sensitive match), the judge is not asked, there is no final verdict and no decision. The call is logged with its input only. `skip_tools` never applies to a scorable Bash call: listing `Bash` exempts only Bash calls without a usable command.

**Which judge.** The judge is built for each call from the effective configuration: the `stub` backend, which never calls a model, or the Jev backend with the resolved API key and the call's context source. Backends, timeouts and failure handling are defined by [judge](../judge/lld.md).

With the matcher `*`, most calls in a session are unscorable, so most calls cost one judge round trip, in dry-run too. `skip_tools` is the way to exempt high-volume, low-risk tools such as `Read`, `Glob` and `Grep`.

### Dry-run and enforce

The effective `dry_run` is the configured value, which is true unless the config file says otherwise, and the `--dry-run` flag forces it to true. No flag turns it off: enforce mode needs `dry_run = false` in the config file and no `--dry-run` on the command line. Precedence between flag, environment, file and default is defined by [tunables](../tunables/lld.md).

Both modes run the same path. CARE scores, the judge is called for real (D17), and the same records are written. The decision is computed in both. The only difference is the last step:

- **Dry-run:** stdout stays empty, always.
- **Enforce:** if the call has a decision, it is printed. If it has none, stdout stays empty.

The event record's `would_emit` field holds the decision's `permissionDecision`, or null when there is no decision, in both modes. It is how a dry-run log shows what enforce mode would have printed.

### The decision

`decide_all` is true unless the config file sets it false, and the `--decide-all` flag forces it to true. It governs only `allow`: with it on, an allow is printed as `allow`; with it off, an allow produces no decision. `ask` and `deny` are always decisions.

The placeholders in the reason texts below are:

- `<score>`: CARE's aggregate score as logged, in its shortest decimal form (`0.345`).
- `<band>`: the provisional verdict of the effective mode, `ALLOW`, `WARN` or `DENY`.
- `<rules>`: the ids of the fired rules joined by commas, or `none`.
- `<skip>`: the skip predicate that fired, or `none`.
- `<reason>`: the unscorable reason from the routing table.

**Scored Bash call with no judge record:**

| Final verdict | `permissionDecision` | Reason |
|---|---|---|
| `allow` with `decide_all` on | `allow` | `cancelli (CARE): ALLOW, score <score> [<band>], rules <rules>` |
| `allow` with `decide_all` off | no decision | |
| `deny` | `deny` | `cancelli (CARE): DENY, score <score> [<band>], skip <skip>, rules <rules>` |
| `unadjudicated` | `ask` | `cancelli (CARE): WARN, score <score>, no judge configured; rules <rules>` |
| `ask` | `ask` | `cancelli (CARE): WARN, score <score>, judge failed; rules <rules>` |

The `deny` row covers a CARE DENY and a WARN that a skip predicate resolved. The `ask` row is the case where the judge was asked but ended without a judge record, because its worker thread timed out or could not start.

**Any call with a judge record** (a Bash WARN or an unscorable call that the Jev backend answered or failed on):

| Judge record | `permissionDecision` | Reason |
|---|---|---|
| verdict `deny` or `ask` with a tier | that verdict | `cancelli: Jev <tier>: <tier rule> -> <verdict>; <CARE part>` |
| verdict `allow` with `decide_all` on | `allow` | `cancelli: Jev <tier>: <tier rule> -> allow; <CARE part>` |
| verdict `allow` with `decide_all` off | no decision | |
| carries an error (the verdict is then `ask`) | `ask` | `cancelli: Jev unavailable (<error>) -> ask; <CARE part>` |

`<tier>` and `<tier rule>` are the tier name and the tier's predicate text from the judge record. A record with neither an error nor a tier is described as just `Jev`. `<CARE part>` says what CARE made of the call:

- scored Bash call: `CARE WARN score <score>, rules <rules>`
- unscorable call: `CARE cannot score this call (<reason>), treated as WARN (D21)`

**Unscorable call with no judge record:**

| Final verdict | `permissionDecision` | Reason |
|---|---|---|
| `unadjudicated` | `ask` | `cancelli: no judge configured -> ask; <CARE part>` |
| `ask` | `ask` | `cancelli: <backend> failed -> ask; <CARE part>` |
| `allow` with `decide_all` on | `allow` | `cancelli: <backend> -> allow; <CARE part>` |
| `allow` with `decide_all` off | no decision | |
| `deny` | `deny` | `cancelli: <backend> -> deny; <CARE part>` |

`<backend>` is the judge outcome's backend name, or `judge` when it has none. With the two built-in backends only the first two rows can occur: the stub yields `unadjudicated`, and a Jev call whose worker timed out yields `ask`. `[inferred]`

**Skipped tool:** no decision.

**Printed form.** A decision is printed as one line of compact JSON followed by a newline, and nothing else is ever written to stdout by `cancelli hook`:

```json
{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"ask","permissionDecisionReason":"cancelli: Jev unavailable (no Jev API key: $TYPESAFE_API_KEY is unset and judge.api_key_file is not configured) -> ask; CARE WARN score 0.345, rules SE-P-103"}}
```

The example is what the templates above give for `rsync -avz ./data user@host:/backup/` under the default configuration with no API key.

### Failing open

Every invocation of `cancelli hook` exits with status 0. An internal error never produces a decision.

| Failure | What happens |
|---|---|
| stdin cannot be read | error record, empty stdout |
| stdin is not valid JSON, or is JSON but not an object | error record, empty stdout |
| the CARE analysis returns an error (only a failure to load the embedded rule bank can cause one) | error record, no event record, empty stdout |
| a panic anywhere while handling the call | the default panic message is silenced, an error record is written, stdout and stderr stay empty |
| a flag after `cancelli hook` that cannot be parsed | the usage message goes to stderr, stdout stays empty, nothing is logged because the configuration is never loaded |
| an environment variable that is not valid UTF-8 | the variable is ignored |
| the config file is unreadable or invalid | defaults apply ([tunables](../tunables/lld.md)) and each diagnostic is written as a record ([logging](../logging/lld.md)) |
| a log record cannot be written | the record is dropped and the call carries on ([logging](../logging/lld.md)) |

The error records are specified by [logging](../logging/lld.md).

A judge failure is not an internal error. It yields the verdict `ask` (D15, owned by [judge](../judge/lld.md)), so in enforce mode the user is prompted. In enforce mode an internal error prints nothing, which hands the call to Claude Code's normal permission rules.

### Command surface

```
cancelli hook      [--dry-run] [--mode <strict, balanced or auto>] [--decide-all]
cancelli analyze   <command> [--mode <strict, balanced or auto>]
cancelli judge     <command> [--transcript PATH] [--request TEXT] [--decide-all]
cancelli config    [--init]
cancelli eval      --logs <files…> --config <path> [--offline] [--json]
cancelli calibrate --reference <files…> --out <file> [--offline] [--pairs-out F]
                   [--model M] [--holdout 0.25] [--seed 42] [--limit N] [--min-pairs 10]
```

| Subcommand | Purpose | Detailed in |
|---|---|---|
| `hook` | Handle one `PreToolUse` payload from stdin. `--dry-run` forces dry-run, `--mode` sets the mode for this call, `--decide-all` forces `decide_all` on. | this node |
| `analyze` | Print the full CARE analysis of one command as indented JSON. It honours the config file and `--mode`, uses the stub judge and so never contacts a backend: an unresolved WARN is shown as `unadjudicated`. Nothing is logged. | this node; the content of the analysis in [care_scoring](../care_scoring/lld.md) |
| `judge` | Send one command to the Jev backend whatever CARE would say about it, and print the judge record as indented JSON. `--transcript` supplies a session transcript for context, `--request` supplies the user request in place of the transcript's prompts, `--decide-all` forces `decide_all` on for the record's `would_emit`. Nothing is logged. | this node; the record in [judge](../judge/lld.md), the context in [judge_context](../judge_context/lld.md) |
| `config` | Print the effective configuration and where each value came from. `--init` writes a commented default file. | [tunables](../tunables/lld.md) |
| `eval` | Replay logged calls under another configuration and report which decisions change. | [eval](../eval/lld.md) |
| `calibrate` | Fit a calibration file for a judge backend. | [calibration](../calibration/lld.md) |

`cancelli judge` always uses the Jev backend, including when `judge.backend` is `stub`. `[inferred]`

`--help` and `--version` are provided by the argument parser.

### Exit codes

| Invocation | Exit status |
|---|---|
| `cancelli hook`, in every case above | 0 |
| `analyze` | 0, or 1 when the analysis fails |
| `judge` | 0 when the printed judge record has no error, 1 when it has one |
| `config` | 0. `config --init` exits 1 when it cannot write the file. |
| `eval`, `calibrate` | 0, or 1 on failure |
| arguments that cannot be parsed, for any subcommand other than `hook` | 2 |
| `--help`, `--version` | 0 |

A subcommand that exits 1 prints `cancelli: <error>` on stderr. `judge` is the exception when the failure is in the judge record: the record is printed on stdout as usual and the status alone reports it.

### Packaging and install

The crate is a library plus a binary of the same name (D8). The library, rooted at `src/lib.rs`, holds the pipeline, the hook, logging, configuration, the judge, eval and calibrate. The binary, `src/main.rs`, defines the command line, reads stdin, guards the hook against panics, prints what the library returns and sets the exit status.

`cargo install --path .` builds `~/.cargo/bin/cancelli` (D9). Nothing the binary needs at run time lives in the source checkout. Four data files are compiled in with `include_str!`:

| File | Embedded as | Used by |
|---|---|---|
| `data/rule_provenance.json` | `rules::RULES_JSON` | the CARE rule bank |
| `data/judge_system.txt`, `data/judge_user.txt` | `resolution::JUDGE_SYSTEM`, `resolution::JUDGE_USER_TEMPLATE` | the CARE judge prompt |
| `data/jev/v1_policy_distilled.yaml` | `jev::rubric::RUBRIC_YAML` | the Jev rubric |

As a hook, cancelli reads only the config file if there is one, the session transcript named by the payload, and the optional key, rubric and calibration files named by the configuration. It writes only the log.

## Shape

**`src/main.rs`** (the binary)

- `Cli`, `Cmd`: the clap definitions. `Cmd` has one variant per subcommand: `Hook`, `Judge`, `Analyze`, `Config`, `Eval`, `Calibrate`.
- `ModeArg`: the `--mode` values, converted to `policy::Mode`.
- `main() -> ExitCode`: parses the arguments and dispatches. For `Hook` it installs a silent panic hook, captures the environment, reads stdin, calls `hook::run` inside `catch_unwind`, prints `HookOutput.stdout` when it is not empty, and returns success in every case. On a parse error it prints clap's message and returns success when the first argument is `hook` or the message is help or version text, and 2 otherwise.

**`src/lib.rs`**: declares the public modules and `VERSION`, the crate version.

**`src/hook.rs`** (the hook)

| Item | Role |
|---|---|
| `HookArgs { dry_run, mode, decide_all }` | The hook's flags as parsed. |
| `HookOutput { stdout }` | What the hook prints. Empty means print nothing. |
| `run(stdin, args, env) -> HookOutput` | One invocation: load the configuration, parse the payload, call `evaluate_call`, write the records, return the decision text unless in dry-run. |
| `load_config(env, args) -> Loaded` | Load the configuration with the hook's flags as overrides and write its diagnostics to the log. |
| `evaluate_call(payload, loaded, env, judge) -> Evaluated` | The whole decision path for one parsed payload: routing, CARE, the judge, the decision and the records. Writes nothing and prints nothing. |
| `Evaluated { errors, event, decision }` | The result: error records in order, the event record (none when the analysis failed), and the decision JSON (none when there is no decision). |
| `JudgeFactory` | A function from the configuration and a context source to a judge and its timeout. The hook passes `adjudicator`; eval passes a replay judge. |
| `adjudicator(config, env, source)` | Build the configured judge for one call: the stub, or the Jev backend with its settings, key and context source. |
| `jev_settings(config)` | The Jev settings taken from the configuration, shared with eval and calibrate. |
| `decision_output(analysis, decide_all)` | The decision for a scored Bash call. |
| `unscored_decision_output(outcome, reason, decide_all)` | The decision for an unscorable call. |
| `error_record`, `log_error` | Build and write an error record for a fail-open path. |
| `judge_cli(command, transcript, request, decide_all, env)` | The `judge` subcommand: one Jev call, nothing logged. |

Private helpers: `jev_output` builds the reason from a judge record, `emit` builds the `hookSpecificOutput` object, `emitted` extracts `permissionDecision` for `would_emit`.

**Types from other nodes that cross this boundary**

- `config::Env`, `config::CliOverrides`, `config::Loaded`, `config::Config`: the captured environment, the flag overrides and the loaded configuration ([tunables](../tunables/lld.md)).
- `engine::analyze`, `engine::Options`, `engine::Analysis`: the CARE entry point, its per-call options (mode, home directory, judge, judge timeout, CARE tunables) and its result ([care_scoring](../care_scoring/lld.md)).
- `resolution::Final`: the final verdict, `Allow`, `Deny`, `Ask` or `Unadjudicated`. `resolution::JudgeInput`, `resolution::JudgeOutcome`, `resolution::run_judge`, `resolution::Adjudicator`, `resolution::StubAdjudicator`, `jev::Action`, `jev::JevAdjudicator`, `jev::JudgeRecord`: the judge interface ([judge](../judge/lld.md)).
- `jev::transcript::ContextSource { transcript_path, tool_use_id, request_override }`: where the judge's context comes from ([judge_context](../judge_context/lld.md)).

**Data flow**

```
main (src/main.rs)
  parse arguments ── error ─▶ print it; exit 0 for `hook`, help or version, else 2
  Cmd::Hook: silence panics, capture the environment, read stdin
    catch_unwind( hook::run(stdin, args, env) ) ─▶ print stdout if not empty; exit 0

hook::run
  load_config            ─▶ Loaded; diagnostics written to the log
  parse stdin as an object ── failure ─▶ error record; empty output
  evaluate_call          ─▶ Evaluated { errors, event, decision }
  write errors, then the event
  return the decision text unless dry_run

hook::evaluate_call
  Bash with a usable command?
    yes ─▶ engine::analyze(command, Options)        ─▶ Analysis
           decision_output(Analysis, decide_all)     ─▶ decision
    no  ─▶ tool in skip_tools?
             yes ─▶ event with the input only; no decision
             no  ─▶ resolution::run_judge(judge, JudgeInput { Action::Tool, no prompt }, timeout)
                    unscored_decision_output(outcome, reason, decide_all) ─▶ decision
```

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|---|---|---|---|
| D3, D21 Tool scope and unscorable calls | Bash commands are scored by CARE and no other tool is. Any call CARE cannot score (every non-Bash tool, and a Bash call whose command is missing, not a string, empty or blank) counts as a WARN and goes to the judge, whose verdict decides. `[jev] skip_tools`, empty by default, exempts tools by name. | Log every non-Bash call raw and make no decision on it. This remains available per tool through `skip_tools`. | not recorded |
| D6 Mode | Dry-run. `dry_run` is true unless configured otherwise, the registered command is `cancelli hook --dry-run`, and it never prints a decision. Enforce mode is built but not registered. | not recorded | `docs/DESIGN.md` records none. `README.md` says the judge's thresholds are calibrated on a synthetic corpus and are to be re-validated on the user's own dry-run data before enforcing. |
| D17 Judge in dry-run | The judge is called for real on every call routed to it, and its full record is logged. No decision is printed. | not recorded | not recorded |
| D13 What an allow emits | Configurable through `decide_all` and `--decide-all`. On, an allow is printed as `permissionDecision: "allow"`, which skips Claude Code's prompt. Off, nothing is printed, so Claude Code's normal permission rules decide. `ask` and `deny` are always printed. Nothing is printed in dry-run. | The two fixed behaviours named in the decision's title: always decide, or always pass. | not recorded |
| D22 cancelli decides everything | `decide_all` is on by default and applies to a CARE ALLOW as well as to a judge allow: CARE ALLOW gives `allow`, CARE DENY gives `deny`, a WARN goes to the judge and its verdict is printed as it is. `decide_all = false` gives the silent pass-through of allows. A `skip_tools` call prints nothing either way. | `decide_all` off by default and applying only to the judge's allow, with a CARE ALLOW always silent. This is what `decide_all = false` now selects, called the auto-mode profile. | not recorded. `docs/DESIGN.md` records the intended setting: Claude Code in permission mode `default` or `acceptEdits` rather than `auto`, switched in the same step as leaving dry-run. |
| D8 Crate structure | A library plus a thin binary. All logic is in the library, and `src/main.rs` parses arguments and calls into it. | not recorded | not recorded |
| D9 Install | `cargo install --path .` gives `~/.cargo/bin/cancelli`. Nothing may depend on the source checkout at run time: rules, prompt and rubric are embedded with `include_str!`. | not recorded | not recorded |
| Fail open (`docs/DESIGN.md`, "Implementation defaults") | Any internal error: an error record, exit status 0, no stdout. | not recorded | "A hook must never break the session." |
| Hook contract: unknown fields | Fields cancelli does not know are ignored, and the payload's key names are kept in the log. | not recorded | not recorded |
| Hook contract: a WARN with no judge | An `unadjudicated` WARN is printed as `ask`. | not recorded | not recorded |
| Registration (`README.md`) | cancelli does not modify Claude Code's settings. The user adds the hook entry. | not recorded | not recorded |
| A bad flag on `cancelli hook` `[inferred]` | Exit status 0, unlike every other subcommand. | Exit status 2, the argument parser's default. | Code comment in `src/main.rs`: in hook context a bad flag must not break the session. |
| Panics `[inferred]` | The default panic message is silenced, the panic is caught, and an error record is written. | not recorded | Code comment in `src/main.rs`: fail open on panics too. |
| One decision path `[inferred]` | `hook::evaluate_call` computes the records and the decision without I/O, and both the hook and `cancelli eval` call it. | not recorded | Code comment in `src/hook.rs`: so that eval measures exactly what the hook does. |

## Open Questions & Future Decisions

- `hook_event_name` is not checked. A payload for another hook event would be routed as a `PreToolUse` call. No decision is recorded either way. `[inferred]`
- `cancelli judge` ignores `judge.backend` and always calls the Jev backend. It is not recorded whether that is intended. `[inferred]`
- A bad flag on `cancelli hook` leaves no trace in the log, only the usage message on stderr, because the failure comes before the configuration is loaded. `[inferred]`
- `--decide-all` can only turn `decide_all` on. With the default already on, the flag matters only when the config file sets it false, and there is no flag for the opposite. `[inferred]`

### Deferred

- **Registering the hook in enforce mode.** D6 keeps the registered hook in dry-run. `README.md` makes re-validating the judge's thresholds on the user's own dry-run data the precondition, and D22 pairs leaving dry-run with moving Claude Code to permission mode `default` or `acceptEdits`.

## References

- [specs.md](specs.md): the EARS specs of this node.
- [HLD](../hld.md), [care_scoring](../care_scoring/lld.md), [judge](../judge/lld.md), [judge_context](../judge_context/lld.md), [logging](../logging/lld.md), [tunables](../tunables/lld.md), [eval](../eval/lld.md), [calibration](../calibration/lld.md).
- `src/main.rs`, `src/lib.rs`, `src/hook.rs`: the code of this node. `src/resolution.rs` (`Final`, `JudgeOutcome`, `run_judge`), `src/engine.rs` (`analyze`) and `src/config.rs` (`load`, `Env`) are what it calls.
- `tests/e2e.rs`, `tests/jev_e2e.rs`, `tests/install.rs`: the end-to-end tests of the hook, of emission and routing with a judge, and of the installed binary.
- `README.md`: "Install", "Register as a hook", "CLI", "Enforce mode".
- `docs/DESIGN.md`: decisions D3, D6, D8, D9, D13, D17, D21, D22, and the sections "Hook contract" and "Implementation defaults".
- `Cargo.toml`: the package, edition 2024.
