//! Oracle-recorded multi-dialect golden corpus runner (`crates/ahk/tests/oracle_corpus.rs`).
//!
//! Every snapshot under `crates/ahk/tests/oracle_corpus/cases/*.case` is
//! recorded directly from official AutoHotkey binaries by `scripts/record-oracle.py`.
//! Never hand-edit `=== ORACLE ... ===` blocks; re-run `python3 scripts/record-oracle.py`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use ahk::dialect::{self, Dialect};
use ahk_testkit::run_in;

#[derive(Debug)]
struct OracleExpectation {
    dialect: String,
    version: String,
    status: String,
    stdout: String,
}

#[derive(Debug)]
struct GoldenCase {
    id: String,
    category: String,
    sources: BTreeMap<String, String>,
    oracles: Vec<OracleExpectation>,
}

fn dialect_for(name: &str) -> &'static dyn Dialect {
    match name {
        "v1" => dialect::v1(),
        "h1" => dialect::h1(),
        "v2" => dialect::v2(),
        "v2.1" => dialect::v2_1(),
        "h2" => dialect::h2(),
        "ks" => dialect::ks(),
        "ks20" => dialect::ks_20(),
        other => panic!("unknown dialect in .case file: {other}"),
    }
}

fn parse_case(path: &Path) -> GoldenCase {
    let raw = fs::read_to_string(path).expect("read .case file").replace("\r\n", "\n");
    let mut sections: BTreeMap<String, String> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    let mut current_name: Option<String> = None;
    let mut current_lines: Vec<&str> = Vec::new();

    for line in raw.split('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with("===") && trimmed.ends_with("===") && trimmed.len() >= 6 {
            let inner = trimmed[3..trimmed.len() - 3].trim();
            if !inner.is_empty() && !inner.contains('=') {
                if let Some(prev) = current_name.take() {
                    sections.insert(prev, current_lines.join("\n").trim_matches('\n').to_string());
                }
                let name = inner.to_string();
                order.push(name.clone());
                current_name = Some(name);
                current_lines.clear();
                continue;
            }
        }
        current_lines.push(line);
    }
    if let Some(prev) = current_name.take() {
        sections.insert(prev, current_lines.join("\n").trim_matches('\n').to_string());
    }

    let mut id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("unknown")
        .to_string();
    let mut category = String::new();
    if let Some(meta) = sections.get("META") {
        for ln in meta.lines() {
            if let Some((k, v)) = ln.split_once(':') {
                match k.trim() {
                    "id" => id = v.trim().to_string(),
                    "category" => category = v.trim().to_string(),
                    _ => {}
                }
            }
        }
    }

    let mut sources = BTreeMap::new();
    if let Some(common) = sections.get("SOURCE") {
        sources.insert("*".to_string(), common.clone());
    }
    for (k, v) in &sections {
        if let Some(d) = k.strip_prefix("SOURCE ") {
            sources.insert(d.trim().to_string(), v.clone());
        }
    }

    let mut oracles = Vec::new();
    for sec in &order {
        if let Some(rest) = sec.strip_prefix("ORACLE ") {
            let (dialect, version) = if let Some((d, tail)) = rest.split_once('(') {
                (d.trim().to_string(), tail.trim_end_matches(')').trim().to_string())
            } else {
                (rest.trim().to_string(), String::new())
            };
            let body = sections.get(sec).map(String::as_str).unwrap_or("");
            let mut status = String::new();
            let mut stdout_lines = Vec::new();
            let mut in_stdout = false;
            for ln in body.split('\n') {
                if in_stdout {
                    stdout_lines.push(ln);
                } else if ln == "stdout:" {
                    in_stdout = true;
                } else if let Some((k, v)) = ln.split_once(':')
                    && k.trim() == "status"
                {
                    status = v.trim().to_string();
                }
            }
            oracles.push(OracleExpectation {
                dialect,
                version,
                status,
                stdout: stdout_lines.join("\n"),
            });
        }
    }

    GoldenCase {
        id,
        category,
        sources,
        oracles,
    }
}

#[test]
fn all_oracle_recorded_corpus_cases_match_rust_runtime() {
    let cases_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("oracle_corpus")
        .join("cases");
    let mut paths: Vec<PathBuf> = fs::read_dir(&cases_dir)
        .expect("oracle_corpus/cases dir exists")
        .filter_map(|e| e.ok().map(|ent| ent.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("case"))
        .collect();
    paths.sort();
    assert!(
        paths.len() >= 35,
        "expected >= 35 oracle corpus cases, found {}",
        paths.len()
    );

    let mut failures = Vec::new();
    let mut checked = 0usize;

    for path in &paths {
        let case = parse_case(path);
        assert!(
            !case.oracles.is_empty(),
            "case `{}` has no ORACLE snapshots; run python3 scripts/record-oracle.py",
            case.id
        );
        for oracle in &case.oracles {
            checked += 1;
            let src = case
                .sources
                .get(&oracle.dialect)
                .or_else(|| case.sources.get("*"))
                .unwrap_or_else(|| {
                    panic!(
                        "case `{}` missing source for dialect `{}`",
                        case.id, oracle.dialect
                    )
                });
            let d = dialect_for(&oracle.dialect);
            match oracle.status.as_str() {
                "OK" => match run_in(src, d) {
                    Ok((report, _)) if report.ok => {
                        let actual = report
                            .output
                            .concat()
                            .replace("\r\n", "\n")
                            .trim_end_matches('\n')
                            .to_string();
                        let expected = oracle.stdout.trim_end_matches('\n');
                        if actual != expected {
                            failures.push(format!(
                                "[{}] {} ({} official {}): stdout mismatch\n  expected: {:?}\n  actual  : {:?}",
                                case.category, case.id, oracle.dialect, oracle.version, expected, actual
                            ));
                        }
                    }
                    Ok((report, _)) => failures.push(format!(
                        "[{}] {} ({} official {}): expected OK ({:?}), got runtime error: {:?}",
                        case.category, case.id, oracle.dialect, oracle.version, oracle.stdout, report.error
                    )),
                    Err(load_err) => failures.push(format!(
                        "[{}] {} ({} official {}): expected OK ({:?}), got load error: {load_err}",
                        case.category, case.id, oracle.dialect, oracle.version, oracle.stdout
                    )),
                },
                "LOAD_ERR" => {
                    if let Ok((report, _)) = run_in(src, d)
                        && report.ok
                    {
                        failures.push(format!(
                            "[{}] {} ({} official {}): expected LOAD_ERR, but ran OK with {:?}",
                            case.category,
                            case.id,
                            oracle.dialect,
                            oracle.version,
                            report.output.concat()
                        ));
                    }
                }
                "RUNTIME_ERR" => match run_in(src, d) {
                    Ok((report, _)) if report.ok => failures.push(format!(
                        "[{}] {} ({} official {}): expected RUNTIME_ERR, but ran OK with {:?}",
                        case.category,
                        case.id,
                        oracle.dialect,
                        oracle.version,
                        report.output.concat()
                    )),
                    Ok(_) | Err(_) => {}
                },
                other => panic!(
                    "unexpected oracle status `{other}` in `{}` ({})",
                    case.id, oracle.dialect
                ),
            }
        }
    }

    assert!(
        failures.is_empty(),
        "Oracle corpus parity failures ({}/{} checks failed):\n\n{}",
        failures.len(),
        checked,
        failures.join("\n\n")
    );
    assert!(checked >= 90, "expected >= 90 dialect runs, checked {checked}");
}
