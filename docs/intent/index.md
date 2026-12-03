---
okf_version: "0.3"
title: cancelli intent
description: The LID design tree for cancelli, holding the high-level design and one directory per node with its low-level design and EARS specs.
---

# cancelli intent

* [cancelli high-level design](hld.md) - Why cancelli exists, how a tool call flows through CARE scoring and the judge to a logged decision, and which node owns each part.

# Nodes

* [care_scoring](care_scoring/) - The CARE static pipeline that scores a Bash command and resolves it to allow, deny or a WARN for the judge.
* [hook](hook/) - The Claude Code PreToolUse hook contract, routing, what is emitted, and the command surface.
* [logging](logging/) - The JSONL decision log, its files and its record schema.
* [judge](judge/) - The judge backends, their protocol and limits, and how answers become allow, ask or deny.
* [judge_context](judge_context/) - The state the judge is shown, built from the proposed action and the session transcript.
* [calibration](calibration/) - The optional per-axis calibration of a judge backend's answers.
* [tunables](tunables/) - The config file, the tunable values, their validation, defaults and fingerprint.
* [eval](eval/) - Replaying logged calls under another configuration.
