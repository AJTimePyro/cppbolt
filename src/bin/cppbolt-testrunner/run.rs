//! Running the corpus tests and comparing their output.

use super::*;
use cppbolt::corpus::{compare_output, cpp_files, input_path, run_with_input, test_name};
use std::process::Command;

fn ensure_feature_dir(paths: &Paths, feature: &str) -> Result<(), String> {
    fs::create_dir_all(paths.work.join(feature)).map_err(|error| error.to_string())
}

pub(super) struct FixtureRun<T> {
    pub on_disk: usize,
    pub results: Vec<(String, T)>,
}

/// Counts discovered fixtures and returns named results in corpus order.
pub(super) fn run_fixtures<T: Send>(
    feature: &str,
    check: impl Fn(&str, &Path) -> T + Sync,
) -> Result<FixtureRun<T>, String> {
    let directory = Path::new("tests").join(feature);
    let tests = cpp_files(&directory)
        .map_err(|error| format!("cannot list {}: {error}", directory.display()))?;
    let on_disk = tests.len();
    let results = cppbolt::fixture_jobs::run(&tests, |cpp| {
        let name = test_name(&directory, cpp).unwrap_or_default();
        let result = check(&name, cpp);
        (name, result)
    });
    Ok(FixtureRun { on_disk, results })
}

pub(super) fn run_command(
    label: &str,
    program: &Path,
    extra: &[&str],
    test: &str,
    cpp: &Path,
    out: &Path,
) -> Result<std::process::Output, String> {
    if let Some(parent) = out.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut command = Command::new("timeout");
    command.arg(super::compile_timeout_for(test)).arg(program);
    for arg in extra {
        command.arg(arg);
    }
    command
        .arg(cpp)
        .arg("-o")
        .arg(out)
        .output()
        .map_err(|error| format!("cannot run {label}: {error}"))
}

/// The outcome of checking one positive fixture.
pub(super) struct PositiveCheck {
    /// The corpus verdict.
    pub verdict: Result<(), String>,
    /// Golden hashes of the wasm and its stdout when they were requested.
    pub hashes: Result<Option<golden::Hashes>, String>,
}

pub(super) fn check_positive(
    paths: &Paths,
    feature: &str,
    name: &str,
    cpp: &Path,
    hash: bool,
) -> PositiveCheck {
    if let Err(error) = ensure_feature_dir(paths, feature) {
        return PositiveCheck {
            verdict: Err(error),
            hashes: Ok(None),
        };
    }

    if paths.compiler == Path::new("ref") {
        return PositiveCheck {
            verdict: check_native(paths, feature, name, cpp),
            hashes: Ok(None),
        };
    }

    let execution = match execute(paths, feature, name, cpp, hash) {
        Ok(Some(execution)) => execution,
        Ok(None) => {
            return PositiveCheck {
                verdict: Err("compilation error".to_string()),
                hashes: Ok(None),
            };
        }
        Err(error) => {
            return PositiveCheck {
                verdict: Err(error.clone()),
                hashes: if hash { Err(error) } else { Ok(None) },
            };
        }
    };
    let verdict = if feature == "runtime_trap" {
        let trapped = !execution.output.status.success()
            || String::from_utf8_lossy(&execution.output.stderr).contains("WASM_TRAP:");
        if trapped {
            Ok(())
        } else {
            Err("expected wasm trap".to_string())
        }
    } else {
        compare_output(&execution.output, feature, name)
    };
    PositiveCheck {
        verdict,
        hashes: execution.hashes,
    }
}

/// Checks one positive fixture against the native compiler.
fn check_native(paths: &Paths, feature: &str, name: &str, cpp: &Path) -> Result<(), String> {
    let native = paths.output(feature, name, "native");
    let compiled = run_command(
        "g++",
        Path::new("g++"),
        &["-std=c++17", "-O0"],
        name,
        cpp,
        &native,
    )?;
    if !compiled.status.success() {
        return Err("compilation error or timeout".to_string());
    }
    let output = run_with_input(&native, input_path(feature, name).as_deref())
        .map_err(|error| format!("cannot run native binary: {error}"))?;
    if feature == "runtime_trap" {
        return if output.status.success() {
            Err("expected native trap".to_string())
        } else {
            Ok(())
        };
    }
    if feature == "stdlib" && name == "memory/unique_ptr_self_reset" {
        // p.reset(p.get()) is UB in standard C++17; cppbolt's stdlib guards it.
        // Ref mode runs against system headers, so exclude this cppbolt-specific
        // defensive-behavior case from native reference comparison.
        return Ok(());
    }
    compare_output(&output, feature, name)
}

/// A compiled and executed fixture.
pub(super) struct Execution {
    output: std::process::Output,
    pub hashes: Result<Option<golden::Hashes>, String>,
}

/// Compiles and runs one fixture; `None` when it does not compile.
pub(super) fn execute(
    paths: &Paths,
    feature: &str,
    name: &str,
    cpp: &Path,
    hash: bool,
) -> Result<Option<Execution>, String> {
    let wasm = paths.output(feature, name, "wasm");
    let compiled = run_command("compiler", &paths.compiler, &[], name, cpp, &wasm)?;
    check_command_status(&compiled, "compiler")?;
    if !compiled.status.success() {
        return Ok(None);
    }
    let output = run_wasm(&wasm, input_path(feature, name).as_deref())
        .map_err(|error| format!("cannot run node: {error}"))?;
    check_command_status(&output, "node")?;
    let hashes = if hash {
        golden::hash_output(&wasm, &output).map(Some)
    } else {
        Ok(None)
    };
    Ok(Some(Execution { output, hashes }))
}

fn check_command_status(output: &std::process::Output, label: &str) -> Result<(), String> {
    match output.status.code() {
        Some(124..=127 | 137) | None => {
            Err(format!("{label} failed or timed out: {}", output.status))
        }
        _ => Ok(()),
    }
}

pub(super) fn check_negative(
    paths: &Paths,
    feature: &str,
    name: &str,
    cpp: &Path,
) -> Result<(), String> {
    ensure_feature_dir(paths, feature)?;
    let wasm = paths.output(feature, name, "wasm");
    let compiled = run_command("compiler", &paths.compiler, &[], name, cpp, &wasm)?;

    check_command_status(&compiled, "compiler")?;
    if compiled.status.success() {
        return Err("diagnostic mismatch or accepted".to_string());
    }
    let expected_path = Path::new("tests")
        .join(feature)
        .join(format!("{name}.expected_err"));
    let expected = fs::read_to_string(&expected_path)
        .map_err(|error| format!("cannot read {}: {error}", expected_path.display()))?;
    let expected = expected.lines().next().unwrap_or_default();
    let actual = String::from_utf8_lossy(&compiled.stderr);
    let actual = actual.lines().next().unwrap_or_default();
    if actual == expected {
        Ok(())
    } else {
        Err(format!("diagnostic mismatch: {actual}"))
    }
}

pub(super) fn run_wasm(wasm: &Path, input: Option<&Path>) -> std::io::Result<std::process::Output> {
    let mut command = Command::new("timeout");
    command
        .arg("5s")
        .arg("node")
        .arg("-e")
        .arg(NODE_RUNNER)
        .arg(wasm);
    if let Some(input) = input {
        command.arg(input);
    }
    command.output()
}
