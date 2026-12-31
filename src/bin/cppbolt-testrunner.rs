//! Corpus runner: compiles every test with the selected compiler, executes the
//! resulting module through the JavaScript host, and checks the expected output.

#![forbid(unsafe_code)]

#[path = "cppbolt-testrunner/checks.rs"]
mod checks;

#[path = "cppbolt-testrunner/golden.rs"]
mod golden;

#[path = "cppbolt-testrunner/oracle.rs"]
mod oracle;
#[path = "cppbolt-testrunner/run.rs"]
mod run;

use cppbolt::corpus::FEATURES;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Per-test compile timeout. `CPPBOLT_COMPILE_TIMEOUT` overrides it. The
/// unordered_map deduction-guide fixture has taken 25 to 36 seconds.
const DEFAULT_COMPILE_TIMEOUT: &str = "60s";

/// Raised compile-timeout caps for fixtures whose solo compile time
/// approaches the default cap under parallel group contention.
const COMPILE_TIMEOUT_OVERRIDES: &[(&str, &str)] = &[
    // numeric_basic compiles in ~44s solo; contention pushes it past 60s.
    ("numeric/numeric_basic", "180s"),
    // unordered_set cluster solo times (fast CLI, 2026-12-30): allocators
    // 31s, fancy_pmr 28s, basic 21s, multiset_basic 17s, node_handle 13s.
    // Under parallel group contention these approach or cross the 60s cap.
    ("unordered_set/unordered_set_allocators", "180s"),
    ("unordered_set/unordered_set_fancy_pmr", "180s"),
    ("unordered_set/unordered_set_basic", "180s"),
    ("unordered_set/unordered_multiset_basic", "180s"),
    ("unordered_set/unordered_set_node_handle", "180s"),
];

fn compile_timeout_for(test: &str) -> String {
    if let Ok(value) = std::env::var("CPPBOLT_COMPILE_TIMEOUT") {
        return value;
    }
    COMPILE_TIMEOUT_OVERRIDES
        .iter()
        .find(|(name, _)| *name == test)
        .map_or_else(
            || DEFAULT_COMPILE_TIMEOUT.to_string(),
            |(_, cap)| (*cap).to_string(),
        )
}

const NODE_RUNNER: &str = r#"
const fs=require("fs"), path=require("path");
const {createWasmHost}=require(path.resolve(".","web/host.cjs"));
const bytes=fs.readFileSync(process.argv[1]);
const input=process.argv[2]&&fs.existsSync(process.argv[2])?fs.readFileSync(process.argv[2],"utf8"):"";
const host=createWasmHost({stdin:input,onExit:code=>{writeOutput();process.exit(code)}});
function writeOutput(){ process.stdout.write(host.getStdout()); process.stderr.write(host.getStderr()); }
WebAssembly.instantiate(bytes,host.imports).then(({instance})=>{
let ret=0;
try { ret=instance.exports.main?instance.exports.main():instance.exports._start(); }
catch(e){ writeOutput(); console.error("WASM_TRAP: "+e.message); process.exit(134); }
writeOutput();
if(ret) process.exit(ret);
}).catch(e=>{ console.error("WASM_TRAP: "+e.message); process.exit(134); });
"#;

struct Report {
    feature: String,
    passed: usize,
    failed: usize,
    executed: usize,
    on_disk: usize,
    failures: Vec<String>,
    golden_results: Vec<(String, Result<golden::Hashes, String>)>,
    passed_names: Vec<String>,
    failed_names: Vec<String>,
}

struct Paths {
    compiler: PathBuf,
    work: PathBuf,
}

impl Paths {
    fn output(&self, feature: &str, test: &str, extension: &str) -> PathBuf {
        self.work.join(feature).join(format!("{test}.{extension}"))
    }
}

/// Runs the golden-manifest mode when the first argument selects it.
fn run_golden_mode(
    first: Option<&str>,
    args: &mut impl Iterator<Item = String>,
) -> Option<ExitCode> {
    if !matches!(first, Some("--golden") | Some("--check-golden")) {
        return None;
    }
    let mode = if first == Some("--golden") {
        golden::Mode::Write
    } else {
        golden::Mode::Check
    };
    let Some(manifest) = args.next() else {
        eprintln!("Usage: cppbolt-testrunner --golden|--check-golden <manifest> [compiler]");
        return Some(ExitCode::FAILURE);
    };
    let compiler = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/release/cppbolt-cli"));
    Some(golden::run(mode, Path::new(&manifest), compiler))
}

/// Builds `web/host.cjs` from `npm/src/host.ts` when the host is missing.
fn ensure_host_runtime() -> Result<(), String> {
    let host = Path::new("web/host.cjs");
    if host.exists() {
        return Ok(());
    }
    let status = std::process::Command::new("bash")
        .arg("tools/build_web_host.sh")
        .status()
        .map_err(|error| format!("cannot run tools/build_web_host.sh: {error}"))?;
    if status.success() && host.exists() {
        Ok(())
    } else {
        Err("web/host.cjs is missing; run `npm ci` and tools/build_web_host.sh".to_string())
    }
}

fn main() -> ExitCode {
    if checks::check_independent_manifest() > 0 {
        return ExitCode::FAILURE;
    }

    let mut args = std::env::args().skip(1);
    let first = args.next();
    if first.as_deref() == Some("--oracle") {
        return oracle::run_oracle(args.next().as_deref());
    }
    if let Err(error) = ensure_host_runtime() {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    if let Some(code) = run_golden_mode(first.as_deref(), &mut args) {
        return code;
    }
    let (compiler, filter, golden_manifest) = if first.as_deref() == Some("--corpus-check-golden") {
        let Some(manifest) = args.next() else {
            eprintln!("Usage: cppbolt-testrunner --corpus-check-golden <manifest> [compiler]");
            return ExitCode::FAILURE;
        };
        (args.next(), None, Some(manifest))
    } else {
        (first, args.next(), None)
    };
    let compiler = compiler
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/release/cppbolt-cli"));
    if golden_manifest.is_some() && (compiler == Path::new("ref") || args.next().is_some()) {
        eprintln!("Combined golden verification requires a cppbolt compiler and the full corpus");
        return ExitCode::FAILURE;
    }
    run_corpus(compiler, filter.as_deref(), golden_manifest.as_deref())
}

fn run_corpus(compiler: PathBuf, filter: Option<&str>, golden_manifest: Option<&str>) -> ExitCode {
    let work = std::env::temp_dir().join(format!("cppbolt-corpus-{}", std::process::id()));
    if let Err(error) = fs::create_dir_all(&work) {
        eprintln!("cannot create {}: {error}", work.display());
        return ExitCode::FAILURE;
    }
    let paths = Paths { compiler, work };

    let mut reports = run_groups(&paths, filter, golden_manifest.is_some());
    print_reports(&reports);
    let totals = Totals::of(&reports);

    let (expected_failures, unexpected_failures) = count_failures(&reports, totals.failed);
    if expected_failures > 0 {
        println!("Expected failures (not in tests/PASSING.txt): {expected_failures}.");
    }

    let manifest_failures = check_manifest(&reports, paths.compiler == Path::new("ref"));
    let duplicate_failures = checks::check_variant_tests();
    let golden_ok =
        golden_manifest.is_none_or(|manifest| check_golden_reports(manifest, &mut reports));
    let _ = fs::remove_dir_all(&paths.work);
    if golden_ok
        && manifest_failures == 0
        && duplicate_failures == 0
        && totals.executed == totals.on_disk
        && unexpected_failures == 0
    {
        ExitCode::SUCCESS
    } else {
        if unexpected_failures > 0 {
            eprintln!("{unexpected_failures} unexpected test failures");
        }
        if manifest_failures > 0 {
            eprintln!("{manifest_failures} PASSING manifest violations");
        }
        if duplicate_failures > 0 {
            eprintln!("{duplicate_failures} variant tests duplicate their main counterpart");
        }
        ExitCode::FAILURE
    }
}

fn check_golden_reports(manifest: &str, reports: &mut [Report]) -> bool {
    let mut complete = true;
    let mut entries = BTreeMap::new();
    for (name, result) in reports
        .iter_mut()
        .flat_map(|report| report.golden_results.drain(..))
    {
        match result {
            Ok(hashes) => {
                if entries.insert(name.clone(), hashes).is_some() {
                    eprintln!("[FAIL] duplicate golden entry: {name}");
                    complete = false;
                }
            }
            Err(error) => {
                eprintln!("[FAIL] golden {name}: {error}");
                complete = false;
            }
        }
    }
    golden::check_manifest(Path::new(manifest), &entries) == ExitCode::SUCCESS && complete
}

fn count_failures(reports: &[Report], failed: usize) -> (usize, usize) {
    let listed = listed_tests();
    let mut expected_failures = 0;
    for report in reports {
        for name in &report.failed_names {
            if !listed.contains(&(report.feature.clone(), name.clone())) {
                expected_failures += 1;
            }
        }
    }
    (expected_failures, failed.saturating_sub(expected_failures))
}

/// The totals of every group that was run.
struct Totals {
    on_disk: usize,
    executed: usize,
    passed: usize,
    failed: usize,
}

impl Totals {
    fn of(reports: &[Report]) -> Self {
        Self {
            on_disk: reports.iter().map(|report| report.on_disk).sum(),
            executed: reports.iter().map(|report| report.executed).sum(),
            passed: reports.iter().map(|report| report.passed).sum(),
            failed: reports.iter().map(|report| report.failed).sum(),
        }
    }
}

/// The feature groups selected by a filter.
fn selected_groups(filter: Option<&str>) -> Vec<&str> {
    match filter {
        Some("all") | None => FEATURES.to_vec(),
        Some("negative") => Vec::new(),
        Some(feature) => vec![feature],
    }
}

fn run_groups(paths: &Paths, filter: Option<&str>, hash: bool) -> Vec<Report> {
    let mut reports = Vec::new();
    let groups = selected_groups(filter);
    for feature in groups {
        reports.push(run_feature(paths, feature, false, hash));
    }
    let reference_mode = paths.compiler == Path::new("ref");
    if !reference_mode && matches!(filter, Some("all") | Some("negative") | None) {
        reports.push(run_feature(paths, "negative", true, false));
    }
    reports
}

/// Prints the per-group summaries and the overall accounting.
fn print_reports(reports: &[Report]) {
    for report in reports {
        println!("\nFeature Group: [{}]", report.feature);
        for failure in &report.failures {
            println!("  [FAIL] {failure}");
        }
        println!(
            "Summary for {}: on-disk {}, executed {}, passed {}, failed {}.",
            report.feature, report.on_disk, report.executed, report.passed, report.failed
        );
    }

    let totals = Totals::of(reports);
    println!(
        "\nOverall: on-disk {}, executed {}, passed {}, failed {}.",
        totals.on_disk, totals.executed, totals.passed, totals.failed
    );
}

fn run_feature(paths: &Paths, feature: &str, negative: bool, hash: bool) -> Report {
    let run::FixtureRun { on_disk, results } = match run::run_fixtures(feature, |name, cpp| {
        if negative {
            (run::check_negative(paths, feature, name, cpp), Ok(None))
        } else {
            let check = run::check_positive(paths, feature, name, cpp, hash);
            (check.verdict, check.hashes)
        }
    }) {
        Ok(run) => run,
        Err(error) => {
            return Report {
                feature: feature.to_string(),
                passed: 0,
                failed: 1,
                executed: 1,
                on_disk: 0,
                failures: vec![error],
                golden_results: Vec::new(),
                passed_names: Vec::new(),
                failed_names: Vec::new(),
            };
        }
    };
    let mut report = Report {
        feature: feature.to_string(),
        passed: 0,
        failed: 0,
        executed: 0,
        on_disk,
        failures: Vec::new(),
        golden_results: Vec::new(),
        passed_names: Vec::new(),
        failed_names: Vec::new(),
    };

    for (name, (result, hashes)) in results {
        report.executed += 1;
        if let Some(result) = hashes.transpose() {
            report
                .golden_results
                .push((format!("{feature}/{name}"), result));
        }
        match result {
            Ok(()) => {
                report.passed += 1;
                report.passed_names.push(name);
            }
            Err(message) => {
                report.failed += 1;
                report.failures.push(format!("{name} {message}"));
                report.failed_names.push(name);
            }
        }
    }
    report
}

struct Manifest {
    listed: BTreeSet<(String, String)>,
    malformed: Vec<String>,
}

/// Reads and parses `tests/PASSING.txt` once.
fn parse_manifest() -> Result<Manifest, String> {
    let text = fs::read_to_string("tests/PASSING.txt").map_err(|error| error.to_string())?;
    let mut listed = BTreeSet::new();
    let mut malformed = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((feature, name)) = line.split_once('/') else {
            malformed.push(line.to_string());
            continue;
        };
        listed.insert((feature.to_string(), name.to_string()));
    }
    Ok(Manifest { listed, malformed })
}

fn listed_tests() -> BTreeSet<(String, String)> {
    parse_manifest()
        .map(|manifest| manifest.listed)
        .unwrap_or_default()
}

fn check_manifest(reports: &[Report], reference_mode: bool) -> usize {
    let manifest = match parse_manifest() {
        Ok(manifest) => manifest,
        Err(error) => {
            eprintln!("cannot read tests/PASSING.txt: {error}");
            return 1;
        }
    };
    let ran_features: BTreeSet<&str> = reports
        .iter()
        .map(|report| report.feature.as_str())
        .collect();
    let passed: BTreeSet<(&str, &str)> = reports
        .iter()
        .flat_map(|report| {
            report
                .passed_names
                .iter()
                .map(|name| (report.feature.as_str(), name.as_str()))
        })
        .collect();

    let mut failures = 0;
    for line in &manifest.malformed {
        eprintln!("malformed PASSING entry: {line}");
        failures += 1;
    }

    // A test that passes but is absent from the manifest is invisible to the
    // baseline. Only inspect groups that this invocation actually ran.
    for (feature, name) in &manifest.listed {
        if !ran_features.contains(feature.as_str()) {
            continue;
        }
        if reference_mode && feature == "negative" {
            continue;
        }
        if !passed.contains(&(feature.as_str(), name.as_str())) {
            eprintln!("PASSING entry did not pass: {feature}/{name}");
            failures += 1;
        }
    }
    for (feature, name) in &passed {
        if !manifest
            .listed
            .contains(&(feature.to_string(), name.to_string()))
        {
            eprintln!("passing test missing from tests/PASSING.txt: {feature}/{name}");
            failures += 1;
        }
    }
    failures
}
