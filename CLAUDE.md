# cancelli

## LID Mode: Full

cancelli follows Linked-Intent Development (LID). Intent flows one way: high-level design → low-level designs → EARS specs → tests → code. A change starts at the highest document it affects and is carried down; code is never the place a behaviour is first decided.

The intent documents are an [Open Knowledge Format](https://github.com/open-knowledge-format/open-knowledge-format) (OKF) v0.3 bundle rooted at `docs/intent/`.

| What you need | Where to look |
|---|---|
| Bundle listing | `docs/intent/index.md` |
| High-level design, node map, spec-ID prefixes | `docs/intent/hld.md` |
| Low-level design of a node | `docs/intent/<node>/lld.md` |
| EARS specs of a node | `docs/intent/<node>/specs.md` |
| Format check | `cargo test --test intent_bundle` |

`README.md` is the user manual (install, configuration reference, log schema, divergence tables). `docs/research/` holds source research. Neither is part of the bundle.

## Intent document format

### Frontmatter

Every `hld.md`, `lld.md` and `specs.md` starts with a YAML block:

```yaml
---
type: Low-Level Design            # or: High-Level Design, EARS Specification
title: Judge
description: One sentence saying what the document covers.
tags: [lid, lld, judge]
status: draft                     # draft | stable | deprecated
generated:
  by: claude-code/claude-fable-5-2
  at: 2026-12-03T12:40:00-05:00
x-lid-node: judge                 # lld.md and specs.md: the node's directory name
x-lid-prefix: JUDGE               # lld.md and specs.md: the node's spec-ID prefix
---
```

- `type` is exactly one of the three values above.
- `generated.by` names who wrote the current content: `human:<id>` for a person, `<producer>/<version>` for an agent. `generated.at` is an RFC 3339 date-time with an offset and moves only when the content's meaning changes.
- A document stays `status: draft` until a person has reviewed it. The reviewer sets `status: stable` and adds a `verified` entry dated at or after `generated.at`:

  ```yaml
  status: stable
  verified:
    - by: human:brad
      at: 2026-12-04T09:00:00-05:00
  ```

  When the content's meaning changes later, `generated.at` moves, and the document goes back to `draft` until it is reviewed again.
- Mappings are written in block style as above, never inline as `{ by: …, at: … }`. Parsers built on older libyaml reject an inline mapping whose values contain a colon, which timestamps and `human:<id>` actors do.
- Keys that OKF does not define are prefixed `x-lid-`.

### Reserved files

- `docs/intent/index.md` carries the bundle frontmatter (`okf_version: "0.3"`, `title`, `description`) and lists the HLD and every node directory.
- Each node directory has an `index.md` with no frontmatter, one `#` heading, and one bullet per document: `* [Title](lld.md) - description`, where the description is the document's own `description`.
- There is no `log.md`. Git history is the record of change.

### Links

Links between intent documents are ordinary Markdown links relative to the linking file (`[HLD](../hld.md)`, `[specs](specs.md)`). Files outside the bundle (source, tests, the README, research) are named as backticked repo-relative paths, not links.

### Body

- **HLD:** `# High-Level Design: cancelli`, then `## Problem`, `## Approach`, `## Target Users`, `## Goals`, `## Non-Goals`, `## Tenets`, `## System Design`, `## Key Design Decisions`, `## Success Metrics`, `## References`.
- **LLD:** `# <Title>`, then `## Context and Design Philosophy`, `## Behaviour`, `## Shape`, `## Decisions & Alternatives`, `## Open Questions & Future Decisions` (with `### Deferred`), `## References`. The decisions table has the columns `| Decision | Chosen | Alternatives Considered | Rationale |`. A decision that has a `D<n>` number keeps it at the start of the Decision cell.
- **Specs:** `# <Title> — specs`, a line linking the LLD, then `##` groups of spec lines.

Documents state current intent and are written to be read cold. They do not narrate how the design changed; a rejected alternative goes in the decisions table. Content reconstructed from code where no recorded decision exists is marked `[inferred]`.

### Spec lines

```
- [x] **JUDGE-014**: If the judge response names a model other than `expected_model`, then cancelli shall return `ask` and write an error record.
```

- One EARS sentence per line: ubiquitous (`cancelli shall …`), event (`When …, cancelli shall …`), state (`While …, cancelli shall …`), unwanted behaviour (`If …, then cancelli shall …`) or optional feature (`Where …, cancelli shall …`).
- The marker is `[x]` implemented and covered by a test, `[ ]` active gap (not implemented, or implemented without a covering test), or `[D]` deferred.
- IDs are `<PREFIX>-<NNN>`, numbered from 001 within a node, never reused. An obsolete spec is deleted, not marked.
- Code and tests that implement a spec carry `// @spec <ID>` on the behaviour's entry point. Code written before the bundle existed is not annotated yet.

### Other ID families

`FIX-NNN`, `EXT-NNN` and `JEV-DEV-NNN` are divergence registries, not spec IDs. They are defined in `src/fixes.rs` and `src/jev/mod.rs`, and `tests/docs_consistency.rs` keeps them in step with `README.md` and `docs/COMMIT_MSG.txt`. `SE-P-NNN` are rule-bank ids from `data/rule_provenance.json`.
