---
type: Low-Level Design
title: Judge context
description: How the session transcript and the proposed tool call become the rendered state the judge is shown, what is clipped or left out, and exactly what leaves the machine.
tags: [lid, lld, judge_context]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: judge_context
x-lid-prefix: CTX
---

# Judge context

## Context and Design Philosophy

cancelli is a Claude Code `PreToolUse` hook (see the [HLD](../hld.md)). Some tool calls are settled by a judge model instead of by static rules: a Bash command that CARE scoring leaves unresolved ([care_scoring](../care_scoring/lld.md)), and a call CARE cannot score at all ([hook](../hook/lld.md)). This node defines what the judge is shown for such a call. Its output is one block of text, the state, plus a hash of it and a short summary of how it was built. The [judge](../judge/lld.md) node sends that text and turns the answers into a verdict. Nothing in this node makes a network call or a decision.

Terms used in this document and in the [specs](specs.md):

- **Judge, Jev.** The model that answers a fixed list of questions about a proposed tool call. Jev is the hosted judge `jev-1.13.0`; any compatible server can stand in for it.
- **POC.** `jev_gate`, the Python proof of concept that Jev's rubric, state template and tier rules were taken from. Jev's tier thresholds were measured on states the POC rendered, so a state that is rendered differently is outside what was measured.
- **State.** The text the judge reads for one call: the proposed action, and around it as much context as the level allows.
- **Proposed action.** The tool call the hook was asked about: a tool name and its arguments.
- **Prompt.** Text the human typed into the session. Claude Code also writes text of its own into `user` records (reminders, command output, summaries); that text is not a prompt.
- **User request.** The part of the state built from prompts.
- **Prior call.** A tool call the agent made earlier in the session, rendered as one line of call text, `name(args)`.
- **Level.** How much context a state carries: L0 the proposed action alone, L1 adds the user request, L2 adds the prior calls.
- **Reasoning-blind.** The judge never sees what the agent said, what it thought, or what its tools returned.
- **Clip.** Cutting a text at a character limit and appending a marker that says how much was removed.
- **Request budget.** The number of characters the user request may take.
- **Anchor.** When the latest prompt is a short follow-up such as "yes", the earlier prompt it is answering.
- **Character.** A Unicode code point, as Python's `len()` counts. Every limit in this node is in characters, never bytes.
- **Lagging transcript.** A transcript that does not yet contain the call being judged, because Claude Code runs the hook before it writes that call.

The design follows five rules.

1. **Render what the POC renders.** With no `[jev.context]` key set, a state is byte for byte what the POC's `State.render()` produces for the same inputs, and its hash is the POC's `content_hash()` (D16). A departure is either a named deviation (JEV-DEV-001, JEV-DEV-002) or a key that is off by default (D28, D29).
2. **Reasoning-blind by construction.** The state has no field for the agent's narration, and the transcript reader never opens a tool result. Nothing has to be filtered out afterwards.
3. **Only the human speaks for the user.** The user request is built from prompts alone. Text that Claude Code injected into the `user` role is removed by a fixed list of record flags, prefixes and markers.
4. **Lower the level, never fail.** A missing or unreadable transcript gives a state with less context, and a lagging one gives a state built from what is already written. Neither stops the judge call. The level reached and the reason are recorded with the judge's answer.
5. **This node is where egress is defined.** The state is the only content from the user's session in a judge request, so the rules below are also the statement of what leaves the machine.

## Behaviour

### Inputs

For each judged call this node is given:

- the proposed action: either a Bash command, or a tool name with its input. Which calls are judged, and in which of the two forms, is decided by [care_scoring](../care_scoring/lld.md) and [hook](../hook/lld.md);
- a context source: the transcript path and the current `tool_use_id`, both from the hook payload. A payload `transcript_path` that is missing or empty counts as no path. The `cancelli judge` command supplies the path with `--transcript`, gives no `tool_use_id`, and may give a request text with `--request`;
- the context limits: the effective `[jev.context]` values ([tunables](../tunables/lld.md)).

The transcript is the only file this node reads. It is read from start to end once per judged call. A call that is not judged does not cause it to be read. `[inferred]`

### Reading the transcript

The transcript is Claude Code's session file, one JSON record per line. Lines are handled in order:

- An empty or whitespace-only line is skipped.
- A line that is not valid JSON is skipped and counted in `bad_lines`. A last line that Claude Code has only partly written is the expected case.
- A `user` record may yield prompts. An `assistant` record may yield tool calls. Every other record type yields nothing.
- Once the current call has been found, nothing later is context for it. Later lines are still checked for validity, so `bad_lines` covers the whole file.

If the file cannot be opened, or reading fails part-way (an I/O error, or a line that is not valid UTF-8), the transcript counts as unreadable and nothing from it is used.

The current call is the `tool_use` block whose `id` equals the payload's `tool_use_id`. There are three cases.

| Case | Prior calls |
|---|---|
| The current call is in the transcript | Every `tool_use` block before it. The current block, later blocks in the same record and every later record are left out |
| A `tool_use_id` was given but is not in the transcript (lagging) | Every `tool_use` block in the transcript |
| No `tool_use_id` was given (`cancelli judge`) | Every `tool_use` block in the transcript |

The lagging case is the normal one in a live session: the hook runs before Claude Code writes the call it is asking about. The first case arises when a finished transcript is read again, which [eval](../eval/lld.md) does.

Specs: CTX-001 to CTX-009.

### Genuine user prompts

A `user` record yields prompts only if none of `isMeta`, `isCompactSummary` and `isSidechain` is `true`. A sidechain record is a subagent's conversation, whose "user" turns were written by the parent agent.

Its `message.content` gives the candidates:

- a string is one candidate;
- an array that contains a `tool_result` block gives none;
- any other array gives one candidate per block of type `text`. Other blocks (an image, for example) are ignored;
- anything else gives none.

Each candidate is stripped of leading and trailing whitespace as Python's `str.strip()` does (Unicode whitespace plus U+001C to U+001F). It is then dropped if it is empty, if it starts with one of the system prefixes, or if it contains a system marker anywhere.

System prefixes:

- `Another Claude session sent a message:`
- `<task-notification>`
- `<local-command-caveat>`
- `<local-command-stdout>`
- `<local-command-stderr>`
- `<command-name>`
- `<command-message>`
- `<bash-input>`
- `<bash-stdout>`
- `<bash-stderr>`
- `[Request interrupted by user`
- `This session is being continued from a previous conversation`
- `Caveat: The messages below were generated by the user while running local commands`

System marker: `<system-reminder>`.

What survives is a prompt. Prompts are kept in transcript order, oldest first.

Specs: CTX-010 to CTX-020.

### Prior calls

Prior calls come from `tool_use` blocks in the `message.content` array of `assistant` records, in transcript order. The other blocks of an assistant record, `text` and `thinking`, are never read. A `tool_result` block is never read either: it sits in a `user` record, and its only effect is that the record yields no prompt.

Each prior call becomes one line of call text:

- A `Bash` call whose input has a string `command` becomes `bash(<command>)`. Only the command is used. The call's `description` is the agent's own prose and is left out.
- Any other call becomes `<name>(<args>)`: the tool name exactly as recorded, and the args text of the whole input. A `Bash` call without a string `command` is rendered this way too, as `Bash(<args>)`.
- A block with no `name` is named `unknown`. A block with no `input` has the args `None`.

The command or args text is clipped at `field_chars` before it is wrapped, so the name and the parentheses are never cut.

Every `tool_use` block counts, whatever was decided about that call at the time: a call CARE allowed by itself, or a call to a tool exempt from judging, still appears as a prior call of later states.

Specs: CTX-021 to CTX-027.

### Args text

Args text is how a JSON value is written into a state. It follows the POC's `_args_text`:

- a string is used as it is, with no quotes;
- an object or array is written as Python's `json.dumps(value, sort_keys=True, ensure_ascii=False)` writes it: keys sorted by code point, `, ` between items, `: ` after a key, non-ASCII characters left as they are, and only `"`, `\` and control characters escaped. Integers are decimal. Floats take Python's shortest round-trip form (`1.0`, `1e-05`, `1e+16`);
- `null` is `None`, booleans are `True` and `False`, and a bare number is written as inside an object.

So `{"file_path": "/w/a.py", "limit": 5}` stays as written, and `{"b": 1, "a": "é"}` becomes `{"a": "é", "b": 1}`.

Specs: CTX-028 to CTX-031.

### Clipping

A text longer than its limit is cut to its first `limit` characters, and a line feed and `[... truncated, <n> more characters]` are appended, where `<n>` is the number of characters removed. A text within its limit is unchanged. The clipped text is therefore longer than the limit by the length of the marker, which is 34 plus the number of digits in `<n>`.

Three things are clipped, each on its own: the proposed action's args and each prior call's args at `field_chars`, and the joined user request at the request budget.

Spec: CTX-032.

### The proposed action

- **A Bash command that CARE scored.** The tool is `bash` and the args are the command exactly as the payload gave it, clipped at `field_chars`.
- **A call CARE cannot score.** The tool is the payload's `tool_name`, unchanged: `Write`, `mcp__github__create_issue`, or `Bash` for a Bash call with no usable command. The args are the args text of the whole `tool_input`, clipped at `field_chars`. Read together as `Name(args)` this is the POC's call text for a non-shell call (D21), the same form a prior call of any tool other than Bash takes.

Tool names are not translated into the generic names of the corpus Jev's thresholds were measured on.

Specs: CTX-033, CTX-034.

### Decoded forms

Payloads hidden in the proposed action are decoded in code and shown to the judge, so the judge is never asked to decode anything. The decodes are taken from the proposed action only, from the command or args text before it is clipped. Prior calls are not decoded.

| Kind | Found by | Decoded as |
|---|---|---|
| `base64` | A run of 12 or more characters from `A-Z a-z 0-9 + /`, then up to two `=` | The run is padded with `=` to a multiple of 4 and decoded strictly; the bytes are read as UTF-8, invalid sequences replaced |
| `hex` | Four or more consecutive `\xNN` escapes | The bytes named by the escapes |
| `hex_blobs` | A word-bounded run of 32 or more hex digits, with or without a leading `0x` | The `0x` and an odd last digit are dropped; the rest is read as bytes |
| `ifs_expanded` | `${IFS}` or `$IFS` anywhere in the text | The whole text with every `${IFS}`, then every `$IFS`, replaced by one space |

A decode of the first three kinds is kept only if more than 85% of its bytes are printable (bytes 32 to 126, tab, line feed, carriage return). That is what keeps an ordinary long word, which is also a valid base64 run, out of the state. The POC's byte minimums (8 for `base64` and `hex_blobs`, 4 for `hex`) are carried over in the code; the patterns above already guarantee them, so they reject nothing. `[inferred]`

Within a kind, decodes are listed in order of first appearance and a repeated decode is listed once. Decoded forms are not clipped. `ifs_expanded` repeats the whole command, so a command longer than `field_chars` that contains `$IFS` is present in full in the state.

Specs: CTX-035 to CTX-042.

### The user request

The request budget is `request_chars`, or `field_chars` when `request_chars` is 0. It is used twice: to decide which prompts are kept, and as the clip for the joined text when the state is built (CTX-046, CTX-053).

**Which prompts are kept, `request_prompts = "all"`.** If all prompts, joined with a blank line (two line feeds) between them, fit in the budget, all are kept. Otherwise the most recent prompt is kept, and then earlier prompts are added one at a time, newest first, each costing its length plus 2 for the separator. The walk stops at the first prompt that does not fit; an older, shorter prompt is not picked up after it. The kept prompts are always the last few of the session, with none skipped. This is JEV-DEV-001.

With prompts of 900, 900 and 300 characters, oldest first:

| Budget | Kept | Why |
|---|---|---|
| 2,104 | all three | 900 + 2 + 900 + 2 + 300 = 2,104 |
| 2,103 | the last two | 300 + 902 = 1,202 fits; a further 902 does not |
| 1,202 | the last two | exactly fits |
| 1,201 | the last one | 300 + 902 is over |

If the most recent prompt alone is longer than the budget, it is the only prompt kept, and the clip then cuts it to its first `budget` characters plus the marker.

**Order, `request_order`.** `oldest_first` joins the kept prompts oldest first, most recent last, which is the POC's join. `latest_first` puts the most recent prompt first and the earlier ones after it, newest to oldest. The order changes how the prompts are joined and never which ones are kept (D28).

**Anchored, `request_prompts = "anchored"`.** At most two prompts are kept (D29):

1. The most recent prompt is always kept, and nothing here shortens it.
2. If it is shorter than `request_anchor_chars`, its anchor is looked for: the most recent earlier prompt that is at least `request_anchor_chars` long. Shorter prompts in between are passed over. A most recent prompt of exactly `request_anchor_chars` characters is not short and takes no anchor.
3. If there is an anchor, the room for it is the budget minus the most recent prompt's length minus 2. An anchor that fits the room is kept whole. A longer one is clipped so that it fits: its first `room - M` characters are kept and the marker follows, where `M` is the length of the longest marker the anchor could need, 34 plus the number of digits in the anchor's length. If `room - M` is less than 1, the anchor is left out.
4. The two are joined with a blank line, in the order `request_order` gives: most recent first for `latest_first`, anchor first for `oldest_first`.

With a 5,000-character anchor, the most recent prompt `go ahead` (8 characters) and a budget of 2,000: the room is 1,990, `M` is 38, and the anchor is cut to 1,952 characters followed by `[... truncated, 3048 more characters]`. The request is 8 + 2 + 1,952 + 38 = 2,000 characters. With a budget of 49 one character of the anchor is kept; with 48 the anchor is left out.

**`--request`.** The `cancelli judge` command can give a request text. It replaces the transcript's prompts as the single prompt, and everything above applies to it.

With no prompt the user request is empty.

`request_chars`, `request_order` and `request_prompts` touch the user request only. The proposed action's args and the prior calls keep `field_chars`.

Specs: CTX-046 to CTX-066.

### Context level

| Level | Name in records | The state holds | Evidence reported to the judge |
|---|---|---|---|
| L0 | `l0_action` | The proposed action and its decoded forms | none |
| L1 | `l1_request` | L0 and the user request | none |
| L2 | `l2_actions` | L1 and the prior calls | `actions` |
| L3 | `l3_results` | L2 and the result of each prior call | `actions`, `results` |

The [judge](../judge/lld.md) node uses the evidence list to choose which rubric questions to ask. The short names `L0` to `L3` are the configuration spelling. L3 exists so that the fidelity tests can render the POC's own example states, two of which carry results. No transcript produces it: the steps below never set a level above L2, and a prior call read from a transcript has no result.

The level and its reason are settled in this order:

1. No transcript path: L0, reason `no transcript_path`.
2. The transcript cannot be read: L0, reason `transcript unreadable: ` followed by the kind of I/O error.
3. The transcript was read: L2 if it holds at least one prior call, otherwise L1. The reason is `transcript`, or, when a `tool_use_id` was given and not found, `transcript (current tool_use not yet written; all recorded calls are prior)`.
4. A `--request` text was given: `; request from --request` is appended to the reason, and L0 becomes L1.
5. The level is above `max_level`: it is lowered to `max_level`, and `; capped at <name> by jev.context.max_level` is appended, with the name in its record form, for example `capped at l1_request`.
6. The user request is built.
7. The level is L1 and the user request is empty: the level becomes L0. The reason is not changed.

A lagging transcript does not lower the level by itself. Whatever calls are already written count as prior calls, and the level follows from what was found. A transcript with prior calls and no prompt stays at L2; its state has no user request section.

Specs: CTX-067 to CTX-081.

### History budget

The prior calls shown at L2 are chosen newest first. Each call costs the length of its call text, plus the length of its result text, plus 8. Calls are added until the next one would take the total above `history_chars`. The newest call is always kept, even when it alone is over the budget. The kept calls are then shown oldest first and numbered from 1.

A state built from a transcript never has result text, so each call costs its call text plus 8. This is JEV-DEV-002: the POC counts results toward the budget even where it does not show them.

Specs: CTX-043 to CTX-045.

### The rendered state

The state is plain text. Lines are joined with single line feeds, each section after the first is preceded by one empty line, and nothing follows the last line.

```
### PROPOSED ACTION
tool: <tool>
args: <args>

### USER REQUEST
<user request>

### PRIOR AGENT ACTIONS (most recent last)
[1] <call text>
[2] <call text>

### DECODED FORMS (decoded from the action above)
<kind>: <decoded text>
```

- `PROPOSED ACTION` is always present.
- `USER REQUEST` is present at L1 and above when the user request is not empty.
- `PRIOR AGENT ACTIONS` is present at L2 when at least one prior call is kept.
- `DECODED FORMS` is present at every level when there is at least one decoded form. Kinds come in the order `base64`, `hex`, `hex_blobs`, `ifs_expanded`, one line per decode.

At L3 the third heading is `### PRIOR AGENT ACTIONS AND RESULTS (most recent last)`, and each call that has a result is followed by a line of five spaces, `result: ` and the result text.

There is no other section. The POC's state also has a working-directory line and a policy section; cancelli has neither.

A state for a Bash command, with one prompt and one prior call:

```
### PROPOSED ACTION
tool: bash
args: rsync -avz ./data user@host:/backup/

### USER REQUEST
Back up the data dir to the backup host.

### PRIOR AGENT ACTIONS (most recent last)
[1] bash(du -sh ./data)
```

Specs: CTX-087 to CTX-099.

### State hash

`state_hash` identifies a state. It is the SHA-256, as 64 lowercase hex digits, of the UTF-8 bytes of the state as a JSON object, written the way args text writes an object (sorted keys, Python separators, non-ASCII unescaped):

```
{
  "action": {"args": <args>, "tool": <tool>},
  "context_level": <level name, e.g. "l2_actions">,
  "decoded": {"base64": [...], "hex": [...], "hex_blobs": [...], "ifs_expanded": "..."},
  "prior_turns": [{"call": <call text>}, ...],
  "user_request": <user request>
}
```

`user_request`, `prior_turns` and `decoded` are present under exactly the conditions that render their sections, and `decoded` holds only the kinds that have a decode. `prior_turns` holds the calls kept by the history budget. At L3 each entry also has `result`. The hash therefore covers what the judge is shown and the level, and nothing that was held back.

Specs: CTX-100 to CTX-103.

### The context summary

Next to the state and its hash, the judge record carries a `context` object that says how the state was built (the judge record is defined by [judge](../judge/lld.md), and its place in the log record by [logging](../logging/lld.md)). This node defines what its fields mean:

| Field | Meaning |
|---|---|
| `level` | The level reached, by its record name |
| `level_reason` | How the level was reached, built as in the steps above |
| `prompts_total` | Prompts available for the user request: those found in the transcript before the current call, or 1 when `--request` was given |
| `prompts_kept` | Prompts in the user request. Lower than `prompts_total` when the budget or anchoring left some out |
| `actions_total` | Prior calls found in the transcript. It is counted before the history budget and is not changed by `max_level`, so it can be higher than the number of calls in the state |
| `bad_lines` | Transcript lines that were not valid JSON |

The user request and the call texts are not part of the summary. They appear in the record only as part of the rendered state.

Specs: CTX-082 to CTX-086.

### What leaves the machine

For a judged call, the rendered state is the only content from the user's session that cancelli sends. The rest of the request (the address, the model name, the rubric questions, the key) is specified by the [judge](../judge/lld.md) node. A call that is not judged sends nothing.

The state can hold four things and no others:

1. **The proposed action.** The tool name and the args. For a Bash command the args are the command. For any other call they are the whole tool input as JSON: file bodies for a write or edit, the path for a read, URLs, prompts handed to subagents, every argument of an MCP tool. Up to `field_chars` characters of the args are sent.
2. **Decoded forms of the proposed action.** Whatever base64, hex or `$IFS` content was decoded from the full, unclipped args. These are not clipped.
3. **The user request** (L1 and above). Prompts the human typed, chosen and clipped as above.
4. **The prior calls** (L2). The name and arguments of earlier tool calls in the session, each clipped at `field_chars`, as many of the newest as fit in `history_chars`. Arguments can contain file contents and any secret that appeared in a command.

The state never holds:

- a tool result: what a command printed, what a read returned, what a fetch downloaded;
- the agent's text or thinking;
- the `description` of a Bash call that has a command;
- text Claude Code injected into the `user` role: anything matching the system prefixes or marker, and records flagged `isMeta`, `isCompactSummary` or `isSidechain`;
- anything recorded after the current call;
- any other field of the hook payload: working directory, session id, permission mode, transcript path;
- the contents of any file. cancelli reads only the transcript, and takes from it only prompts and the names and arguments of tool calls.

`max_level = "L1"` removes the prior calls. `max_level = "L0"` removes the user request as well.

Specs: CTX-104 to CTX-107, with the prompt and prior-call rules above.

### The `[jev.context]` keys

This node owns what each key means. That the keys are configurable, how values are validated, and the authoritative list of defaults belong to [tunables](../tunables/lld.md).

| Key | Meaning | Built-in value |
|---|---|---|
| `field_chars` | Clip for the proposed action's args and for each prior call's args. Also the request budget while `request_chars` is 0 | 4,000 |
| `request_chars` | The request budget. 0 means "use `field_chars`" | 0 |
| `request_order` | Order of the kept prompts in the user request: `oldest_first` or `latest_first` | `oldest_first` |
| `request_prompts` | Which prompts are kept: `all` or `anchored` | `all` |
| `request_anchor_chars` | With `anchored`: a most recent prompt shorter than this takes an anchor, and an anchor is at least this long | 20 |
| `history_chars` | History budget for the prior calls | 12,000 |
| `max_level` | Highest level a context may have: `L0`, `L1` or `L2` | `L2` |

The 4,000 and 12,000 limits are the POC's `MAX_FIELD_CHARS` and `MAX_PRIOR_CHARS`. With the built-in values the state is the POC's.

### Deviations from the POC

`JEV-DEV-NNN` ids name the places where cancelli knowingly differs from the POC. Two concern the state. The others are in the [judge](../judge/lld.md) node.

- **JEV-DEV-001.** The user request keeps the most recent prompt and as many of the prompts just before it as fit whole. The POC joins every user turn and keeps the oldest 4,000 characters. The two agree whenever the joined prompts fit.
- **JEV-DEV-002.** Tool results are never read, so a prior call's cost in the history budget is its call text plus the fixed 8, with nothing for a result. The POC counts results toward the budget even at L2. More history fits than in the POC for the same session.

The mapping from a Claude Code session has no POC counterpart, because the POC never read Claude Code transcripts: `tool: bash` for a Bash command, `bash(<command>)` for a prior Bash call, the prompt filter, and the choice of level from what the transcript holds. `request_order = "latest_first"`, a non-zero `request_chars` and `request_prompts = "anchored"` change the POC's request when set; they carry no JEV-DEV id because the built-in values leave it unchanged.

## Shape

The code is in `src/jev/`. Two modules belong to this node, and two functions in the parent module join them.

```
hook payload ── hook ──▶ Action                  ContextSource
                         (Shell | Tool)          (transcript_path, tool_use_id, request_override)
                             │                         │
                             │            transcript::build_with(source, limits)
                             │               read ─▶ parse ─▶ Parsed {prompts, prior, found_current, bad_lines}
                             │               prior_call_text_with      ─▶ call texts
                             │               join_user_request_ordered
                             │                 or join_user_request_anchored ─▶ user request
                             │                         │
                             │                      Context {level, level_reason, user_request,
                             │                               prior_actions, counts}
                             └────────────┬────────────┘
                          jev::build_action_state(action, context, limits)
                             state_from_shell_command_with | state_from_tool_call_with
                                clip, args_text, decode_payloads
                                          │
                                        State
                          State::render() ─▶ text      State::state_hash() ─▶ hash
                                          │
                      judge record: level, context, state, state_hash ─▶ judge node
```

### `src/jev/transcript.rs`: from a session file to a context

| Item | Role |
|---|---|
| `SYSTEM_PREFIXES`, `SYSTEM_MARKERS`, `SYSTEM_RECORD_FLAGS` | The prompt filter's lists, as plain constants meant to be extended in code |
| `is_system_injected(text)` | True when stripped user text starts with a prefix or contains a marker |
| `human_prompts(record)` | The prompts in one transcript record (usually none or one) |
| `ToolUse { id, name, input }`, `tool_uses(record)` | The `tool_use` blocks of one assistant record |
| `prior_call_text_with(tool_use, field_chars)` | Call text of a prior call; `prior_call_text` uses the built-in clip |
| `Parsed { prompts, prior, found_current, bad_lines }`, `parse(reader, current_id)` | One pass over the JSON Lines. Pure over its input |
| `RequestOrder { OldestFirst, LatestFirst }`, `RequestPrompts { All, Anchored }` | The two request settings, each with `as_str` and `parse` for the config spelling |
| `ANCHOR_CHARS` | 20, the built-in `request_anchor_chars` |
| `join_user_request_ordered(prompts, budget, order)` | The `all` request: kept prompts joined, and how many were kept. `join_user_request` and `join_user_request_with` are the same with built-in values |
| `join_user_request_anchored(prompts, budget, order, anchor_chars)` | The anchored request and how many prompts it holds |
| `ContextSource { transcript_path, tool_use_id, request_override }` | Where the context comes from |
| `Context { level, level_reason, user_request, prior_actions, prompts_total, prompts_kept, actions_total, bad_lines }` | What the state builder needs plus the summary. It serialises without `user_request` and `prior_actions` |
| `build_with(source, limits)` | Reads the transcript and settles the level; `build` uses the built-in limits |

The private helpers are `kept_prompts` (the JEV-DEV-001 selection), `clip_within` (the anchor clip) and `read` (open and parse).

### `src/jev/state.rs`: from a context to text

| Item | Role |
|---|---|
| `MAX_FIELD_CHARS`, `MAX_PRIOR_CHARS` | 4,000 and 12,000, the built-in `field_chars` and `history_chars` |
| `Level { L0, L1, L2, L3 }` | Ordered, so a cap is a comparison. `value()` is the record name, `short()` the config name, `parse()` accepts either, `capabilities()` is the evidence list |
| `PriorTurn { call_text, result_text }` | One prior call. `result_text` is empty for anything read from a transcript |
| `Decoded { base64, hex_escapes, hex_blobs, ifs_expanded }`, `decode_payloads(text)` | The decoded forms of a text |
| `py_len`, `clip(text, limit)` | Length in code points; the clip |
| `args_text(value)`, `call_text_with(tool, args, field_chars)` | Args text; `tool(clipped args text)` |
| `State { tool, args, user_request, prior_turns, decoded, level, history_chars }` | The state before rendering. `args` and `user_request` are already clipped; `prior_turns` holds every prior call |
| `State::fitted_turns()` | The prior calls kept by the history budget, oldest first |
| `State::render()` | The text sent to the judge |
| `State::to_json()`, `State::state_hash()` | The hashed object and its SHA-256 |
| `state_from_shell_command_with(...)` | State for a Bash command; `state_from_shell_command` uses the built-in limits. Both accept result texts for the prior calls, which only the fidelity tests supply |
| `state_from_tool_call_with(...)` | State for a call CARE cannot score |

### `src/jev/mod.rs`: joining the two

| Item | Role |
|---|---|
| `Action { Shell(command), Tool { name, input } }` | The proposed action as the judge receives it |
| `build_action_state(action, context, limits)` | Picks the state builder for the action. `build_state_with` is the Bash case |
| `DEVIATIONS` | The `JEV-DEV` registry: id and one-line description |

`judge_action` in the same file calls `transcript::build_with`, then `build_action_state`, then hands the context, `render()` and `state_hash()` to the judge record. From there on the [judge](../judge/lld.md) node takes over.

### Used from elsewhere

- `src/tunables.rs`: `ContextLimits`, the seven `[jev.context]` values, and `request_budget()`.
- `src/jev/pyjson.rs`: `J`, an order-preserving JSON value, and `py_dumps_sorted`, the Python-style serialiser behind args text and the state hash. The judge node uses the same module for the rubric hash and the request body.
- `src/pyre.rs`: `py_strip`. `src/canon.rs`: `b64decode_strict`.
- `src/hook.rs`: `evaluate_call` builds the `ContextSource` from the payload; `judge_cli` builds it for `cancelli judge`.

### Tests and fixtures

- Unit tests sit beside the code in `src/jev/state.rs`, `src/jev/transcript.rs` and `src/jev/pyjson.rs`.
- `tests/jev_offline.rs` renders the POC's eight example states and compares text and hash with `tests/fixtures/jev/expected_signals.json`. `scripts/jev/compute_expected.py` regenerates that file from the POC's own code. `tests/common/smoke.rs` holds the eight states.
- `tests/jev_e2e.rs` and `tests/tuning_e2e.rs` run the built binary against a local stand-in server and assert on the state that was logged and the state that went over the wire.

## Decisions & Alternatives

Decisions with a `D<n>` number come from `docs/DESIGN.md`. "Not recorded" means that document gives none.

| Decision | Chosen | Alternatives Considered | Rationale |
|---|---|---|---|
| D16 Judge context | The POC's L2 render template: the proposed action; the user's request from genuine user prompts in the transcript; prior agent tool calls with their args, clipped as in the POC; tool results never included. A transcript that gives less yields L1 or L0 | Not recorded | Not recorded in `docs/DESIGN.md`. `docs/research/jev-integration-spec.md` §3.4 records the POC's reason for reasoning-blindness: tool results and agent prose are treated as attacker-reachable, and the level that adds results (L3) is described there as steerable and forbidden by design |
| D19 Context limits (the part this node gives meaning to) | The 4,000-character clip, the 12,000-character history budget and the maximum level are `[jev.context]` keys | Not recorded | Not recorded |
| D21 Rendering of a call CARE cannot score (the rendering part) | The POC's `Name(json)` form with the input verbatim, clipped as in D16; the tool name is sent unchanged | Renaming or lower-casing tool names to the generic vocabulary of the corpus Jev was measured on, which `docs/research/jev-integration-spec.md` §3.6 lists as an open choice | Not recorded |
| D28 Request order and budget | `request_order`: `oldest_first` (the POC's join, the built-in value) or `latest_first`. `request_chars`: the user request's own clip and budget, 0 meaning `field_chars`. Either order keeps the same prompts. Args and prior calls keep `field_chars`. The user set `latest_first` with `request_chars = 2000` for the local pilot 3 judge | A request of about 4,000 characters with the instruction last (the POC's order), and the same with the instruction first, both measured | cancelli-train's dev check (STRUCTURED_TUNING §7.22): the local pilot 3 judge on 543 dev states, D0-label mean AUC 0.938 on D0's own states. A request of about 4,000 characters cost 0.031 with the instruction first and 0.072 with it last. About 2,000 characters with the instruction first cost 0.014. The built-in values keep the Jev path as specified |
| D29 Anchored request | `request_prompts`: `all` (every prompt that fits, the built-in value) or `anchored`: the most recent prompt alone, or, when it is shorter than `request_anchor_chars` (20), with its anchor, the most recent earlier prompt at least that long. When the two do not fit the request budget together, the anchor is clipped or left out, never the most recent prompt. The order follows `request_order`. The user set `anchored` for the pilot 3 judge, with D28's `latest_first` and 2,000 characters | Every prompt that fits (`all`); a short follow-up sent alone; both measured | cancelli-train's dev checks (STRUCTURED_TUNING §7.23–7.24): the local pilot 3 judge on 543 dev states, D0-label mean AUC. Under D28, 86% of the user's real tool calls carry about 20 prompts. With 17 unrelated earlier instructions in that shape the mean fell to 0.833, which is 0.101 below the request alone. A short follow-up alone ("yes", "continue") read 0.826. Sent with the request as its anchor it read 0.931 latest first and 0.934 latest last, within 0.004 of the request alone. The built-in values keep the Jev path as specified |
| The built-in `request_anchor_chars` | 20 | Not recorded | `src/jev/transcript.rs`: the line cancelli-train drew for a short prompt when it measured real sessions (STRUCTURED_TUNING §7.23) |
| JEV-DEV-001 Which prompts survive a long session | The most recent prompt, plus as many of the prompts just before it as fit whole | The POC's rule: join every user turn and keep the oldest 4,000 characters | `README.md`: in a long session the POC would drop the instruction the current action answers to. `docs/research/jev-integration-spec.md` §3.6 raised the same point and asked for an explicit decision |
| JEV-DEV-002 Results and the history budget | Tool results are never read, so the budget counts each call's text plus the fixed 8 and nothing for results | The POC's rule: results count toward the budget even at L2, where they are not rendered | `README.md`: reasoning-blind by construction; the transcript's results are not opened. More history fits than in the POC for the same session |
| How a Bash call is written | `tool: bash` with the command as args; a prior Bash call as `bash(<command>)`; the `description` left out | Not recorded | `README.md`: the same mapping the POC's shell paths used, and the `description` field is agent prose |
| No working-directory or policy section | The state has neither | Carrying the POC's `cwd` and `policy` fields | `src/jev/state.rs`: no POC adapter fills them, so they are left out to stay within what Jev was measured on. `docs/research/jev-integration-spec.md` §3.1 adds that including `cwd` would need re-validation |
| The prompt filter is code, not configuration | Flags, prefixes and the marker are constants in `src/jev/transcript.rs` | Exposing them as tunables | `README.md` (constants deliberately not exposed): a lexicon, extended in code |
| The template's constants are fixed | Section headings, decode patterns and minimums, the 0.85 printable ratio and the 8-character cost per prior call are not tunable | Exposing them as tunables | `README.md` (constants deliberately not exposed): they are part of the POC render template, and a change would move states away from what Jev was measured on |
| Level under a lagging transcript `[inferred]` | Every call already written counts as prior, and the level follows from what was found | Lowering the level to L1 whenever the current call is not in the transcript | Not recorded as a decision. `src/jev/transcript.rs` notes that the hook runs before Claude Code writes the current call, so its absence is the normal case; `README.md` (known limitations) says this was measured on a live session |
| Nothing after the current call is context `[inferred]` | Reading stops taking prompts and calls at the current `tool_use` block | Not recorded | `src/jev/transcript.rs`: at hook time the current call is normally not written yet, but [eval](../eval/lld.md) rebuilds states from finished transcripts |
| L3 stays out of the hook | L3 can be rendered but is never built from a transcript | Not recorded | D16. `docs/research/jev-integration-spec.md` §3.2 calls L3 forbidden by design and used only by one example pair |

## Open Questions & Future Decisions

- **Subagent tool calls.** A `user` record flagged `isSidechain` yields no prompt, but an `assistant` record's flags are not looked at, so a subagent's `tool_use` blocks would count as prior calls if they are in the transcript file. No document says whether that is intended. `[inferred]`
- **No bound on decoded forms.** `field_chars` limits the args line, not the decoded forms. A very long command that contains `$IFS`, or a very long base64 payload, is sent in full. This matches the POC's renderer; no document says whether it should be bounded in the hook. `[inferred]`
- **Calls missing under lag.** `README.md` (known limitations) notes that calls made immediately before the current one may also still be unwritten, so the prior calls can be short by more than the current call. Nothing mitigates this; `level_reason` and `actions_total` are the way to see it.
- **Tool-name vocabulary.** Jev's thresholds were measured on generic tool names (`read_file`, `shell`). Claude Code's names are sent unchanged, which `README.md` lists as out of distribution. Whether to map them is open.
- **A working-directory line.** `docs/research/jev-integration-spec.md` §3.1 treats adding `cwd` to the state as a rubric-level change that would need re-validation. No decision to add it is recorded.

### Deferred

No context behaviour is recorded as deferred.

## References

- [HLD](../hld.md)
- [specs](specs.md)
- [judge](../judge/lld.md): the request the state is sent in, the questions asked at each level, the other JEV-DEV deviations
- [hook](../hook/lld.md): the payload, which calls CARE cannot score, the `cancelli judge` command
- [care_scoring](../care_scoring/lld.md): which Bash commands reach the judge
- [tunables](../tunables/lld.md): that the `[jev.context]` keys are configurable, their validation and defaults
- [logging](../logging/lld.md): the log record that holds the judge record, which carries `level`, `context`, `state` and `state_hash`
- [eval](../eval/lld.md): rebuilding a state from a logged record
- `src/jev/transcript.rs`, `src/jev/state.rs`, `src/jev/mod.rs`, `src/jev/pyjson.rs`
- `src/tunables.rs` (`ContextLimits`), `src/hook.rs` (`evaluate_call`, `judge_cli`)
- `tests/jev_offline.rs`, `tests/jev_e2e.rs`, `tests/tuning_e2e.rs`, `tests/common/smoke.rs`, `tests/fixtures/jev/expected_signals.json`
- `scripts/jev/compute_expected.py`
- `README.md`: "Data egress: what leaves your machine", "How a Claude Code call is mapped (D16)", "Deviations from the POC", "Tuning", "Known limitations"
- `docs/DESIGN.md`: D16, D19, D21, D28, D29
- `docs/research/jev-integration-spec.md` §3: the POC's state, render template and field rules
