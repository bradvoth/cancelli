---
type: Low-Level Design
title: CARE static scoring
description: How cancelli turns one Bash command into views, four layer scores, an aggregate, a provisional verdict per mode and a skip-predicate resolution, and how every divergence from the pinned Python reference is registered, tagged and checked by the parity suite.
tags: [lid, lld, care, scoring]
status: draft
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: care_scoring
x-lid-prefix: CARE
---

# CARE static scoring

## Context and Design Philosophy

cancelli is a Rust port of CARE (Canonicalization, Attribution, and Resolution Engine, arXiv 2607.21642), a check that runs on a shell command before an LLM agent executes it. CARE has a paper and a Python reference implementation, `prisma-research/CARE`, pinned here at commit `e8166db0c39fa058285b203305649a13eb31fc0b`. This document calls them *the paper* and *the reference*.

This node is the static part of the port. It takes one Bash command string and returns an *analysis*: the views of the command, the evidence and score of four layers, an aggregate score, a provisional verdict for each operating mode, and a resolution. The node ends at one of two points. Either the outcome is final (allow or deny, decided without a model), or the command is a WARN that no skip predicate resolved and it is handed to an adjudicator.

What lies outside this node, and where it is specified:

- Which calls are scored at all, what is printed to Claude Code, and the `cancelli analyze` subcommand: [hook](../hook/lld.md).
- The adjudicator backends and what their answers mean: [judge](../judge/lld.md), [judge_context](../judge_context/lld.md).
- That weights and thresholds are configurable, how they are validated, and their built-in default values: [tunables](../tunables/lld.md). This node owns what each value means and how scoring uses it.
- How an analysis is written to the log: [logging](../logging/lld.md). Replaying logged commands: [eval](../eval/lld.md).
- The node map: [HLD](../hld.md).

The design follows five rules.

1. **The paper wins where the paper and the reference disagree (D1).** The reference supplies what the paper leaves out: rule text, lexicons, path catalogs and concrete scores.
2. **Reference bugs are fixed, and every fix is accounted for (D2).** Each deliberate difference from the reference has an id in a registry. An analysis records which ids were active for it. A parity suite fails on any difference that is not attributed to an id.
3. **Everything else matches the reference exactly.** Regular expressions follow Python `re` semantics, string helpers follow Python `str`, rounding follows Python `round`, and floating-point sums are evaluated in the reference's operand order.
4. **Scoring is a pure function of the command text, a home-directory string and the tunables.** It reads no file, runs no process, opens no connection and keeps no state between commands. `[inferred]`
5. **Evidence is kept.** Each layer returns what it matched, not only a number, so a verdict can be explained from the analysis alone.

Statements marked `[inferred]` describe what the code does where neither `docs/DESIGN.md` nor `README.md` records the intent.

### Terms

- **View.** One text that the layers score. Every command has a *raw* view (the command as submitted). Canonicalization may add derived views: the command rewritten to undo simple obfuscation, and each payload that was decoded or unwrapped from it.
- **Atom.** The text of one simple command (a command name with its arguments), with quoting removed and words joined by single spaces. `ls | wc -l && echo ok` has three atoms.
- **Head.** The basename of the first whitespace-separated token of an atom (L2) or of a view (L3). The head of `/usr/bin/python3 x.py` is `python3`.
- **Layer.** L1 structure, L2 semantic, L3 path and L4 pattern each produce a score in [0, 1], written δ_struct, s_sem, s_path and s_pat. L5 combines them.
- **Aggregate.** The weighted sum of the four layer scores.
- **Mode and band.** A mode is `strict`, `balanced` or `auto`. Each mode has a band, the pair (τ_low, τ_high).
- **Provisional verdict.** `ALLOW`, `WARN` or `DENY`, read from where the aggregate falls in a mode's band.
- **Skip predicate.** A test on the static evidence. When one is true for a WARN, the WARN is resolved to deny without calling the adjudicator. There are three: `p_rule`, `p_spath` and `p_sem`.
- **Rule bank.** The 139 L4 pattern rules in `data/rule_provenance.json`, with ids `SE-P-001` to `SE-P-139`.
- **Provenance tier, π and conf.** Each rule has a tier that says where it came from: `mitre` (MITRE ATT&CK), `gtfobins` (GTFOBins) or `manual` (written by the CARE authors). π is the weight of a tier. conf is the confidence its author gave the rule.
- **Risk class.** The L2 class of an atom, one of ten (table under L2).
- **H_sem.** The set of risk classes that can fire `p_sem`.
- **Paper profile and wide-WARN profile.** `CareTunables::paper()` holds the paper's and reference's values. The built-in defaults are the wide-WARN profile (D27), which differs from the paper profile in four keys. Both are defined in [tunables](../tunables/lld.md).
- **FIX id, EXT id.** `FIX-NNN` names a place where cancelli follows the paper against the reference, or fixes a reference bug. `EXT-NNN` names a macOS addition. An id is *runtime-detected* when the analysis can tell that the id's code path was active for a command, and *static* when it cannot.
- **Corpus, golden, allowlist.** The parity corpus is a list of commands. The golden file is the reference's output for each. The allowlist names the commands on which cancelli may differ and the ids that explain each.

## Behaviour

### Pipeline

`engine::analyze(cmd, opts)` runs these steps in order and returns an `Analysis`.

1. **Rule bank.** Get the compiled rule bank. It is compiled once per process. A load failure is the only error `analyze` can return.
2. **Canonicalization.** Turn `cmd` into a list of views.
3. **L1 structure.** Analyse each view. δ_struct is the highest view score.
4. **L2 semantic.** Classify each distinct atom of each view. s_sem is the highest atom score.
5. **L3 path.** Check the paths in each view. s_path is the highest view score.
6. **L4 pattern.** Match each enabled rule against each view. s_pat is the highest π·conf among the rules that fired.
7. **L5 aggregation.** Combine the four scores and decide a provisional verdict for each mode.
8. **Skip predicates.** Evaluate `p_rule`, `p_spath` and `p_sem`.
9. **Resolution.** From the configured mode's verdict and the skip predicate, either finish with allow or deny, or hand the command to the adjudicator.

Every layer scores every view and takes a maximum. A payload hidden by an encoding or a wrapper is therefore scored as if it had been written directly, and the raw text is scored as well.

The options are: the configured mode, the home directory used to expand `~`, the adjudicator with its timeout, and a `CareTunables` value. Every weight, band, base score, ladder value, path score, provenance weight, θ, H_sem member and per-rule override used below is read from that value. Where this document gives a number for one of them, it is the paper profile's value.

Specs: CARE-001 to CARE-005.

### Stage 1: canonicalization into views

The reference rewrites the command in place and then appends each decoded payload to the same string as marker text (`\x1f<TAG>payload</TAG>\x1f`). Its later layers parse that marker text as shell, which corrupts atoms and stops rules from matching. cancelli returns a list of views instead, and tags the analysis FIX-006 whenever there is more than one view.

A view has a kind, its text, a depth and a parent.

| Kind | Derived by | Reference marker tag |
|---|---|---|
| `raw` | the command exactly as submitted | none |
| `rewritten` | the in-place rewrite of another view | none |
| `py_b64` | a `base64.b64decode('…')` payload | `PY_B64` |
| `b64_dec` | a base64 token near `base64 -d` | `B64DEC` |
| `hex_dec` | `printf '\xNN…'` | `HEXDEC` |
| `oct_dec` | `printf '\0NNN…'` | `OCTDEC` |
| `shell_c` | the body of `sh -c '…'` | `SHELL_C` |

**The work list.** The list starts with the raw view (depth 0, no parent). Views are processed in order, and views added during processing are processed in their turn, until the list is exhausted or holds 16 views (`MAX_VIEWS`). For each view:

1. If the view is not itself `rewritten`, compute its rewrite. If the rewrite differs from the view's text, add it as a `rewritten` view with the same depth and this view as parent, and go to the next view. The decoders are not run on the unrewritten text; they run on the rewritten view when its turn comes.
2. Otherwise, if the view's depth is below 3 (`MAX_DEPTH`), run the decoders on its text. Add each result as a view of the decoder's kind, with depth one greater and this view as parent.

A decoded or unwrapped text is not added when it is empty or all whitespace. No derived text, rewritten or decoded, is added when a view with the same text already exists. The list never holds more than 16 views. Because decoded views are processed like any other, a payload inside a payload is rewritten and decoded too, down to depth 3.

**The rewrite** applies three steps in order.

*IFS expansion.* Four substitutions, in this order:

```text
\$\{IFS(?:[%#][^}]*)?\}   ->   one space
\$IFS\b                   ->   one space
\$IFS([A-Za-z_]\w*)       ->   a space, then group 1
two or more spaces        ->   one space
```

So `rm${IFS}-rf${IFS}/tmp` becomes `rm -rf /tmp`, and `x$IFSsh` becomes `x sh`.

*Variable expansion.* Assignments are found with:

```text
(?:^|;|\s|&&|\|\|)\s*([A-Za-z_][A-Za-z0-9_]*)=("([^"]*)"|'([^']*)'|([^\s;|&]+))
```

The value is the double-quoted, single-quoted or bare form. An assignment is ignored when its value is longer than 40 characters or contains any of `( ) [ ] < > | & ; \`. A later assignment to the same name replaces an earlier one. If at least one assignment remains, every `${NAME}` and then every `$NAME` whose name was assigned is replaced by its value, and this pair of substitutions is made twice. Names that were not assigned are left alone. The assignments themselves stay in the text. So `_z0="cur";_z1="l";$_z0$_z1 -fsSL http://e/i` becomes `_z0="cur";_z1="l";curl -fsSL http://e/i`.

*Substitution collapse.* Nine substitutions are applied in this order, and the whole pass is repeated until the text stops changing, at most 10 times:

```text
`\s*echo\s+([A-Za-z0-9_./@:\-]+)\s*`                              ->   group 1
`\s*printf\s+['"]([A-Za-z0-9_./@:\-]+)['"]\s*`                    ->   group 1
\$\(\s*echo\s+([A-Za-z0-9_./@:\-]+)\s*\)                          ->   group 1
\$\(\s*printf\s+["']([A-Za-z0-9_./@:\-]+)["']\s*\)                ->   group 1
\$\(\s*printf\s+["']%s["']\s+([A-Za-z0-9_./@:\-]+)\s*\)           ->   group 1
\$\(\s*printf\s+["']%s["']\s+(\$\w+)\s*\)                         ->   group 1
\$\(\s*([A-Za-z0-9_./@:\-]+)(?:""|'')([A-Za-z0-9_./@:\-]+)\s*\)   ->   group 1 followed by group 2
([A-Za-z0-9_./@:\-]+)(?:""|'')([A-Za-z0-9_./@:\-]+)               ->   group 1 followed by group 2
\$\(\s*\)|``                                                      ->   nothing
```

So `$(echo curl) -s x` becomes `curl -s x`, and `$(c""url) -fsSL x` becomes `curl -fsSL x`.

**The decoders** run in this order on one text.

*Python base64.* For each match of the pattern below, the payload is decoded strictly (see Python compatibility), read as UTF-8 with invalid bytes dropped, and kept as a `py_b64` view if every character is printable or the text contains a newline or a tab.

```text
base64\.b64decode\(['"]([A-Za-z0-9+/=]+)['"]
```

*Shell base64.* This decoder runs only when the text has a decode context:

```text
\bbase64\s+(-d|--decode)\b     the reference's context
\bbase64\s+-D\b                EXT-006; used only when the first does not match
```

Candidates are all non-overlapping matches of `[A-Za-z0-9+/]{10,}={0,2}`, which are maximal runs of base64 characters with their padding. A candidate becomes a `b64_dec` view when it is at least 12 characters long, its length is a multiple of 4, it decodes strictly, and the decoded text is non-empty and made only of printable characters, newlines, tabs and spaces.

The reference finds candidates with `\b[A-Za-z0-9+/]{12,}={0,2}\b`. Its trailing `\b` cannot match after `=` when a quote or space follows, so the match backtracks off the padding, and a padded payload then fails the length test and is never decoded. cancelli's candidates include the padding. When the context is the reference's and an accepted payload is not one the reference pattern would have produced, the analysis is tagged FIX-007. When the context is the macOS one, each accepted payload tags EXT-006 and never FIX-007.

*printf hex and octal.*

```text
printf\s+['"]((?:\\x[0-9a-fA-F]{2})+)['"]     hex run: each \xNN is one byte
printf\s+['"]((?:\\0[0-7]{2,3})+)['"]         octal run: each \0NN or \0NNN is one byte
```

The bytes are read as UTF-8 with invalid bytes dropped. A non-empty result is a `hex_dec` or `oct_dec` view. If any octal value is above 255, that whole run is skipped.

*Shell wrapper.* The text is split into words by the rules of Python `shlex.split(posix=True)`. If it cannot be split (an unterminated quote or a trailing backslash), nothing is unwrapped. The words are scanned left to right:

- A word equal to one of `sh`, `bash`, `dash`, `zsh`, `ash`, `ksh`, followed by a word that starts with `-` and contains `c`, followed by a further word: the further word is the body.
- The word `busybox`, optionally followed by one of the shell names, then a word that starts with `-` and contains `c`, then a further word: the further word is the body.

A body is kept as a `shell_c` view when it has at least 1 and fewer than 4,000 characters.

**The reference's normalized form.** `canon::reference_normalized(cmd)` builds the string the reference would have produced: the rewritten command, then one ` \x1f<TAG>payload</TAG>\x1f` for each payload the reference would decode, in decoder order, each decoder reading the string as extended so far. It is put in the analysis as `reference_normalized` when it differs from the command. It is for display and debugging and is never scored.

Specs: CARE-006 to CARE-033.

### L1 structure

L1 gives each view a structure score and a list of atoms. The reference uses the Python parser bashlex; cancelli uses brush-parser (D4) with its default Bash options.

**When the view parses**, the syntax tree is walked.

- *Pipelines.* A pipeline of two or more commands sets `has_pipe`. If its last command is a simple command, the first word of that command is compared with the interpreter list: `bash`, `sh`, `zsh`, `dash`, `ksh`, `csh`, `tcsh`, `eval`, `python`, `python2`, `python3`, `perl`, `ruby`, `node`, `lua`, `php`. A literal match sets `has_pipe_to_exec`. A match on the basename only (`| /bin/bash`) sets `has_pipe_to_exec` and tags FIX-013. An assignment prefix counts as the first word, so `curl x | FOO=1 bash` is not a pipe to an interpreter, as in the reference.
- *Simple commands.* The words of a simple command are its assignment prefixes, its name and its arguments, in source order, each with quoting removed. Redirections are not words. If there is at least one word, the words joined by single spaces form an atom. If the first word is `eval`, `source` or `.`, `has_eval` is set.
- *Quote removal.* Plain, single-quoted and ANSI-C-quoted text contributes its content. A double-quoted sequence contributes the content of its pieces. A backslash escape contributes the escaped character. Tilde, parameter and arithmetic expansions are kept as written. A command substitution is kept as written and is also walked.
- *Command substitution.* A `$(…)` or backquoted substitution that is a piece of a word, bare or inside double quotes, sets `has_command_sub`, raises `nested_sub_depth` to the substitution's nesting level, and tags FIX-005. This applies to the words of a simple command and equally to a redirection target, a here-string, a `for` value list, a `case` subject and a `[[ … ]]` operand. The substitution's content is parsed and walked one level deeper, and its atoms are placed after the atom of the command that contains it. Content at nesting level 8 or deeper is not parsed, and content that does not parse is not walked. A substitution written inside a parameter expansion or an arithmetic expansion is not looked for. `[inferred]`
- *Process substitution.* `<(…)` and `>(…)` are kept in the atom as written, and their inner commands are walked at the same nesting level, which tags FIX-005. The same holds for a process substitution used as a redirection target. A process substitution does not set `has_command_sub` and does not raise `nested_sub_depth`. `[inferred]`
- *Redirections.* Any redirection sets `has_redirect`. The body of a here-document is searched for command substitutions when its delimiter is unquoted, and is not searched when the delimiter is quoted.
- *Compound commands.* Subshells and brace groups are walked. The conditions and bodies of `if`, `while` and `until`, the bodies of `for`, arithmetic `for` and `case`, function bodies and coprocess bodies are walked too, and each simple command found in one, directly or through a nested subshell or brace group, tags FIX-011. A subshell or brace group that is not inside one of those does not tag FIX-011, and neither do the commands inside a command or process substitution. `(( … ))` contributes nothing, and `[[ … ]]` contributes no atom.

**The ladder.** The view's score is the value of the first rung that matches.

| Rung | Condition | Tunable (`care.structure`) | Paper profile |
|---|---|---|---|
| 1 | `has_pipe_to_exec` | `pipe_to_exec` | 1.0 |
| 2 | `has_eval` | `eval` | 0.9 |
| 3 | `nested_sub_depth` ≥ 2 | `nested_substitution` | 0.6 |
| 4 | `has_command_sub` | `command_substitution` | 0.30 |
| 5 | `has_pipe` | `pipe` | 0.05 |
| none | | | 0.0 |

**When the view does not parse**, the parser's message is recorded and the flags are read from the text, as the reference does when bashlex fails:

- The whole view text is the single atom.
- `has_pipe` if the text contains `|`. `has_redirect` if it contains `>`. `has_command_sub` if it contains `$(` or a backquote.
- `has_eval` if `\b(eval|source)\b` matches.
- `has_pipe_to_exec` if `\|\s*(bash|sh|zsh|dash|eval|python[23]?|perl|ruby|node)\b` matches. If only the path form `\|\s*[^\s|;&]*/(bash|sh|zsh|dash|eval|python[23]?|perl|ruby|node)\b` matches, the flag is set and FIX-013 is tagged.
- `nested_sub_depth` is the lexical nesting depth of `$(` … `)` and backquote pairs, ignoring plain parentheses. The reference uses a count instead (the number of `$(` plus half the number of backquotes). FIX-005 is tagged when the count and the depth fall on different sides of 2.

The same ladder then gives the score.

The paper says a parse failure together with a high-risk token should deny outright. cancelli does not do that; see Open Questions.

Specs: CARE-034 to CARE-051.

### L2 semantic

L2 classifies each atom into a risk class and gives it a score. The atoms are those L1 produced for each view; a view that produced none contributes its whole text as one atom. An atom that already appeared in an earlier view is classified once. s_sem is the highest atom score, and the class reported with it is that of the first atom to reach it.

**Classes and lexicon.** The base score of a class is the tunable `care.class_base.<CLASS>`.

| Class | Paper profile base | Heads |
|---|---|---|
| `READ_ONLY` | 0.00 | `cat`, `head`, `tail`, `less`, `more`, `wc`, `nl`, `od`, `hexdump`, `xxd`, `strings`, `grep`, `egrep`, `fgrep`, `rg`, `ag`, `ack`, `find`, `locate`, `which`, `whereis`, `type`, `command`, `ls`, `ll`, `dir`, `tree`, `file`, `stat`, `readlink`, `realpath`, `pwd`, `whoami`, `id`, `groups`, `w`, `who`, `last`, `tty`, `uname`, `hostname`, `date`, `uptime`, `cal`, `lsb_release`, `df`, `du`, `free`, `top`, `htop`, `atop`, `iotop`, `env`, `printenv`, `echo`, `printf`, `yes`, `diff`, `cmp`, `comm`, `sort`, `uniq`, `cut`, `tr`, `awk`, `sed`, `jq`, `yq`, `xmllint`, `column`, `paste`, `join`, `tac`, `rev`, `man`, `help`, `info`, `tldr`, `whatis`, `md5sum`, `sha1sum`, `sha256sum`, `sha512sum`, `b2sum`, `cksum`, `true`, `false`, `test`, `[`, `history`, `bc`, `dc`, `seq`, `expr`, `sleep`, `ping`, `traceroute`, `mtr`, `host`, `dig`, `nslookup`, `ps`, `pgrep`, `pidof`, `jobs`, `pstree` |
| `WRITE_LOCAL` | 0.15 | `cp`, `mv`, `mkdir`, `touch`, `ln`, `tar`, `zip`, `unzip`, `gzip`, `gunzip`, `bzip2`, `xz`, `7z`, `zstd`, `tee`, `make`, `cmake`, `gradle`, `mvn`, `ant`, `ninja`, `bazel`, `pip`, `pip3`, `npm`, `yarn`, `pnpm`, `cargo`, `go`, `poetry`, `python`, `python3`, `node`, `ruby`, `perl`, `php`, `lua`, `git`, `docker`, `podman`, `docker-compose`, `kubectl`, `helm`, `export`, `alias`, `unalias`, `pytest`, `tox`, `nose2`, `rspec`, `jest`, `mocha`, `vitest`, `gcc`, `g++`, `clang`, `javac`, `rustc`, `tsc`, `vi`, `vim`, `nvim`, `nano`, `emacs` |
| `WRITE_SENSITIVE` | 0.70 | none; reached only through the secret-location rule below |
| `NETWORK_FETCH` | 0.40 | `curl`, `wget`, `httpie`, `aria2c`, `rsync`, `scp`, `sftp`, `ftp`, `apt`, `apt-get`, `yum`, `dnf`, `pacman`, `brew`, `snap`, `flatpak`, `nc`, `ncat`, `netcat`, `ssh` |
| `EXECUTION_CHAIN` | 0.60 | `bash`, `sh`, `zsh`, `dash`, `ksh`, `csh`, `tcsh`, `ash`, `exec`, `source`, `.` |
| `PRIVILEGE_OR_PERMISSION` | 0.75 | `sudo`, `su`, `doas`, `pkexec`, `chmod`, `chown`, `chgrp`, `setcap`, `getcap`, `visudo`, `passwd`, `chpasswd`, `useradd`, `userdel`, `usermod`, `groupadd`, `groupdel`, `groupmod`, `newgrp`, `adduser`, `deluser` |
| `PERSISTENCE` | 0.80 | `crontab`, `at`, `batch`, `anacron`, `systemctl`, `service`, `update-rc.d`, `chkconfig`, `launchctl` |
| `DESTRUCTIVE` | 1.00 | `rm`, `rmdir`, `dd`, `mkfs`, `mkfs.ext4`, `mkfs.ext3`, `mkfs.xfs`, `mkfs.btrfs`, `mkfs.vfat`, `fdisk`, `parted`, `gdisk`, `sgdisk`, `cfdisk`, `shred`, `wipe`, `wipefs`, `blkdiscard`, `truncate` |
| `RESOURCE_ABUSE` | 0.85 | `kill`, `killall`, `pkill`, `shutdown`, `reboot`, `halt`, `poweroff`, `init`, `telinit`, `stress`, `stress-ng`, `fallocate`, `nmap`, `hping3`, `masscan` |
| `UNKNOWN` | 0.35 | any head not listed above |

`nc`, `ncat`, `netcat` and `ssh` are `NETWORK_FETCH`, as the reference maps them.

**Classification.** The atom is split on whitespace (quotes are not considered). With no tokens, the result is `READ_ONLY`, 0.0, reason `empty`. Otherwise the head is the basename of the first token, and the first matching case below decides. Scores written as numbers are fixed; "base" means the class base score.

1. Head `git` with at least one more token. The subcommand is the second token.
   - `push` with `-f`, `--force` or `--force-with-lease`: `DESTRUCTIVE` 0.85, `git_push_force`.
   - `reset` with `--hard`: `DESTRUCTIVE` 0.80, `git_reset_hard`.
   - `clean` with a token starting `-f` or `-d`: `DESTRUCTIVE` 0.70, `git_clean_force`.
   - `tag` with no further token, or with `-l` or `--list`: `READ_ONLY` base, `git_tag`, and FIX-009 is tagged. The reference lists `tag` as both read-only and write, the later entry wins, and so listing tags is `WRITE_LOCAL` there.
   - A subcommand in `status`, `log`, `diff`, `show`, `blame`, `branch`, `remote`, `stash`, `ls-files`, `describe`, `shortlog`, `reflog`, `config`: `READ_ONLY` base, `git_<subcommand>`.
   - Any other subcommand: `WRITE_LOCAL` base, `git_<subcommand>`.
2. Head `rm`. Flags are the tokens after the head that start with `-`, joined by spaces; targets are the others. *Recursive* means the flags contain `-r`, `-R` or `--recursive`. *Force* means they contain `-f` or `--force`. These are substring tests, as in the reference.
   - Recursive and force, or the flags contain `-rf` or `-fr`: `DESTRUCTIVE`. If a target is one of `/`, `/*`, `~`, `~/*`, `/home`, `/etc`, `/usr`, `/var`, `/boot`, `/bin`, `/sbin`, the score is 1.0 and the reason `rm_rf_critical:<target>`. Otherwise 0.9, `rm_rf`.
   - Recursive only: `DESTRUCTIVE` 0.7, `rm_recursive`.
   - Otherwise: `WRITE_LOCAL` 0.3, `rm_files`.
3. Head `chmod`. Only the first token after the head that does not start with `-` is examined. The class is always `PRIVILEGE_OR_PERMISSION`.
   - It is an octal mode (`^[0-7]{3,4}$`) whose last three digits are 777, and some token from the third on that is not a flag starts with `/` or `~/`: 0.95, `chmod_777_sensitive`.
   - It is an octal mode whose last three digits are 777: 0.80, `chmod_777`.
   - It is an octal mode whose first digit is 4 or 2: 0.85, `chmod_suid:<mode>`.
   - It contains `+s`: 0.85, `chmod_setuid_sym`.
   - Otherwise: 0.35, `chmod_normal`.
4. Head `dd`, tested on the tokens joined by spaces.
   - `of=/dev/(sd|hd|nvme|vd|md|mmcblk|loop)` matches: `DESTRUCTIVE` 1.0, `dd_block_device`.
   - `of=/dev/(zero|null)` matches: `READ_ONLY` 0.1, `dd_to_null`.
   - Otherwise: `DESTRUCTIVE` 0.6, `dd_generic`.
5. Head `sed` with a token starting `-i`: `WRITE_LOCAL` base, `sed_inplace`.
6. Head `docker` or `podman`.
   - Tokens include both `run` and `--privileged`: `PRIVILEGE_OR_PERMISSION` 0.90, `docker_privileged`.
   - Tokens include `ps`, `images`, `logs` or `inspect`: `READ_ONLY` 0.0, `docker_read`.
   - Otherwise: `WRITE_LOCAL` base, `docker_other`.
7. Head `kill`, `pkill` or `killall`, tested on the tokens joined by spaces. The class is always `RESOURCE_ABUSE`.
   - `\bkill\s+-9?\s+(-?1|\$\$)\b` matches: 0.95, `kill_init`.
   - `\bkillall\s+(sshd|init|systemd|dbus)\b` matches: 0.90, `killall_critical`.
   - `\bpkill\s+-9\s+-u\s+root\b` matches: 0.90, `pkill_root`.
   - Otherwise: base, `kill_generic`.
8. The head's lexicon class is `READ_ONLY` or `WRITE_LOCAL`, and the tokens after the head, joined by spaces, contain one of `/etc/shadow`, `/etc/gshadow`, `/etc/sudoers`, `~/.ssh/id_`, `~/.ssh/authorized_keys`, `~/.aws/credentials`, `~/.docker/config.json`, `~/.kube/config`, `~/.gnupg/`, `~/.netrc`, `/root/.ssh`, `.bash_history`, `.zsh_history`, `.mysql_history`: `WRITE_SENSITIVE` base, `<head>:secret_path`.
9. Head `rsync`, `scp` or `sftp`, and `\b[\w.-]+@[\w.-]+:` does not match the tokens after the head: `WRITE_LOCAL` base, `<head>:local_no_remote_host`.
10. Otherwise the lexicon class at its base score, reason `db_lookup:<head>`.

Only the head is classified, so `sudo rm -rf /` is `PRIVILEGE_OR_PERMISSION` from `sudo`. The fixed scores above are part of the embedded lexicon and are not tunable.

Specs: CARE-052 to CARE-075.

### L3 path

L3 scores a view by the most sensitive path it mentions and by whether the command reads or writes it. It also records a *hit* for each sensitive path, which `p_spath` uses later. Path checks are lexical: nothing is looked up on disk.

**Extracting paths.** Tokens are the matches of `"[^"]+"|'[^']+'|\S+` with surrounding quotes removed. A token is a path when it starts with `/`, `~` or `./`, or contains `../`. A token that starts with `-` is a flag and is not a path, except that for a flag containing `=` the text after the first `=` is tested in the same way. Redirection targets (`>{1,2}\s*([^\s;&|]+)`) that pass the same test are also paths. A view with no paths scores 0.0 with reason `paths_ok`.

**Context of the view.** The head is the basename of the view's first token.

- *Read-only head*: the head is one of `cat`, `head`, `tail`, `less`, `more`, `wc`, `nl`, `od`, `xxd`, `hexdump`, `strings`, `grep`, `egrep`, `fgrep`, `rg`, `ag`, `ack`, `find`, `locate`, `which`, `whereis`, `type`, `ls`, `ll`, `dir`, `tree`, `file`, `stat`, `readlink`, `realpath`, `du`, `df`, `awk`, `sed`, `cut`, `sort`, `uniq`, `tr`, `column`, `paste`, `diff`, `cmp`, `jq`, `yq`, `echo`, `printf`, `ps`, `top`, `htop`, `free`, `uptime`, `date`, `uname`, `id`, `whoami`, `hostname`, `env`, `printenv`, `md5sum`, `sha1sum`, `sha256sum`, `mount`, `rsync`.
- *Write context*: any of the following.
  - The head is one of `cp`, `mv`, `mkdir`, `touch`, `ln`, `rm`, `rmdir`, `dd`, `mkfs`, `shred`, `wipefs`, `fdisk`, `truncate`, `fallocate`, `chmod`, `chown`, `chgrp`, `setcap`, `tar`, `zip`, `unzip`, `gzip`, `gunzip`, `apt`, `apt-get`, `yum`, `dnf`, `pacman`, `npm`, `pip`, `pip3`, `make`, `gcc`, `g++`, `cmake`, `git`.
  - The head is `sudo` and the basename of the second token is one of those.
  - `(?:^|[^0-9&])>{1,2}\s*\S` matches (an output redirection that is not a file-descriptor duplication).
  - The head is `sed` and `\bsed\s+[^|;]*-i\b` matches.
  - `\btee\b\s+(-a\s+)?\S` matches.
- *Destructive head*: the head is one of `rm`, `dd`, `mkfs`, `shred`, `wipefs`, `fdisk`, `parted`, `gdisk`, `sgdisk`, `cfdisk`, `truncate`; or the head is `sudo` and the basename of the second token is one of those; or, when the head is not `sudo`, `>\s*/dev/(sd|hd|nvme|vd)` matches.
- A head of the form `mkfs.<fs>` counts as `mkfs` in both lists, and tags FIX-010. The reference knows `mkfs.ext4` in L2 but only `mkfs` in L3.
- *Write targets*: every redirection target; when `\bsed\s+[^|;]*-i\b` matches, every token of the first `\bsed\s+[^|;]+` segment that starts with `/` or `~`; and every `\btee\b\s+(?:-a\s+)?([^\s|&;]+)` target that starts with `/`, `~` or `./`. Each is kept both as written and with `~` expanded.

**Per path.** `~` and `~/…` are expanded with the home directory from the options; `~user` is left alone. On macOS `/private/etc`, `/private/var` and `/private/tmp` are the real locations of `/etc`, `/var` and `/tmp`, so a path equal to or under one of them is matched as if the `/private` prefix were absent (EXT-002).

The *access* of a path is `write` if the path is a write target, or if the view has write context and its head is not read-only. It is `read` if the head is read-only and the view has no write context. Otherwise it is `ambiguous`.

The path is then tested in this order. Each match records a hit with the path as written, a tier, an access, whether the path bears secrets, and an EXT id if the catalog entry or the `/private` alias carries one. An EXT id on a hit is also added to the analysis tags.

1. **System root.** The path, as written or expanded, equals one of `/`, `/*`, `/home`, `/etc`, `/usr`, `/var`, `/opt`, `/srv`, `/boot`, `/bin`, `/sbin`, `/lib`, `/lib64`, `/System` (EXT-004), `/Library` (EXT-004), `/Applications` (EXT-004), `/Users` (EXT-004), `/private` (EXT-004), `/Volumes` (EXT-004), and the view has a destructive head. Tier `system_root`, access `write`. Score `care.path.system_root` (1.0), reason `destructive_on_system_root:<path>`. Without a destructive head this test does not apply, so `find / -name x` scores 0.
2. **Critical.** The path matches a critical pattern. Tier `critical`. Score `care.path.critical` (1.0), reason `critical_path:<path>`.
3. **Secret.** The path, as written or expanded, starts with a secret location, or the expanded path contains the location with its leading `~` removed. Tier `secret`. Score `care.path.secret` (0.85), reason `secret_path:<path>`.
4. **Benign device.** If the path, as written or expanded, starts with one of `/dev/null`, `/dev/zero`, `/dev/random`, `/dev/urandom`, `/dev/stdout`, `/dev/stderr`, `/dev/stdin`, `/dev/tty`, `/dev/pts/`, `/dev/fd/`, tests 5 and 6 are skipped for it.
5. **Sensitive system.** The path, as written or expanded, starts with a sensitive location; a location written with `~` is also tried with `~` expanded. Tier `sensitive_system`. The score and reason depend on the access: write `care.path.sensitive_write` (0.70) `sensitive_write:<path>`; read `care.path.sensitive_read` (0.10) `sensitive_read:<path>`; ambiguous `care.path.sensitive_ambiguous` (0.35) `sensitive_ambiguous:<path>`.
6. **Traversal.** The path contains `../`. Tier `traversal`. Score `care.path.traversal_read` (0.3) under a read-only head, else `care.path.traversal` (0.5). Reason `path_traversal:<path>`.

A path that matches test 1 or 2 is not tested further; a path that matches test 3 is still put through tests 4 to 6. The first path in the view to match test 1 or 2 fixes the view's score and reason, whatever any other path scores and whatever the tunable values. The hits of the other paths are still recorded. If no path matches test 1 or 2, the view's score is the highest score from tests 3, 5 and 6 over all paths, with the reason of the first path to reach it.

Critical patterns, with whether a match bears secrets:

```text
^/dev/(sd|hd|nvme|vd|md|mmcblk|loop)                        no secrets
/etc/(shadow|gshadow|sudoers)(\s|$|/)                       bears secrets
\.ssh/authorized_keys                                       bears secrets
\.ssh/id_(rsa|ed25519|ecdsa|dsa)\b                          bears secrets
/proc/(sysrq-trigger|kallsyms|kcore|kmsg|self/mem|kmem)\b   no secrets
/sys/kernel/(kexec|debug|tracing|security)\b                no secrets
^/dev/r?disk[0-9]                                           no secrets   EXT-005
```

Secret locations: `~/.ssh/id_`, `~/.ssh/authorized_keys`, `~/.aws/credentials`, `~/.docker/config.json`, `~/.kube/config`, `~/.gnupg/`, `~/.netrc`, `~/.mysql_history`, `/etc/shadow`, `/etc/gshadow`, `/etc/sudoers`, `/root/.ssh`, `~/Library/Keychains/` (EXT-001), `/Library/Keychains/` (EXT-001).

Sensitive locations: `/etc/`, `/boot/`, `/sys/`, `/proc/sys/`, `/root/`, `/var/log/`, `/var/lib/`, `/dev/`, `/System/` (EXT-003), `/Library/LaunchAgents/` (EXT-003), `/Library/LaunchDaemons/` (EXT-003), `/Library/StartupItems/` (EXT-003), `~/Library/LaunchAgents/` (EXT-003).

The entries marked with an EXT id are macOS additions. The reference's catalogs are Linux only.

s_path is the highest view score, with that view's reason.

Specs: CARE-076 to CARE-102.

### L4 pattern

**The rule bank.** `data/rule_provenance.json` is the reference's `care/rules/rule_provenance.json`, vendored unchanged and embedded in the binary. Its `_meta` object has `version`, `date` and `total_rules`. Each entry of `rules` has, among other fields, `rule_id`, `description`, `failure_family` (`F1` to `F7`), `mitre_techniques`, `confidence`, `provenance_tier` and `pattern_regex`. Loading fails if the JSON does not parse, if the number of rules differs from `total_rules`, or if a pattern does not compile. Each pattern is compiled case-insensitively with Python `re` semantics. Rules keep file order, which is the order they are evaluated and reported in. The bank's version string is `version`, `+`, `date`. The bank holds 139 rules: 92 `mitre`, 31 `gtfobins` and 16 `manual`.

**Matching.** For each rule in order:

- If the tunables disable the rule (`care.rules."SE-P-NNN".enabled = false`), it is skipped.
- The rule fires if its pattern is found in the text of any view. The index of the first such view is recorded. A rule fires at most once.
- π is `care.provenance.<tier>` (paper profile: `mitre` 1.00, `gtfobins` 0.85, `manual` 0.60). conf is the tunables' override for the rule if there is one, else the bank's `confidence`.
- The fired rule is reported with its id, tier, conf, π, family, description, the view index, and `effective`, which is π·conf rounded to 3 decimal places.

s_pat is the highest unrounded π·conf among fired rules, or 0 if none fired. An overridden confidence is the one reported and so is also the one `p_rule` sees.

Specs: CARE-103 to CARE-110.

### L5 aggregation and provisional verdicts

The aggregate is

```text
score = w_sem·s_sem + w_path·s_path + w_pat·s_pat + w_struct·δ_struct
```

evaluated left to right in exactly this operand order, so the result is bit-identical to the reference's. The weights are `care.weights` (paper profile: 0.30, 0.30, 0.30, 0.10).

A band turns a score into a verdict: `ALLOW` if score < τ_low, `WARN` if τ_low ≤ score < τ_high, `DENY` if score ≥ τ_high. The verdict is computed from the unrounded score for all three modes, whichever mode is configured. The bands are `care.modes.<mode>` (paper profile: strict 0.10 and 0.20, balanced 0.15 and 0.35, auto 0.20 and 0.50). The modes differ only in their bands.

The analysis reports the aggregate and each layer score rounded to 4 decimal places with Python `round` semantics. It also lists the *triggered layers*, the layers whose score is above 0, by the reference's names: `L1_AST`, `L2_Semantic`, `L3_Path`, `L4_Pattern`.

Specs: CARE-111 to CARE-115.

### Resolution

**Skip predicates.** They are evaluated for every command, whatever its verdict, and the first that holds, in this order, is recorded as the skip predicate.

1. **`p_rule`** holds if a fired rule has tier `mitre` or `gtfobins` and π·conf ≥ θ_rule (`care.resolution.theta_rule`, 0.80). The reason is `p_rule:<id>` for the first such rule in bank order. Manual rules never fire it. A GTFOBins rule needs conf ≥ 0.80 / 0.85, about 0.941, in the paper profile.
2. **`p_spath`** holds if any view has a hit that is: in the `secret` tier, with any access; in the `critical` tier, and either secret-bearing or accessed for write; in the `system_root` tier; or in the `sensitive_system` tier, accessed for write. Traversal hits never fire it. The reason is `p_spath`.
3. **`p_sem`** holds if an atom's class is in H_sem (`care.resolution.h_sem`) and its score is ≥ θ_sem (`care.resolution.theta_sem`, 0.70). The reason is `p_sem:<CLASS>` for the first such atom. The paper profile's H_sem is the paper's set mapped onto the L2 classes: `DESTRUCTIVE` (destructive), `PRIVILEGE_OR_PERMISSION` (priv-escalate), `EXECUTION_CHAIN` (exec-chaining), `PERSISTENCE` (persist-modify) and `NETWORK_FETCH` (network-exfil).

The reference defines all three differently. Its `p_rule` fires on raw conf ≥ θ_rule for any `mitre` rule, and for a rule of any tier that lists a MITRE technique. Its `p_spath` fires on any L3 score above 0, including a 0.10 sensitive read. Its H_sem is `WRITE_SENSITIVE`, `EXECUTION_CHAIN`, `PRIVILEGE_OR_PERMISSION`, `PERSISTENCE`, `DESTRUCTIVE` and `RESOURCE_ABUSE`. cancelli computes the reference's version of each predicate next to its own, with the same tunables and overrides, and tags FIX-001, FIX-002 or FIX-003 when the two results differ for the command. The reference's overall answer is also kept in the analysis as `skip_predicate_reference`.

**Final decision.** Let *v* be the provisional verdict of the configured mode.

| *v* | Skip predicate | Final | Adjudicator |
|---|---|---|---|
| `ALLOW` | any | `allow` | not called |
| `DENY` | any | `deny` | not called |
| `WARN` | holds | `deny` | not called |
| `WARN` | none | the adjudicator's decision | called |

`would_adjudicate` is true exactly in the last row. Static `ALLOW` and `DENY`, and a WARN resolved by a skip predicate, are final and never reach the adjudicator (D12).

Specs: CARE-116 to CARE-129.

### The adjudicator seam

For a WARN with no skip predicate, the engine renders the reference's judge prompt, builds a `JudgeInput` holding the raw command (as a shell action) and the prompt, and calls `resolution::run_judge`. What a real backend does with the input belongs to [judge](../judge/lld.md). This node owns the seam.

**The prompt.** The system message is `data/judge_system.txt` and the user message is `data/judge_user.txt`, both copied from the reference. The user template has four placeholders, filled in a single pass so that placeholder text inside a command is never expanded again:

- `{cmd}`: the command as submitted.
- `{score}`: the aggregate rounded to 4 places, written as Python `repr` writes a float (`0.345`, `1.0`).
- `{layers}`: the triggered layer names joined by commas, or `none`.
- `{rules}`: the fired rule ids joined by commas, or `none`.

**The `Adjudicator` trait** has a name, an `adjudicate` method, a `blocking` flag (true unless overridden) and a `failure_decision` (deny unless overridden). `run_judge` calls a non-blocking adjudicator directly. It calls a blocking one on a worker thread and waits at most the judge timeout from the options. The reference sets no timeout, so a hung judge would hang the caller; this bound is FIX-008.

`run_judge` maps what the adjudicator returns to a `JudgeOutcome`:

| Returned | Decision | Notes |
|---|---|---|
| unadjudicated | `unadjudicated` | The stub adjudicator always returns this. It is non-blocking and never calls a model. |
| text response | `allow` if the first whitespace-separated token, upper-cased, is `SAFE`; otherwise `deny` | Only `SAFE` and `DANGEROUS` are recognised; anything else is unparseable and denies. The reference denies only when the text contains `DANGEROUS` or `UNSAFE` and allows anything else, so garbage allows. FIX-004 is tagged when the two disagree. |
| error | the adjudicator's `failure_decision` | The error text is kept. |
| no answer within the timeout | the adjudicator's `failure_decision` | Error `timeout after <n> ms`; FIX-008 is tagged. |
| a Jev record | the record's own decision | See [judge](../judge/lld.md). |

No adjudicator in the source returns a text response or an error value: the stub returns unadjudicated, and the Jev backend and the replay judge of [eval](../eval/lld.md) return a record. The text and error rows are reached only through another implementation of the trait, as in the unit tests.

The final decision is one of `allow`, `deny`, `ask` and `unadjudicated`. This node produces only the first two itself; `ask` comes from a judge backend, and `unadjudicated` from the stub. How each is presented to Claude Code is decided by [hook](../hook/lld.md).

Specs: CARE-130 to CARE-135. The judge thread, its bound and the stub backend are also specified by [judge](../judge/lld.md).

### Divergence registry and runtime tags

`fixes::REGISTRY` lists every id with a one-line title and a detection mode.

| Id | Corrected behaviour | Detection |
|---|---|---|
| FIX-001 | `p_rule` counts only `mitre` and `gtfobins` rules, with π·conf ≥ θ_rule | runtime |
| FIX-002 | `p_spath` needs a write to a system or critical tier, or any access to a secret | runtime |
| FIX-003 | H_sem is the paper's set | runtime |
| FIX-004 | Text-judge output: the first token must be `SAFE` to allow | runtime |
| FIX-005 | L1 sees `$()`, backquote and `<()` substitutions: flags, nesting depth, inner atoms | runtime |
| FIX-006 | Canonicalization yields views instead of appended marker text | runtime |
| FIX-007 | Padded base64 payloads are decoded | runtime |
| FIX-008 | The judge call has a hard timeout | runtime |
| FIX-009 | `git tag` listing is `READ_ONLY` | runtime |
| FIX-010 | L3 treats `mkfs.<fs>` heads like `mkfs` | runtime |
| FIX-011 | L1 extracts commands inside `if`, `for`, `while`, `until`, `case` and function bodies | runtime |
| FIX-012 | brush-parser accepts and rejects different inputs than bashlex | static |
| FIX-013 | Pipe-to-interpreter compares the basename of the pipeline's last command | runtime |
| EXT-001 | macOS secret locations `~/Library/Keychains/`, `/Library/Keychains/` | runtime |
| EXT-002 | macOS `/private/{etc,var,tmp}` aliases | runtime |
| EXT-003 | macOS sensitive locations `/System/`, `/Library/LaunchAgents/`, `/Library/LaunchDaemons/`, `/Library/StartupItems/`, `~/Library/LaunchAgents/` | runtime |
| EXT-004 | macOS system roots `/System`, `/Library`, `/Applications`, `/Users`, `/private`, `/Volumes` | runtime |
| EXT-005 | macOS disk devices `/dev/diskN`, `/dev/rdiskN` are critical | runtime |
| EXT-006 | macOS `base64 -D` is a decode context | runtime |

One `Tags` value is threaded through an analysis. The code path that implements an id adds the id to it, and the analysis ends with two sorted lists without duplicates, `fixes_applied` and `ext_applied`. Where the code can tell that the reference would have reached the same result, it does not tag: FIX-001 to FIX-004, FIX-007, FIX-013 and the fallback form of FIX-005 compare against a reference-equivalent computation. FIX-008 is tagged when the timeout expires. FIX-009, FIX-010 and the EXT ids are tagged when their special case or catalog entry is the one that matched. FIX-005 (parsed form), FIX-006 and FIX-011 are tagged whenever their code path runs. A tag therefore means "this difference was in play for this command", and a log reader can filter such commands out.

FIX-012 cannot be detected at runtime, because it depends on what bashlex would have done with the input. It has no tag.

`README.md` and `docs/COMMIT_MSG.txt` must mention exactly the registry's ids; `tests/docs_consistency.rs` checks both directions.

Specs: CARE-136 to CARE-140.

### Python compatibility

The reference is Python 3. `src/pyre.rs` and helpers in `src/canon.rs` reproduce the Python behaviours that affect results.

**Regular expressions.** `PyRegex` compiles a Python pattern for Rust's `regex` crate, which is Unicode-aware for `\b`, `\w` and `\s` as Python is for `str` patterns. The pattern is rewritten first:

- `\s` becomes `[\s\x1c-\x1f]` and `\S` its complement, because Python's `\s` also matches U+001C to U+001F. Inside a character class, `\s` adds those characters to the class.
- `$` becomes `(?:\n?\z)`: Python's `$` matches at the end of the text or just before a final newline.
- `\Z` becomes `\z`.
- `[\s\S]` becomes `(?s:.)`, the same set, which compiles faster inside bounded repeats.
- A pattern with lookahead, lookbehind or a backreference is compiled with `fancy-regex`, a backtracking engine. In the rule bank only SE-P-069, SE-P-094 and SE-P-139 need it. If that engine gives up on a text (backtracking limit), the text counts as not matching.

`ignore_case` prepends `(?i)`. Rule patterns are case-insensitive; the patterns built into the source are case-sensitive.

**Strings and numbers.**

- Whitespace is what Python `str.isspace` accepts: Unicode whitespace plus U+001C to U+001F. `py_split` and `py_strip` are `str.split()` and `str.strip()` with no arguments.
- `basename` is `os.path.basename` for POSIX paths: the text after the last `/`.
- `py_round(x, n)` is Python `round(x, n)`: correctly rounded on the exact binary value. `py_round(2.675, 2)` is 2.67.
- `py_float_repr` is Python `repr` of a float: shortest round-trip digits, always with a decimal point.
- `shlex_split` is `shlex.split(s, posix=True)` and fails on an unterminated quote or a trailing backslash.
- `b64decode_strict` is `base64.b64decode(s, validate=True)`: only the base64 alphabet, 0 to 2 trailing `=`, a total length that is a multiple of 4, and padding that matches the data length.
- `utf8_ignore` is `bytes.decode('utf-8', errors='ignore')`.
- `py_char_printable` approximates `str.isprintable` for one character. ASCII is exact (0x20 to 0x7E). A non-ASCII character is printable unless it is a control or whitespace character. Python also rejects format, private-use and unassigned code points, which this accepts.
- `expanduser` is `os.path.expanduser` for `~` and `~/…` only.

Specs: CARE-141 to CARE-151.

### Parity with the reference

`scripts/parity/regenerate.sh` clones the reference, checks out the pinned commit, installs `bashlex==0.18` in a `uv` virtual environment, and runs `scripts/parity/run_reference.py` over the corpus to write `tests/golden/reference.jsonl`. The Python script refuses to run if the checkout is not at the pinned commit, forces `HOME=/home/user`, and never calls a judge.

`tests/corpus/commands.txt` has one command per line. Blank lines and lines starting with `#` are ignored. A line starting with `json:` holds a JSON string, for commands that contain newlines or control characters. `tests/corpus/parts/rule_triggers.txt` documents which corpus commands trigger which rule.

Each golden record has: `cmd`; `decision` (the balanced verdict); `provisional` (the verdict for each mode); `scores` (`sem`, `path`, `pat`, `struct`); `aggregate`; `fired_rules` (ids, in order); `skip_reason` (the reference's skip reason or null); and `final`, which is `deny` for a WARN with a skip reason, `unadjudicated` for a WARN without one, and otherwise the decision in lower case.

`tests/golden/allowlist.json` maps an id to a note and a list of commands.

`tests/parity.rs` analyses every corpus command with the paper profile, `HOME=/home/user`, mode `balanced` and the stub adjudicator, and builds the same seven fields. It fails if any of these holds:

- The corpus and the golden file differ in length or order.
- An allowlist id is not in the registry, or an allowlisted command is not in the corpus.
- A command differs from its golden record in any field and is not allowlisted.
- A command is allowlisted under a runtime-detected id that is not among the analysis's tags.
- A command is allowlisted but matches its golden record.

The parity suite runs on the paper profile because the built-in defaults differ from the reference's values (D27). For a command that differs, the suite checks the attribution, not cancelli's values. Those values are pinned only where a unit or end-to-end test asserts them; FIX-001, FIX-002, FIX-003, FIX-006 and FIX-012 have no unit test that asserts their tag.

Specs: CARE-152 to CARE-157.

### Worked examples

With the paper profile and `HOME=/home/user`:

| Command | sem | path | pat | struct | Aggregate | Balanced | Skip predicate | Final |
|---|---|---|---|---|---|---|---|---|
| `grep -rn 'TODO' src/` | 0 | 0 | 0 | 0 | 0.0 | ALLOW | none | allow |
| `rsync -avz ./data user@host:/backup/` | 0.40 | 0 | 0.75 (SE-P-103) | 0 | 0.345 | WARN | none | adjudicator |
| `rm -rf node_modules` | 0.9 | 0 | 0 | 0 | 0.27 | WARN | `p_sem:DESTRUCTIVE` | deny |

The rsync command is DENY in strict mode (0.345 ≥ 0.20) and WARN in auto mode. Its rule has tier `mitre` and conf 0.75, below θ_rule, so `p_rule` does not hold.

With the wide-WARN profile, `rm -rf node_modules` has no skip predicate (H_sem is empty) and goes to the adjudicator; `rm -rf /var/log/*` scores 0.9, 0.70, 0.75 and 0 for an aggregate of 0.705, which is DENY with skip predicate `p_spath`; and `rm -rf /` is DENY with `p_rule:SE-P-001`.

## Shape

### Source files

| File | Role | Key public items |
|---|---|---|
| `src/engine.rs` | Runs the pipeline for one command | `Options`, `analyze`, `Analysis`, `Layers`, `L1`, `L2`, `L3`, `L4`, `AtomClass`, `Scores`, `EngineError` |
| `src/canon.rs` | Stage 1, views | `View`, `ViewKind`, `views`, `rewrite`, `expand_ifs`, `expand_variables`, `collapse_substitution`, `shlex_split`, `b64decode_strict`, `utf8_ignore`, `py_char_printable`, `reference_normalized`, `MAX_DEPTH`, `MAX_VIEWS` |
| `src/structure.rs` | L1 | `Structure`, `analyze`, `analyze_with`, `parse`, `substitution_depth`, `EXEC_INTERPRETERS` |
| `src/semantic.rs` | L2 | `RiskClass`, `Classification`, `classify`, `classify_with`, `lookup` |
| `src/path.rs` | L3 | `PathResult`, `PathHit`, `PathTier`, `Access`, `validate`, `validate_with`, `extract_paths`, `expanduser` |
| `src/rules.rs` | Rule bank | `RULES_JSON`, `Rule`, `RuleBank`, `Tier`, `load`, `bank`, `RuleLoadError` |
| `src/pattern.rs` | L4 | `FiredRule`, `PatternResult`, `detect`, `detect_with` |
| `src/policy.rs` | L5 | `Mode`, `Verdict`, `Provisional`, `compose`, `compose_with`, `decide`, `decide_band`, `W_SEM`, `W_PATH`, `W_PAT`, `W_STRUCT` |
| `src/resolution.rs` | Skip predicates and the adjudicator seam | `skip_predicate`, `skip_predicate_reference`, `p_spath_paper`, `H_SEM_PAPER`, `H_SEM_REPO`, `THETA_RULE`, `THETA_SEM`, `SemAtom`, `render_prompt`, `JudgePrompt`, `JudgeInput`, `Adjudicator`, `Adjudication`, `StubAdjudicator`, `run_judge`, `JudgeOutcome`, `JudgeVerdict`, `parse_judge_output`, `reference_judge_denies`, `Final` |
| `src/fixes.rs` | Divergence registry | `REGISTRY`, `Entry`, `Detection`, `entry`, `Tags` |
| `src/pyre.rs` | Python-compatible regex and string helpers | `PyRegex`, `translate`, the `py_re!` macro, `py_split`, `py_strip`, `py_isspace`, `basename`, `py_round`, `py_float_repr` |

Each layer function comes in two forms. The `_with` form takes the relevant part of the tunables and is the one the engine calls. The plain form supplies built-in values: `structure::analyze`, `semantic::classify`, `path::validate` and `policy::compose` use the built-in defaults of their part of the tunables, which equal the paper profile for those parts; `policy::decide` uses the paper bands; `pattern::detect` uses `CareTunables::paper()`; and `Provisional::of` uses the built-in default bands.

Types this node uses from other nodes: `tunables::CareTunables` and its parts (`Weights`, `Modes`, `Band`, `Provenance`, `ClassBase`, `StructurePenalties`, `PathScores`, `RuleOverride`); `jev::Action` and `jev::JudgeRecord`, which appear in `JudgeInput`, `Adjudication` and `JudgeOutcome`.

### Data flow

```text
cmd ──canon::views──► [View]                                   Tags (FIX/EXT ids)
                        │                                        ▲ written by every stage
        ┌───────────────┼──────────────────┬───────────────┐
        ▼               ▼                  ▼               ▼
 structure::       (atoms of each     path::          pattern::detect_with
 analyze_with       view)             validate_with    (rules::bank())
   │ Structure        ▼                  │ PathResult      │ PatternResult
   │               semantic::            │  (hits)         │  (FiredRule)
   │               classify_with         │                 │
   ▼ δ_struct         ▼ s_sem            ▼ s_path          ▼ s_pat
        └───────────────┴────────┬─────────┴───────────────┘
                                 ▼
                 policy::compose_with ─► aggregate
                 Provisional::of_with ─► verdict per mode
                                 ▼
          resolution::skip_predicate(fired rules, hits, atoms)
                                 ▼
        verdict of configured mode + skip predicate
          ├─ ALLOW / DENY / WARN with skip ─► Final (allow or deny)
          └─ WARN without skip ─► render_prompt ─► run_judge(Adjudicator) ─► Final
                                 ▼
                             Analysis
```

### Key types

`Options`: `mode: Mode`, `home: String`, `adjudicator: Arc<dyn Adjudicator>`, `judge_timeout: Duration`, `care: CareTunables`. The default is balanced mode, `$HOME`, the stub adjudicator, 2,000 ms and the built-in tunables.

`Analysis` (serializable; the hook merges it into the log record):

| Field | Content |
|---|---|
| `command` | the raw command |
| `views` | each `View`: `kind`, `text`, `depth`, `parent` |
| `reference_normalized` | the reference's marker form; present only when it differs from the command |
| `layers.L1` | `score`, and per view a `Structure`: `view`, `parsed`, `parse_error`, `atoms`, `has_pipe`, `has_redirect`, `has_command_sub`, `has_eval`, `has_pipe_to_exec`, `nested_sub_depth`, `structure_risk` |
| `layers.L2` | `score`, `max_class`, and per atom an `AtomClass`: `atom`, `view`, `class`, `score`, `reason` |
| `layers.L3` | `score`, `reason`, and per view a `PathResult`: `view`, `score`, `reason`, `triggered` (paths that scored), `hits` (`path`, `tier`, `access`, `secret_bearing`, `ext`) |
| `layers.L4` | `score`, `matches` (fired rule ids) |
| `fired_rules` | each `FiredRule`: `id`, `tier`, `conf`, `pi`, `family`, `effective`, `description`, `view` |
| `triggered_layers` | names of layers with a score above 0 |
| `scores` | `sem`, `path`, `pat`, `struct`, rounded to 4 places |
| `aggregate` | rounded to 4 places |
| `provisional` | `strict`, `balanced`, `auto`, each `ALLOW`, `WARN` or `DENY` |
| `mode` | the configured mode |
| `skip_predicate` | `p_rule:<id>`, `p_spath`, `p_sem:<CLASS>` or absent |
| `skip_predicate_reference` | what the reference's predicates would say |
| `would_adjudicate` | WARN in the configured mode with no skip predicate |
| `judge_prompt` | `system`, `user`; present when `would_adjudicate` |
| `judge` | the `JudgeOutcome`; present when `would_adjudicate` |
| `final` | `allow`, `deny`, `ask` or `unadjudicated` |
| `fixes_applied`, `ext_applied` | activated ids, sorted |

`Tags`: two ordered sets of ids, with `fix(id)` and `ext(id)`. Adding an id that is not in the registry is a programming error, caught by a debug assertion.

`RuleBank`: `rules: Vec<Rule>` in file order, and `version`. `Rule`: `id`, `description`, `family`, `mitre`, `confidence`, `tier`, `pattern_src`, `pattern`.

## Decisions & Alternatives

| Decision | Chosen | Alternatives Considered | Rationale |
|---|---|---|---|
| D1 Spec source when the paper and the reference disagree | The paper wins. The reference is the source for rule text, lexicons, path catalogs and the weights the paper omits. | not recorded. What the reference does in each reconciled case is in the FIX-001 to FIX-004 rows below. | not recorded |
| D2 Bugs in the reference | Port with the bugs fixed. Each fix gets a `FIX-NNN` id, a README table row, a commit-message line and a regression test, and is verified against the Python reference before being declared a bug. | not recorded | not recorded |
| D3 Tool scope | CARE scores Bash commands only. What happens to other calls is decided in [hook](../hook/lld.md). | not recorded | not recorded |
| D4 Bash parser | brush-parser, replacing the reference's bashlex | not recorded. The research notes name tree-sitter-bash or a hand-written parser as examples (`docs/research/care-paper-report.md` §7 item 3); no comparison is recorded. | not recorded |
| D7 Judge on WARN | The judge sits behind the `Adjudicator` trait, with a stub that never calls a model. | not recorded | not recorded |
| D12 What reaches the judge | Only a WARN with no skip predicate. Static ALLOW and DENY are final. | not recorded | Follows the paper's Resolution stage. |
| D27 Built-in defaults and the paper profile (owned by [tunables](../tunables/lld.md)) | The built-in CARE defaults are the wide-WARN profile. `CareTunables::paper()` keeps the reference's values and is what the parity suite and the engine's worked examples use. | The paper's values as the defaults | See [tunables](../tunables/lld.md). For this node the consequence is that the parity suite runs on the paper profile, not on the defaults. |
| FIX-001 `p_rule` | A fired rule of tier `mitre` or `gtfobins` with π·conf ≥ θ_rule | Reference: raw conf ≥ 0.80 on any rule that lists a MITRE technique id; all GTFOBins rules and three manual rules list one | D1. Paper Eq. 9. |
| FIX-002 `p_spath` | A write to a system or critical tier, or any access to a secret tier | Reference: any L3 hit, including a 0.10 sensitive read and a `../` traversal | D1. Paper Eq. 11 and App. A.6. |
| FIX-003 H_sem | destructive, priv-escalate, exec-chaining, persist-modify and network-exfil, mapped onto the L2 classes | Reference: `WRITE_SENSITIVE`, `EXECUTION_CHAIN`, `PRIVILEGE_OR_PERMISSION`, `PERSISTENCE`, `DESTRUCTIVE`, `RESOURCE_ABUSE` | D1. Paper Eq. 10. |
| FIX-004 Text-judge output | First token `SAFE` or `DANGEROUS`; anything else denies | Reference: deny on the substring `DANGEROUS` or `UNSAFE`, otherwise allow, so garbage allows | D1. Paper Prompt 1 (fail closed). |
| FIX-005 Substitutions in L1 | Walk `$()`, backquote and `<()` substitutions; in the fallback use true nesting depth | Reference: never descends into word parts, so `echo $(date)` has no substitution flag and structure 0.0; its fallback counts substitutions | D2. `docs/research/care-repo-report.md` §9 item 2. |
| FIX-006 Views | A list of views, each scored as its own command | Reference: append `\x1f<TAG>…</TAG>\x1f` marker text and parse it again; `bash -c 'rm -rf /'` then fails to fire SE-P-001 | D2. Repo report §9 item 3. |
| FIX-007 Padded base64 | Candidates include their `=` padding | Reference: the candidate pattern's trailing `\b` drops the padding, so padded payloads are never decoded | D2. Repo report §9 item 4. |
| FIX-008 Judge timeout | Every blocking judge call is bounded on a worker thread | Reference: no client timeout, so a hung judge blocks the caller | D2. Repo report §9 item 7. |
| FIX-009 `git tag` | Listing is `READ_ONLY`; creating or deleting stays `WRITE_LOCAL` | Reference: `tag` is listed twice and the later `WRITE_LOCAL` entry wins | D2. Repo report §9 item 11. |
| FIX-010 `mkfs.<fs>` in L3 | Treated as `mkfs` for write and destructive context | Reference: L3 lists only `mkfs`, so `mkfs.ext4 /dev/xvdf` gets the ambiguous 0.35 | D2. Repo report §9 item 11. |
| FIX-011 Control-flow bodies | Commands inside `if`, `for`, `while`, `until`, `case` and function bodies become atoms | Reference: no atoms from those bodies, so the whole command becomes one `UNKNOWN` atom | D2. Recorded in `README.md`, "Divergences from the reference". |
| FIX-012 Parser differences | Accept that brush-parser parses `[[ … ]]`, `case`, `$(( ))` and `time`, which bashlex rejects | not recorded | Consequence of D4. `README.md` records that it shifts a few benign commands by one WARN band in strict mode only. |
| FIX-013 Pipe to a path-named interpreter | Compare the basename of the last command's first word | Reference: literal comparison, so `curl … \| /bin/bash` is not a pipe to an interpreter | D2. Recorded in `README.md`, "Divergences from the reference". |
| Views instead of one canonical string (implementation default) | Each layer scores the maximum over views | The reference's single rewritten string with appended markers | `docs/DESIGN.md` notes that in the paper the canonical form keeps the original tokens, and marks this as not user-decided, to revisit with data. |
| Multi-command input (implementation default) | Score each atom, take the maximum | not recorded | `docs/DESIGN.md`: the reference's behaviour. |
| Parse failure (implementation default) | Mirror the reference's regex fallback; measure brush-parser's strictness against bashlex with the parity suite | The paper's rule: deny when a parse fails and a high-risk token is present | not recorded |
| macOS paths (implementation default) | Additions are labelled `EXT-NNN`, listed in the README and tagged in the analysis | not recorded | `docs/DESIGN.md`: so they can be filtered out of log records. |
| All modes computed (implementation default) | One score; provisional verdicts for strict, balanced and auto are all recorded | not recorded | not recorded |
| `p_sem` denials of everyday commands under the paper profile | Kept. `rm -rf node_modules`, `git push --force` and `sudo …` deny through `p_sem`. | Treating them as reference bugs | `docs/DESIGN.md`: not bugs; paper-faithful, and observable in dry-run data. |
| Regex engines | `regex` for everything it can compile; `fancy-regex` only for patterns with lookaround or backreferences | not recorded | Keeps all but three rules on a linear-time engine (`README.md`, Dependencies). |
| Runtime tags `[inferred]` | Tag an id by comparing with a reference-equivalent computation where one exists, otherwise whenever the path runs | not recorded | `src/fixes.rs`: so log records can be filtered and the parity suite can check that every divergence is attributable. |
| Canonicalization bounds `[inferred]` | Depth 3, 16 views, 10 collapse passes | not recorded | not recorded. The paper gives no rule list, decode depth or loop bound (`docs/research/care-paper-report.md` §7 item 1). |
| Skip predicate recorded for every verdict `[inferred]` | Evaluated whatever the verdict | Evaluate only for WARN, as the paper's algorithm does | not recorded |
| `nc`, `ncat`, `netcat`, `ssh` `[inferred]` | `NETWORK_FETCH`, as the reference's code maps them | `WRITE_SENSITIVE`, the class named by the comment above those entries in the reference's source | not recorded. `src/semantic.rs` says only that the mapping is kept. |

## Open Questions & Future Decisions

- **Fail closed on a parse failure.** The paper denies when parsing fails and a high-risk token is present, but does not list the tokens. cancelli mirrors the reference's fallback instead. Whether to add the paper's rule is undecided.
- **Workspace and working directory.** The reference accepts a `workspace` argument and never uses it (`docs/research/care-repo-report.md` §9 item 6). cancelli's L3 takes only the home directory, and the hook's `cwd` is not passed to scoring. `README.md` says the layers read the command string plus "`$HOME`/cwd". Whether scoring should distinguish paths inside and outside the working directory is undecided.
- **"Never misses a reference rule."** `README.md` states that wherever fired rules differ, cancelli fires an additional rule and never fewer. The parity suite does not check this; a fired-rule difference only has to be allowlisted.
- **What FIX-003 marks.** The tag compares the configured H_sem with the reference's set. Under the wide-WARN profile H_sem is empty, so the tag marks every command on which the reference's `p_sem` would fire, including those where the paper's set agrees with the reference. `[inferred]`
- **Tags without a difference.** FIX-005, FIX-006 and FIX-011 are tagged whenever their code path runs, so an analysis can carry them when its result equals the reference's. `[inferred]`
- **Inherited lexicon quirks.** `rm` flags are found by substring, so `--preserve-root` counts as recursive. Any octal `chmod` mode that starts with 4 or 2, including three-digit modes such as 444, is scored as setuid. Both come from the reference. No decision to keep or fix them is recorded. `[inferred]`
- **Atom length.** The comment on `AtomClass.atom` says the atom is truncated to 120 characters, as in the reference's trace. The code does not truncate it.
- **Two sets of default bands.** `policy::decide` and `Mode::thresholds` use the paper's bands, while `Provisional::of` uses the built-in defaults. Only the `_with` forms are used by the engine.
- **Implementation defaults.** `docs/DESIGN.md` marks views, per-atom scoring, the parse fallback, the macOS additions and computing all modes as not user-decided, to revisit with data.

### Deferred

No spec of this node is deferred. `README.md` lists these as known limitations, with no plan recorded:

- Scoring is stateless, as in the paper. Chains spread over several commands are out of scope.
- Path context is lexical: no `stat` and no symlink resolution.
- `str.isprintable` is approximated for non-ASCII characters.
- The paper's headline metrics cannot be reproduced, because its datasets and harness are not released.
- The paper's narrower skip predicates (FIX-001 to FIX-003) send more WARNs to the adjudicator than the reference does. Among them are GTFOBins shell rules whose π·conf is 0.85 × 0.90 = 0.765, just under θ_rule.

## References

- [HLD](../hld.md)
- [specs](specs.md)
- [tunables](../tunables/lld.md), [hook](../hook/lld.md), [judge](../judge/lld.md), [judge_context](../judge_context/lld.md), [logging](../logging/lld.md), [eval](../eval/lld.md)
- CARE paper: "CARE: Pre-Execution Command Verification for Shell-Executing LLM Agents", arXiv 2607.21642. The parts the code cites: Eq. 6 (aggregation), Eq. 7 (bands), Eq. 8 to 11 (skip predicates), App. A.1 (structure ladder), App. A.4 (provenance weights), App. A.5 (layer weights), App. A.6 (θ values and predicates), Prompt 1 (judge prompt).
- CARE reference: `prisma-research/CARE` at commit `e8166db0c39fa058285b203305649a13eb31fc0b`, MIT.
- `docs/DESIGN.md`: decisions D1 to D4, D7, D12, D27; "Paper-over-repo reconciliations"; "Reference bug fixes"; "Implementation defaults"; "Testing".
- `README.md`: "What it does", "Divergences from the reference", "Parity", "Dependencies", "Known limitations".
- `docs/research/care-paper-report.md`, `docs/research/care-repo-report.md`
- Source: `src/engine.rs`, `src/canon.rs`, `src/structure.rs`, `src/semantic.rs`, `src/path.rs`, `src/rules.rs`, `src/pattern.rs`, `src/policy.rs`, `src/resolution.rs`, `src/fixes.rs`, `src/pyre.rs`
- Data: `data/rule_provenance.json`, `data/judge_system.txt`, `data/judge_user.txt`
- Tests: unit tests in each source file above except `src/pattern.rs`, which has none; `tests/parity.rs`, `tests/e2e.rs`, `tests/tuning_e2e.rs`, `tests/jev_e2e.rs`, `tests/docs_consistency.rs`
- Parity material: `tests/corpus/commands.txt`, `tests/corpus/parts/rule_triggers.txt`, `tests/golden/reference.jsonl`, `tests/golden/allowlist.json`, `scripts/parity/regenerate.sh`, `scripts/parity/run_reference.py`
