//! The intent documents under `docs/intent/` are an Open Knowledge Format
//! (OKF) v0.3 bundle holding the LID design tree; `CLAUDE.md` states the
//! format. These tests hold the bundle to it: frontmatter, reserved files,
//! layout, links and spec lines. The checker is also run over a sample bundle
//! and over one broken variant per rule, so a checker that stopped reporting
//! fails too.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use regex::Regex;
use serde_yaml::{Mapping, Value};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

const OKF_VERSION: &str = "0.3";

/// Frontmatter keys OKF v0.3 defines for a concept. Any other key must be an
/// `x-` extension.
const OKF_KEYS: [&str; 11] = [
    "type",
    "title",
    "description",
    "resource",
    "tags",
    "sources",
    "generated",
    "verified",
    "status",
    "stale_after",
    "superseded_by",
];

/// Id families that already mean something else in this repository
/// (FIX-NNN, EXT-NNN, JEV-DEV-NNN, SE-P-NNN).
const RESERVED_PREFIXES: [&str; 4] = ["FIX", "EXT", "JEV", "SE"];

const HLD_SECTIONS: [&str; 10] = [
    "Problem",
    "Approach",
    "Target Users",
    "Goals",
    "Non-Goals",
    "Tenets",
    "System Design",
    "Key Design Decisions",
    "Success Metrics",
    "References",
];

const LLD_SECTIONS: [&str; 6] = [
    "Context and Design Philosophy",
    "Behaviour",
    "Shape",
    "Decisions & Alternatives",
    "Open Questions & Future Decisions",
    "References",
];

const DECISIONS_HEADER: &str = "| Decision | Chosen | Alternatives Considered | Rationale |";

struct Doc {
    path: PathBuf,
    dir: PathBuf,
    name: String,
    /// Path relative to the bundle root.
    rel: String,
    /// `Ok(None)` when the file has no frontmatter block.
    front: Result<Option<Mapping>, String>,
    /// The frontmatter holds an inline `{ … }` mapping. Parsers built on older
    /// libyaml reject one whose values contain a colon, as timestamps and
    /// `human:<id>` actors do, so mappings are written in block style.
    inline_mapping: bool,
    body: String,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("read {}: {error}", dir.display()))
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        let hidden = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_none_or(|name| name.starts_with('.'));
        if hidden {
            continue;
        }
        if path.is_dir() {
            walk(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn read_doc(root: &Path, path: &Path) -> Doc {
    let text =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let (front, body) = match text.strip_prefix("---\n") {
        None => (Ok(None), text.clone()),
        Some(rest) => match rest.split_once("\n---\n") {
            None => (
                Err("frontmatter block is not closed by a `---` line".to_string()),
                String::new(),
            ),
            Some((yaml, body)) => {
                let front = match serde_yaml::from_str::<Value>(yaml) {
                    Ok(Value::Mapping(map)) => Ok(Some(map)),
                    Ok(_) => Err("frontmatter is not a YAML mapping".to_string()),
                    Err(error) => Err(format!("frontmatter does not parse: {error}")),
                };
                (front, body.to_string())
            }
        },
    };
    let inline =
        Regex::new(r"(?m)^\s*(?:-\s+)?(?:[\w-]+:\s*)?\[?\s*\{").expect("inline mapping pattern");
    let inline_mapping = text
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .is_some_and(|(yaml, _)| inline.is_match(yaml));
    Doc {
        path: path.to_path_buf(),
        dir: path.parent().expect("file has a directory").to_path_buf(),
        name: path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("utf-8 file name")
            .to_string(),
        rel: path
            .strip_prefix(root)
            .expect("file is under the bundle root")
            .to_string_lossy()
            .into_owned(),
        front,
        inline_mapping,
        body,
    }
}

/// The body's lines outside fenced code blocks.
fn unfenced(body: &str) -> Vec<&str> {
    let mut fenced = false;
    let mut lines = Vec::new();
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            lines.push(line);
        }
    }
    lines
}

fn text(map: &Mapping, key: &str) -> Option<String> {
    map.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// An RFC 3339 date-time with an explicit offset.
fn instant(value: Option<&Value>) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(value?.as_str()?, &Rfc3339).ok()
}

/// Resolves `.` and `..` without touching the filesystem.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

fn sections_in_order(lines: &[&str], sections: &[&str], notes: &mut Vec<String>) {
    let mut from = 0;
    for section in sections {
        let heading = format!("## {section}");
        match lines[from..]
            .iter()
            .position(|line| line.trim_end() == heading)
        {
            Some(offset) => from += offset + 1,
            None => notes.push(format!("section `{heading}` is missing or out of order")),
        }
    }
}

/// Checks one `hld.md`, `lld.md` or `specs.md`. Returns the spec-ID prefix the
/// document declares, when it declares a usable one.
fn check_concept(doc: &Doc, problems: &mut Vec<String>) -> Option<String> {
    let mut notes: Vec<String> = Vec::new();
    let mut prefix = None;
    match &doc.front {
        Err(error) => notes.push(error.clone()),
        Ok(None) => notes.push("no frontmatter block".to_string()),
        Ok(Some(map)) => {
            let expected = match doc.name.as_str() {
                "hld.md" => "High-Level Design",
                "lld.md" => "Low-Level Design",
                _ => "EARS Specification",
            };
            if text(map, "type").as_deref() != Some(expected) {
                notes.push(format!("type must be `{expected}`"));
            }
            for key in ["title", "description"] {
                match text(map, key) {
                    None => notes.push(format!("{key} is missing or empty")),
                    Some(value) if value.contains('\n') => {
                        notes.push(format!("{key} must be one line"));
                    }
                    Some(_) => {}
                }
            }
            let status = text(map, "status");
            if !matches!(status.as_deref(), Some("draft" | "stable" | "deprecated")) {
                notes.push("status must be draft, stable or deprecated".to_string());
            }
            let generated = map.get("generated");
            let author = generated
                .and_then(|value| value.get("by"))
                .and_then(Value::as_str);
            if author.is_none_or(|by| by.trim().is_empty()) {
                notes.push("generated.by is missing".to_string());
            }
            let generated_at = instant(generated.and_then(|value| value.get("at")));
            if generated_at.is_none() {
                notes.push("generated.at must be an RFC 3339 date-time with an offset".to_string());
            }
            let mut human_review = false;
            if let Some(verified) = map.get("verified") {
                let events: Vec<&Value> = match verified {
                    Value::Sequence(items) => items.iter().collect(),
                    single => vec![single],
                };
                for event in events {
                    let by = event.get("by").and_then(Value::as_str).unwrap_or_default();
                    let at = instant(event.get("at"));
                    if by.trim().is_empty() || at.is_none() {
                        notes.push(
                            "each verified event needs `by` and an RFC 3339 `at` with an offset"
                                .to_string(),
                        );
                    } else if by.starts_with("human:")
                        && generated_at
                            .is_some_and(|written| at.is_some_and(|seen| seen >= written))
                    {
                        human_review = true;
                    }
                }
            }
            if status.as_deref() == Some("stable") && !human_review {
                notes.push(
                    "status is stable without a `human:` verification at or after generated.at"
                        .to_string(),
                );
            }
            for key in map.keys() {
                match key.as_str() {
                    Some(name) if OKF_KEYS.contains(&name) || name.starts_with("x-") => {}
                    Some(name) => notes.push(format!(
                        "key `{name}` is not an OKF v0.3 key; extension keys start with `x-`"
                    )),
                    None => notes.push("frontmatter keys must be strings".to_string()),
                }
            }
            if let Some(tags) = map.get("tags") {
                let strings = tags
                    .as_sequence()
                    .is_some_and(|items| items.iter().all(Value::is_string));
                if !strings {
                    notes.push("tags must be a list of strings".to_string());
                }
            }
            if doc.name != "hld.md" {
                let node = doc
                    .dir
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default();
                if text(map, "x-lid-node").as_deref() != Some(node) {
                    notes.push(format!("x-lid-node must be `{node}`, the directory name"));
                }
                let shape = Regex::new(r"^[A-Z][A-Z0-9]*$").expect("prefix pattern");
                match text(map, "x-lid-prefix") {
                    None => notes.push("x-lid-prefix is missing".to_string()),
                    Some(value) if !shape.is_match(&value) => notes.push(format!(
                        "x-lid-prefix `{value}` must be uppercase letters and digits"
                    )),
                    Some(value) if RESERVED_PREFIXES.contains(&value.as_str()) => {
                        notes.push(format!(
                            "x-lid-prefix `{value}` is reserved for another id family"
                        ));
                    }
                    Some(value) => prefix = Some(value),
                }
            }
        }
    }

    let lines = unfenced(&doc.body);
    let title = lines
        .iter()
        .find(|line| line.starts_with('#'))
        .copied()
        .unwrap_or_default();
    match doc.name.as_str() {
        "hld.md" => {
            if !title.starts_with("# High-Level Design: ") {
                notes.push("the first heading must be `# High-Level Design: <name>`".to_string());
            }
            sections_in_order(&lines, &HLD_SECTIONS, &mut notes);
        }
        "lld.md" => {
            if !title.starts_with("# ") {
                notes.push("the first heading must be a `# ` title".to_string());
            }
            sections_in_order(&lines, &LLD_SECTIONS, &mut notes);
            if !lines.iter().any(|line| line.trim_end() == "### Deferred") {
                notes.push("section `### Deferred` is missing".to_string());
            }
            if !lines.iter().any(|line| line.trim() == DECISIONS_HEADER) {
                notes.push(format!(
                    "the decisions table header must be `{DECISIONS_HEADER}`"
                ));
            }
        }
        _ => {
            if !(title.starts_with("# ") && title.trim_end().ends_with(" — specs")) {
                notes.push("the first heading must be `# <Title> — specs`".to_string());
            }
        }
    }

    problems.extend(notes.into_iter().map(|note| format!("{}: {note}", doc.rel)));
    prefix
}

fn check_index(root: &Path, doc: &Doc, docs: &[Doc], problems: &mut Vec<String>) {
    let mut notes: Vec<String> = Vec::new();
    let at_root = doc.dir == root;
    match (&doc.front, at_root) {
        (Err(error), _) => notes.push(error.clone()),
        (Ok(None), true) => notes.push(format!(
            "the root index.md needs frontmatter with okf_version \"{OKF_VERSION}\""
        )),
        (Ok(Some(map)), true) => {
            if map.get("okf_version").and_then(Value::as_str) != Some(OKF_VERSION) {
                notes.push(format!("okf_version must be the string \"{OKF_VERSION}\""));
            }
            for key in ["title", "description"] {
                if text(map, key).is_none() {
                    notes.push(format!("{key} is missing or empty"));
                }
            }
        }
        (Ok(Some(_)), false) => {
            notes.push("an index.md below the root has no frontmatter".to_string());
        }
        (Ok(None), false) => {}
    }

    let lines = unfenced(&doc.body);
    let first = lines
        .iter()
        .find(|line| !line.trim().is_empty())
        .copied()
        .unwrap_or_default();
    if !first.starts_with("# ") {
        notes.push("the body must open with a `# ` heading".to_string());
    }

    let entry = Regex::new(r"^\* \[([^\]]+)\]\(([^)]+)\) - (.+)$").expect("entry pattern");
    let mut listed: BTreeSet<String> = BTreeSet::new();
    for line in &lines {
        if !(line.starts_with("* ") || line.starts_with("- ")) {
            continue;
        }
        let Some(found) = entry.captures(line) else {
            notes.push(format!(
                "entry is not `* [Title](path) - description`: {line}"
            ));
            continue;
        };
        let target = &found[2];
        listed.insert(target.trim_end_matches('/').to_string());
        let path = doc.dir.join(target);
        if target.ends_with('/') {
            if !path.join("index.md").is_file() {
                notes.push(format!("`{target}` is not a directory with an index.md"));
            }
        } else if let Some(concept) = docs.iter().find(|other| other.path == path) {
            let described = match &concept.front {
                Ok(Some(map)) => text(map, "description"),
                _ => None,
            };
            if described.as_deref() != Some(found[3].trim()) {
                notes.push(format!(
                    "the description of `{target}` differs from that document's own description"
                ));
            }
        }
    }
    for other in docs {
        if other.dir == doc.dir && other.name != "index.md" && !listed.contains(&other.name) {
            notes.push(format!("does not list `{}`", other.name));
        }
        if other.name == "index.md" && other.dir.parent() == Some(doc.dir.as_path()) {
            let child = other
                .dir
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            if !listed.contains(child) {
                notes.push(format!("does not list `{child}/`"));
            }
        }
    }

    problems.extend(notes.into_iter().map(|note| format!("{}: {note}", doc.rel)));
}

fn check_links(root: &Path, doc: &Doc, problems: &mut Vec<String>) {
    let link = Regex::new(r"\[[^\]]*\]\(([^)\s]+)[^)]*\)").expect("link pattern");
    let inline_code = Regex::new(r"`[^`]*`").expect("code pattern");
    for line in unfenced(&doc.body) {
        let prose = inline_code.replace_all(line, "");
        for found in link.captures_iter(&prose) {
            let target = &found[1];
            if target.starts_with('#') || target.contains("://") || target.starts_with("mailto:") {
                continue;
            }
            let file = target.split('#').next().unwrap_or(target);
            let resolved = normalize(&match file.strip_prefix('/') {
                Some(rooted) => root.join(rooted),
                None => doc.dir.join(file),
            });
            if !resolved.starts_with(root) {
                problems.push(format!(
                    "{}: link `{target}` leaves the bundle; name outside files as backticked paths",
                    doc.rel
                ));
            } else if !resolved.exists() {
                problems.push(format!("{}: link `{target}` points at nothing", doc.rel));
            }
        }
    }
}

fn check_spec_lines(
    doc: &Doc,
    prefix: Option<&str>,
    defined: &mut BTreeMap<String, String>,
    problems: &mut Vec<String>,
) {
    let candidate = Regex::new(r"^- (?:\[.\]|`\[.\]`) ").expect("candidate pattern");
    let spec = Regex::new(r"^- \[([ xD])\] \*\*([A-Z][A-Z0-9]*-\d{3})\*\*: (\S.*)$")
        .expect("spec pattern");
    let mut count = 0;
    for line in unfenced(&doc.body) {
        if !candidate.is_match(line) {
            continue;
        }
        let Some(found) = spec.captures(line) else {
            problems.push(format!("{}: malformed spec line: {line}", doc.rel));
            continue;
        };
        count += 1;
        let id = &found[2];
        let family = id.rsplit_once('-').map(|(family, _)| family);
        if prefix.is_some() && family != prefix {
            problems.push(format!(
                "{}: {id} does not use the node's prefix `{}`",
                doc.rel,
                prefix.unwrap_or_default()
            ));
        }
        if !found[3].contains(" shall ") {
            problems.push(format!(
                "{}: {id} is not an EARS sentence (no `shall`)",
                doc.rel
            ));
        }
        if let Some(first) = defined.insert(id.to_string(), doc.rel.clone()) {
            problems.push(format!(
                "{}: {id} is defined more than once (also in {first})",
                doc.rel
            ));
        }
    }
    if count == 0 {
        problems.push(format!("{}: no spec lines", doc.rel));
    }
}

/// Every problem found in the bundle at `root`, and every spec annotation in
/// the Rust files under `code_dirs` that names a spec the bundle lacks.
fn check_bundle(root: &Path, code_dirs: &[PathBuf]) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    let mut files = Vec::new();
    walk(root, &mut files);
    let docs: Vec<Doc> = files
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .map(|path| read_doc(root, path))
        .collect();

    for required in ["index.md", "hld.md"] {
        if !root.join(required).is_file() {
            problems.push(format!("{required}: the bundle root has no {required}"));
        }
    }

    let mut names_by_dir: BTreeMap<PathBuf, BTreeSet<String>> = BTreeMap::new();
    for doc in &docs {
        names_by_dir
            .entry(doc.dir.clone())
            .or_default()
            .insert(doc.name.clone());
    }
    for (dir, names) in &names_by_dir {
        let shown = dir.strip_prefix(root).unwrap_or(dir).display().to_string();
        if !names.contains("index.md") {
            problems.push(format!("{shown}/: no index.md"));
        }
        if names.contains("lld.md") != names.contains("specs.md") {
            problems.push(format!("{shown}/: lld.md and specs.md come as a pair"));
        }
    }

    // Per document: format, links, and the prefix each node declares.
    let mut prefix_by_doc: BTreeMap<String, String> = BTreeMap::new();
    for doc in &docs {
        match doc.name.as_str() {
            "index.md" => check_index(root, doc, &docs, &mut problems),
            "log.md" => problems.push(format!(
                "{}: log.md is not used; git history is the record",
                doc.rel
            )),
            "hld.md" | "lld.md" | "specs.md" => {
                if let Some(prefix) = check_concept(doc, &mut problems) {
                    prefix_by_doc.insert(doc.rel.clone(), prefix);
                }
            }
            _ => problems.push(format!(
                "{}: unexpected file; intent documents are hld.md, lld.md, specs.md and index.md",
                doc.rel
            )),
        }
        if doc.inline_mapping {
            problems.push(format!(
                "{}: frontmatter mappings are written in block style, not inline `{{ … }}`",
                doc.rel
            ));
        }
        check_links(root, doc, &mut problems);
    }

    // A node's two documents share one prefix, and no two nodes share one.
    let mut dirs_by_prefix: BTreeMap<String, BTreeSet<PathBuf>> = BTreeMap::new();
    for doc in &docs {
        if let Some(prefix) = prefix_by_doc.get(&doc.rel) {
            dirs_by_prefix
                .entry(prefix.clone())
                .or_default()
                .insert(doc.dir.clone());
        }
    }
    for (prefix, dirs) in &dirs_by_prefix {
        if dirs.len() > 1 {
            problems.push(format!(
                "prefix `{prefix}` is declared by more than one node"
            ));
        }
    }
    for dir in names_by_dir.keys() {
        let declared: BTreeSet<&String> = docs
            .iter()
            .filter(|doc| &doc.dir == dir)
            .filter_map(|doc| prefix_by_doc.get(&doc.rel))
            .collect();
        if declared.len() > 1 {
            problems.push(format!(
                "{}/: lld.md and specs.md declare different prefixes",
                dir.strip_prefix(root).unwrap_or(dir).display()
            ));
        }
    }

    // Spec lines, then every mention of a spec id.
    let mut defined: BTreeMap<String, String> = BTreeMap::new();
    for doc in docs.iter().filter(|doc| doc.name == "specs.md") {
        let prefix = prefix_by_doc.get(&doc.rel).map(String::as_str);
        check_spec_lines(doc, prefix, &mut defined, &mut problems);
    }
    let mention = Regex::new(r"\b([A-Z][A-Z0-9]*)-\d{3}\b").expect("mention pattern");
    for doc in &docs {
        for line in unfenced(&doc.body) {
            for found in mention.captures_iter(line) {
                if dirs_by_prefix.contains_key(&found[1]) && !defined.contains_key(&found[0]) {
                    problems.push(format!(
                        "{}: refers to {}, which no specs.md defines",
                        doc.rel, &found[0]
                    ));
                }
            }
        }
    }

    let id = r"[A-Z][A-Z0-9]*-\d{3}";
    let annotation =
        Regex::new(&format!(r"@spec\s+({id}(?:\s*,\s*{id})*)")).expect("annotation pattern");
    for dir in code_dirs {
        let mut sources = Vec::new();
        walk(dir, &mut sources);
        for path in sources
            .iter()
            .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        {
            let source = fs::read_to_string(path)
                .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
            for found in annotation.captures_iter(&source) {
                for spec in found[1].split(',').map(str::trim) {
                    if !defined.contains_key(spec) {
                        problems.push(format!(
                            "{}: annotated with {spec}, which no specs.md defines",
                            path.display()
                        ));
                    }
                }
            }
        }
    }

    problems
}

#[test]
fn the_intent_bundle_conforms() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let problems = check_bundle(
        &repo.join("docs/intent"),
        &[repo.join("src"), repo.join("tests")],
    );
    assert!(
        problems.is_empty(),
        "docs/intent does not follow the format in CLAUDE.md:\n{}",
        problems.join("\n")
    );
}

// --- the checker itself ----------------------------------------------------

fn sample_front(kind: &str, extra: &str) -> String {
    format!(
        "---\ntype: {kind}\ntitle: Sample\ndescription: A sample {kind}.\nstatus: draft\n\
         generated:\n  by: human:tester\n  at: 2026-01-01T00:00:00Z\n{extra}---\n\n"
    )
}

fn sample_sections(sections: &[&str]) -> String {
    let mut body = String::new();
    for section in sections {
        body.push_str(&format!("## {section}\n\nText.\n\n"));
        if *section == "Decisions & Alternatives" {
            body.push_str(&format!(
                "{DECISIONS_HEADER}\n|---|---|---|---|\n| One | Yes | No | Because |\n\n"
            ));
        }
        if *section == "Open Questions & Future Decisions" {
            body.push_str("### Deferred\n\nNone.\n\n");
        }
    }
    body
}

/// Writes a small conformant bundle at `root`.
fn write_sample(root: &Path) {
    let node = root.join("node");
    fs::create_dir_all(&node).expect("create sample bundle");
    let keys = "x-lid-node: node\nx-lid-prefix: NODE\n";
    let files = [
        (
            root.join("index.md"),
            "---\nokf_version: \"0.3\"\ntitle: Sample\ndescription: A sample bundle.\n---\n\n\
             # Sample\n\n* [Sample](hld.md) - A sample High-Level Design.\n\
             * [node](node/) - The only node.\n"
                .to_string(),
        ),
        (
            root.join("hld.md"),
            format!(
                "{}# High-Level Design: sample\n\n{}",
                sample_front("High-Level Design", ""),
                sample_sections(&HLD_SECTIONS)
            ),
        ),
        (
            node.join("index.md"),
            "# Node\n\n* [Sample](lld.md) - A sample Low-Level Design.\n\
             * [Sample](specs.md) - A sample EARS Specification.\n"
                .to_string(),
        ),
        (
            node.join("lld.md"),
            format!(
                "{}# Node\n\nSee [the HLD](../hld.md) and NODE-001.\n\n{}",
                sample_front("Low-Level Design", keys),
                sample_sections(&LLD_SECTIONS)
            ),
        ),
        (
            node.join("specs.md"),
            format!(
                "{}# Node — specs\n\nDesign: [lld.md](lld.md).\n\n## Group\n\n\
                 - [x] **NODE-001**: When asked, the sample shall answer.\n\
                 - [ ] **NODE-002**: The sample shall wait.\n\
                 - [D] **NODE-003**: Where a queue exists, the sample shall drain it.\n",
                sample_front("EARS Specification", keys)
            ),
        ),
    ];
    for (path, content) in files {
        fs::write(&path, content).expect("write sample file");
    }
}

/// Replaces `from` with `to` in a file, and fails if `from` is not there, so
/// a broken variant is never silently the unbroken sample.
fn edit(path: &Path, from: &str, to: &str) {
    let before = fs::read_to_string(path).expect("read sample file");
    assert!(
        before.contains(from),
        "{} has no `{from}` to replace",
        path.display()
    );
    fs::write(path, before.replacen(from, to, 1)).expect("write sample file");
}

fn append(path: &Path, more: &str) {
    let before = fs::read_to_string(path).expect("read sample file");
    fs::write(path, format!("{before}{more}")).expect("write sample file");
}

#[test]
fn a_conformant_sample_bundle_has_no_problems() {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = temp.path().join("intent");
    write_sample(&root);
    let problems = check_bundle(&root, &[]);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_document_reviewed_after_it_was_written_may_be_stable() {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = temp.path().join("intent");
    write_sample(&root);
    edit(
        &root.join("hld.md"),
        "status: draft\n",
        "status: stable\nverified:\n  - by: human:tester\n    at: 2026-01-02T09:30:00-05:00\n",
    );
    let problems = check_bundle(&root, &[]);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn each_broken_rule_is_reported() {
    type Break = fn(&Path);
    let cases: [(&str, Break, &str); 24] = [
        (
            "concept without a type",
            |root| edit(&root.join("node/lld.md"), "type: Low-Level Design\n", ""),
            "node/lld.md: type must be `Low-Level Design`",
        ),
        (
            "concept without frontmatter",
            |root| fs::write(root.join("hld.md"), "# High-Level Design: sample\n").expect("write"),
            "hld.md: no frontmatter block",
        ),
        (
            "frontmatter that is not YAML",
            |root| edit(&root.join("hld.md"), "title: Sample", "title: [unclosed"),
            "hld.md: frontmatter does not parse",
        ),
        (
            "timestamp without an offset",
            |root| edit(&root.join("hld.md"), "00:00:00Z", "00:00:00"),
            "hld.md: generated.at must be an RFC 3339 date-time with an offset",
        ),
        (
            "stable without a human review",
            |root| edit(&root.join("hld.md"), "status: draft", "status: stable"),
            "hld.md: status is stable without a `human:` verification",
        ),
        (
            "stable reviewed before the content was written",
            |root| {
                edit(
                    &root.join("hld.md"),
                    "status: draft\n",
                    "status: stable\nverified:\n  - by: human:tester\n    at: 2025-12-31T00:00:00Z\n",
                );
            },
            "hld.md: status is stable without a `human:` verification",
        ),
        (
            "key outside OKF without the x- prefix",
            |root| {
                edit(
                    &root.join("hld.md"),
                    "status: draft\n",
                    "status: draft\nowner: me\n",
                )
            },
            "hld.md: key `owner` is not an OKF v0.3 key",
        ),
        (
            "node key that is not the directory",
            |root| {
                edit(
                    &root.join("node/lld.md"),
                    "x-lid-node: node",
                    "x-lid-node: other",
                )
            },
            "node/lld.md: x-lid-node must be `node`",
        ),
        (
            "prefix of another id family",
            |root| {
                edit(
                    &root.join("node/lld.md"),
                    "x-lid-prefix: NODE",
                    "x-lid-prefix: FIX",
                )
            },
            "node/lld.md: x-lid-prefix `FIX` is reserved",
        ),
        (
            "missing section",
            |root| edit(&root.join("node/lld.md"), "## Shape\n", "## Layout\n"),
            "node/lld.md: section `## Shape` is missing or out of order",
        ),
        (
            "frontmatter in a node index",
            |root| {
                edit(
                    &root.join("node/index.md"),
                    "# Node",
                    "---\ntitle: Node\n---\n\n# Node",
                )
            },
            "node/index.md: an index.md below the root has no frontmatter",
        ),
        (
            "root index with another version",
            |root| edit(&root.join("index.md"), "\"0.3\"", "\"0.2\""),
            "index.md: okf_version must be the string \"0.3\"",
        ),
        (
            "index that omits a document",
            |root| {
                edit(
                    &root.join("node/index.md"),
                    "* [Sample](specs.md) - A sample EARS Specification.\n",
                    "",
                );
            },
            "node/index.md: does not list `specs.md`",
        ),
        (
            "index description that drifted",
            |root| {
                edit(
                    &root.join("node/index.md"),
                    "A sample Low-Level Design.",
                    "Something else.",
                )
            },
            "node/index.md: the description of `lld.md` differs",
        ),
        (
            "log.md present",
            |root| fs::write(root.join("node/log.md"), "# Log\n").expect("write"),
            "node/log.md: log.md is not used",
        ),
        (
            "link to a missing file",
            |root| append(&root.join("node/lld.md"), "\n[gone](missing.md)\n"),
            "node/lld.md: link `missing.md` points at nothing",
        ),
        (
            "link out of the bundle",
            |root| append(&root.join("node/lld.md"), "\n[readme](../../README.md)\n"),
            "node/lld.md: link `../../README.md` leaves the bundle",
        ),
        (
            "backticked status marker",
            |root| {
                append(
                    &root.join("node/specs.md"),
                    "- `[x]` **NODE-004**: The sample shall stop.\n",
                )
            },
            "node/specs.md: malformed spec line",
        ),
        (
            "spec id under another prefix",
            |root| {
                append(
                    &root.join("node/specs.md"),
                    "- [x] **OTHER-001**: The sample shall stop.\n",
                )
            },
            "node/specs.md: OTHER-001 does not use the node's prefix `NODE`",
        ),
        (
            "duplicate spec id",
            |root| edit(&root.join("node/specs.md"), "NODE-002", "NODE-001"),
            "node/specs.md: NODE-001 is defined more than once",
        ),
        (
            "spec that is not an EARS sentence",
            |root| {
                edit(
                    &root.join("node/specs.md"),
                    "The sample shall wait.",
                    "The sample waits.",
                )
            },
            "node/specs.md: NODE-002 is not an EARS sentence",
        ),
        (
            "mention of a spec that does not exist",
            |root| append(&root.join("node/lld.md"), "\nSee NODE-099.\n"),
            "node/lld.md: refers to NODE-099, which no specs.md defines",
        ),
        (
            "inline mapping in frontmatter",
            |root| {
                edit(
                    &root.join("hld.md"),
                    "generated:\n  by: human:tester\n  at: 2026-01-01T00:00:00Z\n",
                    "generated: { by: human:tester, at: 2026-01-01T00:00:00Z }\n",
                );
            },
            "hld.md: frontmatter mappings are written in block style",
        ),
        (
            "inline mapping inside a verified list",
            |root| {
                edit(
                    &root.join("hld.md"),
                    "status: draft\n",
                    "status: draft\nverified: [{ by: human:tester, at: 2026-01-02T00:00:00Z }]\n",
                );
            },
            "hld.md: frontmatter mappings are written in block style",
        ),
    ];
    for (name, break_it, expected) in cases {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path().join("intent");
        write_sample(&root);
        break_it(&root);
        let problems = check_bundle(&root, &[]);
        assert!(
            problems.iter().any(|problem| problem.contains(expected)),
            "{name}: expected a problem containing `{expected}`, got:\n{}",
            problems.join("\n")
        );
    }
}

#[test]
fn an_annotation_naming_an_unknown_spec_is_reported() {
    let temp = tempfile::tempdir().expect("temp dir");
    let root = temp.path().join("intent");
    let code = temp.path().join("code");
    write_sample(&root);
    fs::create_dir_all(&code).expect("create code dir");
    // The marker is assembled here so that this file never holds a literal
    // annotation, which the conformance test above would read as a real one.
    let marker = format!("{}spec", '@');
    fs::write(
        code.join("known.rs"),
        format!("// {marker} NODE-001, NODE-002\nfn answer() {{}}\n"),
    )
    .expect("write code");
    assert!(check_bundle(&root, std::slice::from_ref(&code)).is_empty());

    fs::write(
        code.join("unknown.rs"),
        format!("// {marker} NODE-001, NODE-777\nfn other() {{}}\n"),
    )
    .expect("write code");
    let problems = check_bundle(&root, &[code]);
    assert_eq!(problems.len(), 1, "{}", problems.join("\n"));
    assert!(
        problems[0].contains("annotated with NODE-777, which no specs.md defines"),
        "{}",
        problems[0]
    );
}
