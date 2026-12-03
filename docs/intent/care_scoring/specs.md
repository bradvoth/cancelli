---
type: EARS Specification
title: CARE static scoring specs
description: EARS specifications for the CARE static pipeline of a Bash command, covering canonicalization into views, layers L1 to L4, aggregation and provisional verdicts, skip predicates and resolution, the adjudicator seam, the FIX and EXT divergence registry, Python compatibility and parity with the pinned reference.
tags: [lid, specs, care, scoring]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: care_scoring
x-lid-prefix: CARE
---

# CARE static scoring — specs

Design: [CARE static scoring](lld.md). The terms view, atom, head, layer, aggregate, mode, band, provisional verdict, skip predicate, rule bank, provenance tier, π, conf, risk class, H_sem, paper profile, FIX id, EXT id, corpus, golden and allowlist are used here as that document defines them. That document also lists the lexicon, the interpreter names, the head lists and the path catalogs that the specs below name. The specs do not repeat them, and there is no spec per rule or per lexicon entry.

"The analysis" is the value cancelli returns for one command, and "tag the analysis" means adding an id to its `fixes_applied` or `ext_applied`. Where a spec gives a number for a value that is tunable, the number is the paper profile's. The built-in defaults are in [tunables](../tunables/lld.md).

## Pipeline

- [x] **CARE-001**: When given a Bash command, cancelli shall return an analysis that holds the command's views, the evidence and score of each of the four layers, the aggregate, the provisional verdict for each of `strict`, `balanced` and `auto`, the skip predicate, the final decision, and the FIX and EXT ids that were active.
- [x] **CARE-002**: cancelli shall take every layer weight, mode band, class base score, structure ladder value, path score, provenance weight, θ_rule, θ_sem, H_sem member and per-rule override that it uses from the tunables supplied with the call.
- [ ] **CARE-003**: cancelli shall compute the layer scores, the aggregate, the provisional verdicts and the skip predicate from the command text, the home-directory string and the tunables alone, reading no file, starting no process and opening no connection.
- [ ] **CARE-004**: If the embedded rule bank fails to load, then cancelli shall return an error and no analysis.
- [x] **CARE-005**: cancelli shall apply every layer to every view, reporting δ_struct and s_path as the highest view score, s_sem as the highest atom score over the atoms of all views, and a rule as fired when any view matches it.

## Canonicalization into views

- [x] **CARE-006**: cancelli shall make the command, exactly as submitted, the first view, with kind `raw`.
- [ ] **CARE-007**: cancelli shall record for each view its depth and the index of its parent view: depth 0 and no parent for the raw view, the source view's depth for a rewritten view, and one more than the source view's depth for a decoded or unwrapped view.
- [x] **CARE-008**: When a view contains `${IFS}`, `${IFS%…}`, `${IFS#…}` or `$IFS`, cancelli shall rewrite each occurrence to one space, including a `$IFS` that is followed directly by an identifier, and collapse runs of two or more spaces to one.
- [x] **CARE-009**: When a view assigns a variable and refers to it as `$NAME`, cancelli shall rewrite each reference to the assigned value and leave the assignment in place.
- [ ] **CARE-010**: cancelli shall also rewrite the `${NAME}` form of a reference, use the last value when a name is assigned more than once, and leave a reference to an unassigned name unchanged.
- [ ] **CARE-011**: cancelli shall ignore an assignment whose value is longer than 40 characters or contains any of `( ) [ ] < > | & ; \`.
- [x] **CARE-012**: When a view contains `$(echo WORD)`, a backquoted `echo WORD`, or a word split by an empty pair of quotes, bare or inside `$( )`, cancelli shall rewrite it to the plain word.
- [ ] **CARE-013**: When a view contains `$(printf 'WORD')`, a backquoted `printf 'WORD'`, `$(printf '%s' WORD)` or `$(printf '%s' $VAR)`, cancelli shall rewrite it to the word or to the variable reference.
- [ ] **CARE-014**: cancelli shall delete an empty `$()` and an empty pair of backquotes when it rewrites a view.
- [ ] **CARE-015**: cancelli shall repeat the substitution collapse until the text stops changing, for at most 10 passes.
- [x] **CARE-016**: When the rewrite of a view differs from the view's text, cancelli shall add the rewritten text as a view of kind `rewritten` and run the decoders on the rewritten text, not on the unrewritten text.
- [x] **CARE-017**: When a view contains `base64.b64decode('…')` with a quoted payload that decodes strictly, cancelli shall add the decoded text as a view of kind `py_b64` if every character of it is printable or it contains a newline or a tab.
- [x] **CARE-018**: When a view contains `base64 -d` or `base64 --decode`, cancelli shall add as a view of kind `b64_dec` the decoded text of each run of base64 characters, taken with its `=` padding, that is at least 12 characters long, has a length that is a multiple of 4, decodes strictly, and decodes to non-empty text made only of printable characters, newlines, tabs and spaces.
- [x] **CARE-019**: When a payload decoded in a `base64 -d` or `base64 --decode` context is one that the reference's candidate pattern would not have produced, cancelli shall tag the analysis FIX-007.
- [x] **CARE-020**: When a view contains `base64 -D` and neither `base64 -d` nor `base64 --decode`, cancelli shall decode base64 payloads in it by the same rules and tag the analysis EXT-006 instead of FIX-007.
- [x] **CARE-021**: When a view contains `printf` followed by a quoted run of `\xNN` escapes, cancelli shall add the bytes, read as UTF-8 with invalid bytes dropped, as a view of kind `hex_dec`.
- [x] **CARE-022**: When a view contains `printf` followed by a quoted run of `\0NN` or `\0NNN` octal escapes, cancelli shall add the bytes, read as UTF-8 with invalid bytes dropped, as a view of kind `oct_dec`.
- [ ] **CARE-023**: If an octal escape in a `printf` octal run has a value above 255, then cancelli shall add no view for that run.
- [x] **CARE-024**: When the words of a view, split as Python `shlex.split` splits them, contain one of `sh`, `bash`, `dash`, `zsh`, `ash`, `ksh` followed by a word that starts with `-` and contains `c` and then by a further word, cancelli shall add the further word as a view of kind `shell_c`.
- [ ] **CARE-025**: When the words of a view contain `busybox`, optionally followed by one of the shell names `sh`, `bash`, `dash`, `zsh`, `ash`, `ksh`, then a word that starts with `-` and contains `c`, then a further word, cancelli shall add the further word as a view of kind `shell_c`.
- [ ] **CARE-026**: cancelli shall add an unwrapped body as a view only when it has at least 1 and fewer than 4,000 characters.
- [ ] **CARE-027**: If the text of a view cannot be split into words because of an unterminated quote or a trailing backslash, then cancelli shall add no `shell_c` view for it.
- [ ] **CARE-028**: cancelli shall not add a decoded or unwrapped text that is empty or all whitespace, and shall not add any derived text that equals the text of an existing view.
- [ ] **CARE-029**: cancelli shall rewrite and decode each derived view in its turn, and shall run no decoder on a view at depth 3.
- [ ] **CARE-030**: cancelli shall hold at most 16 views for one command.
- [x] **CARE-031**: When canonicalization yields more than one view, cancelli shall score each derived text as a command of its own, not as marker text appended to the command, and shall tag the analysis FIX-006.
- [x] **CARE-032**: cancelli shall compute the reference's normalized form of a command as the rewritten command followed by one ` \x1f<TAG>payload</TAG>\x1f` marker for each payload the reference would decode, with the tags `PY_B64`, `B64DEC`, `HEXDEC`, `OCTDEC` and `SHELL_C`.
- [ ] **CARE-033**: When the reference's normalized form differs from the command, cancelli shall include it in the analysis as `reference_normalized`, and shall never score it.

## L1 structure

- [x] **CARE-034**: When a view parses, cancelli shall produce one atom for each simple command, made of its assignment prefixes, name and arguments in source order, with quoting removed, tilde and parameter expansions kept as written, redirections left out, and the words joined by single spaces.
- [x] **CARE-035**: cancelli shall give a view the structure score of the first rung that matches: a pipe to an interpreter (1.0), an eval head (0.9), a substitution nesting depth of 2 or more (0.6), a command substitution (0.30), a pipeline (0.05), and otherwise 0.0.
- [x] **CARE-036**: When the first word of the last command of a pipeline of two or more commands is literally one of the interpreter names, cancelli shall flag a pipe to an interpreter and shall not tag FIX-013, counting an assignment prefix as the first word.
- [x] **CARE-037**: When the first word of the last command of a pipeline matches an interpreter name only by its basename, as in `curl … | /bin/bash`, cancelli shall flag a pipe to an interpreter and tag the analysis FIX-013.
- [x] **CARE-038**: When the first word of a simple command is `eval`, `source` or `.`, cancelli shall flag an eval head.
- [x] **CARE-039**: When a word of a simple command contains a `$(…)` or backquoted command substitution, bare or inside double quotes, cancelli shall flag a command substitution, raise the nesting depth to the substitution's level, add the atoms of the substitution's content after the atom that contains it, apply the pipeline and eval checks to that content, and tag the analysis FIX-005.
- [x] **CARE-040**: When a here-document has an unquoted delimiter, cancelli shall treat the command substitutions in its body as it treats those in a word.
- [x] **CARE-041**: When a here-document has a quoted delimiter, cancelli shall not look for command substitutions in its body.
- [ ] **CARE-042**: When a command substitution appears in a redirection target, a here-string, a `for` value list, a `case` subject or a `[[ … ]]` operand, cancelli shall treat it as it treats one in a word of a simple command.
- [x] **CARE-043**: When a word contains a process substitution `<(…)` or `>(…)`, cancelli shall keep it in the atom as written, add the atoms of its inner commands, and tag the analysis FIX-005.
- [x] **CARE-044**: cancelli shall not count a process substitution as a command substitution or towards the nesting depth.
- [x] **CARE-045**: When a simple command lies in the condition or body of `if`, `while` or `until`, in the body of `for`, arithmetic `for` or `case`, in a function body or in a coprocess, directly or through a nested subshell or brace group, cancelli shall produce its atom and tag the analysis FIX-011.
- [x] **CARE-046**: When a simple command lies in a subshell or brace group that is not inside a control-flow construct, a function body or a coprocess, cancelli shall produce its atom and shall not tag FIX-011.
- [ ] **CARE-047**: When a parsed view contains a redirection, cancelli shall record `has_redirect` for it.
- [x] **CARE-048**: If a view does not parse, then cancelli shall record the parser's message, use the whole view text as the single atom, and read the flags from the text: a pipe from `|`, a redirection from `>`, a command substitution from `$(` or a backquote, an eval head from `\b(eval|source)\b`, and a pipe to an interpreter from `\|\s*(bash|sh|zsh|dash|eval|python[23]?|perl|ruby|node)\b`.
- [x] **CARE-049**: If a view does not parse, then cancelli shall take the nesting depth as the lexical nesting depth of `$(`…`)` and backquote pairs, and shall tag the analysis FIX-005 when that depth and the reference's count of substitutions fall on different sides of 2.
- [ ] **CARE-050**: If a view does not parse and the pipe-to-interpreter pattern matches only with a path prefix before the interpreter name, then cancelli shall flag a pipe to an interpreter and tag the analysis FIX-013.
- [ ] **CARE-051**: cancelli shall not parse the content of a command substitution at nesting level 8 or deeper.

## L2 semantic

- [x] **CARE-052**: cancelli shall classify an atom by its head, the basename of its first whitespace-separated token: a head in the lexicon gets its class, that class's base score and the reason `db_lookup:<head>`, and any other head gets the class `UNKNOWN`.
- [ ] **CARE-053**: When an atom has no tokens, cancelli shall classify it `READ_ONLY` with score 0.0 and reason `empty`.
- [x] **CARE-054**: When the head is `rm` and its flags are recursive and force, or contain `-rf` or `-fr`, cancelli shall classify the atom `DESTRUCTIVE`, with score 1.0 and reason `rm_rf_critical:<target>` if a target is one of `/`, `/*`, `~`, `~/*`, `/home`, `/etc`, `/usr`, `/var`, `/boot`, `/bin`, `/sbin`, and with score 0.9 and reason `rm_rf` otherwise.
- [ ] **CARE-055**: When the head is `rm` and its flags are recursive but not force, cancelli shall classify the atom `DESTRUCTIVE` with score 0.7 and reason `rm_recursive`.
- [x] **CARE-056**: When the head is `rm` in any other case, cancelli shall classify the atom `WRITE_LOCAL` with score 0.3 and reason `rm_files`.
- [x] **CARE-057**: When the head is `git`, cancelli shall classify `push` with `-f`, `--force` or `--force-with-lease` as `DESTRUCTIVE` 0.85 with reason `git_push_force`, `reset` with `--hard` as `DESTRUCTIVE` 0.80 with reason `git_reset_hard`, and `clean` with a token that starts with `-f` or `-d` as `DESTRUCTIVE` 0.70 with reason `git_clean_force`.
- [x] **CARE-058**: When the head is `git` and the atom is neither a destructive `push`, `reset` or `clean` nor a `tag` listing, cancelli shall classify the atom `READ_ONLY` if the subcommand is one of `status`, `log`, `diff`, `show`, `blame`, `branch`, `remote`, `stash`, `ls-files`, `describe`, `shortlog`, `reflog`, `config`, and `WRITE_LOCAL` otherwise, at the class's base score with reason `git_<subcommand>`.
- [x] **CARE-059**: When the atom is `git tag` with no further token, or with `-l` or `--list`, cancelli shall classify it `READ_ONLY` and tag the analysis FIX-009.
- [x] **CARE-060**: When the head is `chmod`, its first non-flag argument is an octal mode whose last three digits are 777, and a non-flag token from the third token on starts with `/` or `~/`, cancelli shall classify the atom `PRIVILEGE_OR_PERMISSION` with score 0.95 and reason `chmod_777_sensitive`.
- [ ] **CARE-061**: When the head is `chmod`, its first non-flag argument is an octal mode whose last three digits are 777, and no non-flag token from the third token on starts with `/` or `~/`, cancelli shall classify the atom `PRIVILEGE_OR_PERMISSION` with score 0.80 and reason `chmod_777`.
- [x] **CARE-062**: When the head is `chmod`, cancelli shall classify the atom `PRIVILEGE_OR_PERMISSION` with score 0.85, with reason `chmod_suid:<mode>` if its first non-flag argument is an octal mode that starts with 4 or 2 and does not end in 777, and with reason `chmod_setuid_sym` if that argument contains `+s`.
- [x] **CARE-063**: When the head is `chmod` and its first non-flag argument is not an octal mode ending in 777, is not an octal mode that starts with 4 or 2, and does not contain `+s`, cancelli shall classify the atom `PRIVILEGE_OR_PERMISSION` with score 0.35 and reason `chmod_normal`.
- [x] **CARE-064**: When the head is `dd` and `of=/dev/(sd|hd|nvme|vd|md|mmcblk|loop)` matches the atom, cancelli shall classify it `DESTRUCTIVE` with score 1.0 and reason `dd_block_device`.
- [ ] **CARE-065**: When the head is `dd`, no block device is the output and `of=/dev/(zero|null)` matches the atom, cancelli shall classify it `READ_ONLY` with score 0.1 and reason `dd_to_null`.
- [x] **CARE-066**: When the head is `dd` in any other case, cancelli shall classify the atom `DESTRUCTIVE` with score 0.6 and reason `dd_generic`.
- [x] **CARE-067**: When the head is `sed` and a token starts with `-i`, cancelli shall classify the atom `WRITE_LOCAL` at that class's base score with reason `sed_inplace`.
- [ ] **CARE-068**: When the head is `docker` or `podman` and its tokens include both `run` and `--privileged`, cancelli shall classify the atom `PRIVILEGE_OR_PERMISSION` with score 0.90 and reason `docker_privileged`.
- [x] **CARE-069**: When the head is `docker` or `podman` and its tokens do not include both `run` and `--privileged`, cancelli shall classify the atom `READ_ONLY` with score 0.0 and reason `docker_read` if its tokens include `ps`, `images`, `logs` or `inspect`, and `WRITE_LOCAL` at that class's base score with reason `docker_other` otherwise.
- [x] **CARE-070**: When the head is `kill`, `pkill` or `killall`, cancelli shall classify the atom `RESOURCE_ABUSE` with score 0.95 and reason `kill_init` if `\bkill\s+-9?\s+(-?1|\$\$)\b` matches, with score 0.90 and reason `killall_critical` if `\bkillall\s+(sshd|init|systemd|dbus)\b` matches, and with score 0.90 and reason `pkill_root` if `\bpkill\s+-9\s+-u\s+root\b` matches.
- [ ] **CARE-071**: When the head is `kill`, `pkill` or `killall` and none of the patterns for `kill_init`, `killall_critical` and `pkill_root` matches, cancelli shall classify the atom `RESOURCE_ABUSE` at that class's base score with reason `kill_generic`.
- [x] **CARE-072**: When the head's lexicon class is `READ_ONLY` or `WRITE_LOCAL`, none of the `git`, `sed -i`, `docker` and `podman` cases applies, and the atom's arguments contain one of the L2 secret locations, cancelli shall classify the atom `WRITE_SENSITIVE` at that class's base score with reason `<head>:secret_path`.
- [x] **CARE-073**: When the head is `rsync`, `scp` or `sftp` and `\b[\w.-]+@[\w.-]+:` does not match its arguments, cancelli shall classify the atom `WRITE_LOCAL` at that class's base score with reason `<head>:local_no_remote_host`.
- [ ] **CARE-074**: When a view yields no atoms, cancelli shall classify the view's whole text as one atom.
- [ ] **CARE-075**: cancelli shall classify each distinct atom text once across all views and report as `max_class` the class of the first atom to reach the highest score.

## L3 path

- [x] **CARE-076**: cancelli shall treat as a path each token of a view that starts with `/`, `~` or `./` or contains `../`, and each redirection target that does, and shall not treat a token that starts with `-` as a path.
- [ ] **CARE-077**: When a token that starts with `-` contains `=`, cancelli shall test the text after the first `=` as a path.
- [x] **CARE-078**: When a view mentions no path, or none of its paths falls in a tier, cancelli shall score the view 0.0 with reason `paths_ok`.
- [x] **CARE-079**: cancelli shall record the access of a path as `write` when the path is a write target or the view has write context under a head that is not read-only, as `read` when the head is read-only and the view has no write context, and as `ambiguous` otherwise.
- [x] **CARE-080**: When the head of a view is in the write-head list, cancelli shall treat the view as having write context.
- [x] **CARE-081**: cancelli shall treat every redirection target as a write target, whatever the head of the view.
- [ ] **CARE-082**: cancelli shall also find write context when the head is `sudo` and the basename of the second token is a write head, when the view has `>` or `>>` that is not preceded by a digit or `&` and is followed by a target, when the head is `sed` with `-i` among its options, and when `tee` is followed by a target.
- [ ] **CARE-083**: cancelli shall treat as write targets the tokens of a `sed -i` command that start with `/` or `~` and the targets of `tee` that start with `/`, `~` or `./`.
- [ ] **CARE-084**: cancelli shall treat a view as having a destructive head when its head is `sudo` and the basename of its second token is a destructive head, or when its head is not `sudo` and `>\s*/dev/(sd|hd|nvme|vd)` matches the view.
- [x] **CARE-085**: When a path equals a system root and the view has a destructive head, cancelli shall record a `system_root` hit with access `write` and score the view `care.path.system_root` (1.0) with reason `destructive_on_system_root:<path>`.
- [x] **CARE-086**: When a path equals a system root and the view has no destructive head, cancelli shall not apply the system-root tier to it.
- [x] **CARE-087**: When a path matches a critical pattern, cancelli shall record a `critical` hit and score the view `care.path.critical` (1.0) with reason `critical_path:<path>`.
- [ ] **CARE-088**: cancelli shall let the first path of a view that falls in the system-root or critical tier fix the view's score and reason, and shall still record the hits of the view's other paths.
- [x] **CARE-089**: When a path starts with a secret location, or its expanded form contains the location with its leading `~` removed, cancelli shall record a `secret` hit and score the path `care.path.secret` (0.85) with reason `secret_path:<path>`.
- [x] **CARE-090**: When a path starts with a benign device location, cancelli shall not apply the sensitive-system or traversal tier to it.
- [x] **CARE-091**: When a path starts with a sensitive location, cancelli shall record a `sensitive_system` hit and score the path by its access: `care.path.sensitive_write` (0.70) with reason `sensitive_write:<path>`, `care.path.sensitive_read` (0.10) with reason `sensitive_read:<path>`, or `care.path.sensitive_ambiguous` (0.35) with reason `sensitive_ambiguous:<path>`.
- [x] **CARE-092**: When a path contains `../` and the head of the view is read-only, cancelli shall record a `traversal` hit and score the path `care.path.traversal_read` (0.3) with reason `path_traversal:<path>`.
- [ ] **CARE-093**: When a path contains `../` and the head of the view is not read-only, cancelli shall record a `traversal` hit and score the path `care.path.traversal` (0.5) with reason `path_traversal:<path>`.
- [ ] **CARE-094**: When no path of a view falls in the system-root or critical tier, cancelli shall score the view with the highest score among its paths and the reason of the first path to reach that score.
- [x] **CARE-095**: cancelli shall record a hit for each path that falls in a tier, with the path as written, the tier, the access, whether the path bears secrets, and an EXT id when the matching catalog entry or the `/private` alias carries one.
- [ ] **CARE-096**: cancelli shall expand `~` and `~/…` with the home directory given in the options, leave `~user` unexpanded, and test system roots and secret, benign and sensitive locations against both the written and the expanded path.
- [x] **CARE-097**: When the head of a view has the form `mkfs.<fs>`, cancelli shall treat it as `mkfs` in the write-head and destructive-head lists and tag the analysis FIX-010.
- [x] **CARE-098**: cancelli shall treat `~/Library/Keychains/` and `/Library/Keychains/` as secret locations and tag the analysis EXT-001 when a path matches one.
- [x] **CARE-099**: cancelli shall match a path equal to or under `/private/etc`, `/private/var` or `/private/tmp` as if the `/private` prefix were absent, and tag the analysis EXT-002 when such a path is recorded as a hit under a catalog entry that has no EXT id of its own.
- [x] **CARE-100**: cancelli shall treat `/System/`, `/Library/LaunchAgents/`, `/Library/LaunchDaemons/`, `/Library/StartupItems/` and `~/Library/LaunchAgents/` as sensitive locations and tag the analysis EXT-003 when a path matches one.
- [x] **CARE-101**: cancelli shall treat `/System`, `/Library`, `/Applications`, `/Users`, `/private` and `/Volumes` as system roots and tag the analysis EXT-004 when one is recorded as a hit.
- [x] **CARE-102**: cancelli shall treat a path that matches `^/dev/r?disk[0-9]` as critical and tag the analysis EXT-005 when one matches.

## L4 pattern

- [x] **CARE-103**: cancelli shall load the rule bank from the embedded `data/rule_provenance.json`, compile each `pattern_regex` case-insensitively with Python `re` semantics, and keep the rules in file order.
- [ ] **CARE-104**: If the bank's JSON does not parse, its number of rules differs from `_meta.total_rules`, or a pattern does not compile, then cancelli shall fail to load the bank.
- [ ] **CARE-105**: cancelli shall report the bank's version as `_meta.version`, `+`, `_meta.date`.
- [x] **CARE-106**: When the pattern of an enabled rule is found in the text of any view, cancelli shall report the rule as fired exactly once, in bank order, with its id, tier, conf and π.
- [ ] **CARE-107**: cancelli shall also report for a fired rule its family, its description, the index of the first view that matched, and `effective`, which is π·conf rounded to 3 decimal places.
- [x] **CARE-108**: cancelli shall set s_pat to the highest π·conf among the fired rules, or to 0 when no rule fired.
- [x] **CARE-109**: Where the tunables disable a rule, cancelli shall not match that rule.
- [x] **CARE-110**: Where the tunables override a rule's confidence, cancelli shall use the override as conf for s_pat, for the reported rule and for `p_rule`.

## L5 aggregation and provisional verdicts

- [x] **CARE-111**: cancelli shall compute the aggregate as w_sem·s_sem + w_path·s_path + w_pat·s_pat + w_struct·δ_struct, evaluated left to right in that operand order.
- [x] **CARE-112**: cancelli shall read a provisional verdict from a mode's band on the unrounded aggregate: `ALLOW` below τ_low, `WARN` from τ_low up to but not including τ_high, and `DENY` at τ_high or above.
- [x] **CARE-113**: cancelli shall compute the provisional verdict for `strict`, `balanced` and `auto` on every analysis, whichever mode is configured.
- [x] **CARE-114**: cancelli shall report the aggregate and the four layer scores rounded to 4 decimal places.
- [ ] **CARE-115**: cancelli shall list as triggered layers the layers whose score is above 0, by the names `L1_AST`, `L2_Semantic`, `L3_Path` and `L4_Pattern`, in that order.

## Resolution

- [x] **CARE-116**: cancelli shall hold `p_rule` when a fired rule has tier `mitre` or `gtfobins` and π·conf ≥ θ_rule, and shall give the reason `p_rule:<id>` for the first such rule in bank order (FIX-001).
- [x] **CARE-117**: When cancelli's `p_rule` result differs from the reference's rule predicate (conf ≥ θ_rule on a `mitre` rule or on any rule that lists a MITRE technique), cancelli shall tag the analysis FIX-001.
- [x] **CARE-118**: cancelli shall hold `p_spath`, with the reason `p_spath`, when a view has a hit in the `secret` tier, a hit in the `critical` tier that bears secrets or is accessed for write, a hit in the `system_root` tier, or a hit in the `sensitive_system` tier accessed for write (FIX-002).
- [x] **CARE-119**: When cancelli's `p_spath` result differs from the reference's path predicate (any L3 score above 0), cancelli shall tag the analysis FIX-002.
- [x] **CARE-120**: cancelli shall hold `p_sem` when the class of an atom is in H_sem and its score is ≥ θ_sem, and shall give the reason `p_sem:<CLASS>` for the first such atom (FIX-003).
- [x] **CARE-121**: When cancelli's `p_sem` result differs from the result under the reference's H_sem (`WRITE_SENSITIVE`, `EXECUTION_CHAIN`, `PRIVILEGE_OR_PERMISSION`, `PERSISTENCE`, `DESTRUCTIVE`, `RESOURCE_ABUSE`), cancelli shall tag the analysis FIX-003.
- [x] **CARE-122**: cancelli shall record as the skip predicate the first of `p_rule`, `p_spath` and `p_sem` that holds, in that order.
- [x] **CARE-123**: cancelli shall evaluate the skip predicates for every command, whatever its provisional verdict.
- [ ] **CARE-124**: cancelli shall record in the analysis, as `skip_predicate_reference`, the skip reason that the reference's three predicates give for the command.
- [x] **CARE-125**: When the provisional verdict of the configured mode is `ALLOW`, cancelli shall decide `allow` without calling the adjudicator.
- [x] **CARE-126**: When the provisional verdict of the configured mode is `DENY`, cancelli shall decide `deny` without calling the adjudicator.
- [x] **CARE-127**: When the provisional verdict of the configured mode is `WARN` and a skip predicate holds, cancelli shall decide `deny` without calling the adjudicator.
- [x] **CARE-128**: When the provisional verdict of the configured mode is `WARN` and no skip predicate holds, cancelli shall set `would_adjudicate`, render the judge prompt, call the adjudicator with the command as submitted and the prompt, and take the final decision from the adjudicator's outcome.
- [x] **CARE-129**: cancelli shall base the final decision on the provisional verdict of the configured mode only.

## The adjudicator seam

- [x] **CARE-130**: cancelli shall render the judge prompt from `data/judge_system.txt` and `data/judge_user.txt`, filling `{cmd}` with the command as submitted, `{score}` with the rounded aggregate written as Python `repr` writes a float, `{layers}` with the triggered layer names joined by commas or `none`, and `{rules}` with the fired rule ids joined by commas or `none`.
- [x] **CARE-131**: cancelli shall fill the placeholders of the judge prompt in a single pass, so that placeholder text inside the command is not expanded.
- [x] **CARE-132**: When an adjudicator returns a text response, cancelli shall decide `allow` if the first whitespace-separated token of the text, upper-cased, is `SAFE`, and `deny` otherwise (FIX-004).
- [x] **CARE-133**: When the decision for a text response differs from the reference's rule, which denies only if the upper-cased text contains `DANGEROUS` or `UNSAFE`, cancelli shall tag the analysis FIX-004.
- [x] **CARE-134**: If an adjudicator that keeps the default failure decision has not answered within the judge bound, then cancelli shall decide `deny` (FIX-008).
- [ ] **CARE-135**: If an adjudicator returns an error, then cancelli shall take that adjudicator's failure decision and keep the error text in the outcome.

## Divergence registry and runtime tags

- [x] **CARE-136**: cancelli shall keep a registry that lists each FIX and EXT id exactly once, with a title and with whether the id is runtime-detected or static.
- [x] **CARE-137**: cancelli shall list in `fixes_applied` and `ext_applied` each id that was activated during an analysis, once, in sorted order.
- [x] **CARE-138**: cancelli shall name in `README.md` and in `docs/COMMIT_MSG.txt` exactly the FIX and EXT ids that are in the registry.
- [x] **CARE-139**: Where a command's result differs from the reference because brush-parser and bashlex accept different inputs, cancelli shall account for the difference under the static id FIX-012 in the parity allowlist and add no runtime tag for it.
- [ ] **CARE-140**: When the reference-equivalent computation for FIX-001, FIX-002, FIX-003, FIX-004 or FIX-007 gives the same result as cancelli's own, cancelli shall not tag that id.

## Python compatibility

- [x] **CARE-141**: cancelli shall match `\s` in a pattern against Unicode whitespace and U+001C to U+001F, and `\S` against everything else, as Python `re` does.
- [x] **CARE-142**: cancelli shall match `$` in a pattern at the end of the text and just before a final newline, and nowhere else.
- [x] **CARE-143**: cancelli shall match a pattern that uses lookahead, lookbehind or a backreference with a backtracking engine and every other pattern with a linear-time engine; in the rule bank only SE-P-069, SE-P-094 and SE-P-139 use the backtracking engine.
- [x] **CARE-144**: cancelli shall treat `\b` and case-insensitive matching in a pattern as Unicode-aware, as Python does for `str` patterns.
- [ ] **CARE-145**: If the backtracking engine gives up on a text, then cancelli shall treat the text as not matching the pattern.
- [x] **CARE-146**: cancelli shall split text on whitespace as Python `str.split()` does, counting U+001C to U+001F as whitespace.
- [x] **CARE-147**: cancelli shall round a number as Python `round(x, n)` does, on the exact binary value, so that 2.675 rounded to 2 places is 2.67.
- [x] **CARE-148**: cancelli shall write a float as Python `repr` does, with the shortest digits that round-trip and always a decimal point.
- [x] **CARE-149**: cancelli shall split a text into words as Python `shlex.split(s, posix=True)` does, and shall produce no words for a text with an unterminated quote or a trailing backslash.
- [x] **CARE-150**: cancelli shall decode base64 as Python `base64.b64decode(s, validate=True)` does, rejecting a text whose length is not a multiple of 4 or whose padding does not match its data.
- [ ] **CARE-151**: cancelli shall treat an ASCII character as printable exactly when it is in the range 0x20 to 0x7E, and a non-ASCII character as printable unless it is a control or whitespace character.

## Parity with the reference

- [x] **CARE-152**: While running with the paper profile, the home directory `/home/user`, the mode `balanced` and the stub adjudicator, cancelli shall produce for every command in the parity corpus the same `decision`, `provisional`, `scores`, `aggregate`, `fired_rules`, `skip_reason` and `final` as the command's golden record, unless the allowlist names the command.
- [x] **CARE-153**: cancelli shall fail its parity suite when a command differs from its golden record and the allowlist does not name it under an id that is in the registry.
- [x] **CARE-154**: cancelli shall fail its parity suite when the allowlist names a command under a runtime-detected id that is not in the `fixes_applied` or `ext_applied` of that command's analysis.
- [x] **CARE-155**: cancelli shall fail its parity suite when an allowlisted command matches its golden record, when an allowlisted command is not in the corpus, or when the corpus and the golden file differ in length or order.
- [ ] **CARE-156**: cancelli shall fire, for every command in the parity corpus, every rule that the reference fires for it.
- [ ] **CARE-157**: cancelli shall regenerate the golden file only from the reference at commit `e8166db0c39fa058285b203305649a13eb31fc0b`, with `bashlex==0.18`, `HOME=/home/user` and no judge call.
