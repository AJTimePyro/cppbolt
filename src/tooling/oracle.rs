//! The native oracle gate: replays every positive test through the real
//! compilers and checks that their output matches the recorded expectation.
//!
//! The recorded `.expected` files are the reference of the corpus.  Without
//! this gate a wrong expectation would hide a behavior change, so the gate
//! runs both in the corpus runner and as a cargo test.

use crate::corpus::{compare_output, cpp_files, input_path, run_with_input, test_name};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The compilers the gate replays the corpus through.
pub const COMPILERS: &[&str] = &["g++", "clang++"];

/// The outcome of the oracle gate.
#[derive(Debug, Default)]
pub struct OracleReport {
    /// The compilers that ran the corpus.
    pub compilers: Vec<String>,
    /// The tests whose output matched the expectation.
    pub matched: usize,
    /// The tests whose output did not match the expectation.
    pub mismatched: usize,
    /// The tests that were skipped.
    pub skipped: usize,
    /// One entry per test that did not match.
    pub failures: Vec<String>,
}

/// The outcome of one test.
enum OracleResult {
    Passed,
    Skipped,
    Failed(String),
}

/// Replays the positive tests of the given groups through the real compilers.
pub fn run_oracle(groups: &[&str]) -> OracleReport {
    let mut report = OracleReport::default();
    for compiler in COMPILERS {
        if !tool_available(compiler) {
            continue;
        }
        report.compilers.push((*compiler).to_string());
    }
    if report.compilers.is_empty() {
        return report;
    }

    let work = std::env::temp_dir().join(format!("cppbolt-oracle-{}", std::process::id()));
    if fs::create_dir_all(&work).is_err() {
        report.mismatched += 1;
        report.failures.push(format!(
            "cannot create the work directory {}",
            work.display()
        ));
        return report;
    }

    for compiler in &report.compilers {
        for feature in groups {
            let directory = Path::new("tests").join(feature);
            let tests = match cpp_files(&directory) {
                Ok(tests) => tests,
                Err(error) => {
                    report.mismatched += 1;
                    report
                        .failures
                        .push(format!("cannot list {}: {error}", directory.display()));
                    continue;
                }
            };
            for cpp in tests {
                let name = test_name(&directory, &cpp).unwrap_or_default();
                match run_one(compiler, &work, feature, &name, &cpp) {
                    OracleResult::Passed => report.matched += 1,
                    OracleResult::Skipped => report.skipped += 1,
                    OracleResult::Failed(message) => {
                        report.mismatched += 1;
                        report
                            .failures
                            .push(format!("{compiler} {feature}/{name}: {message}"));
                    }
                }
            }
        }
    }

    let _ = fs::remove_dir_all(&work);
    report
}

/// True when a fixture exercises behavior the native standard library does
/// not provide, so its output cannot be an oracle.
fn oracle_skips(feature: &str, name: &str) -> bool {
    // Includes the internal detail/containers/hash_table.h, which only the
    // cppbolt include tree provides.
    if feature == "stdlib" && name == "unordered_map/hash_table_smoke" {
        return true;
    }
    // Same internal table header, plus C++ exceptions.
    if feature == "stdlib"
        && (name == "unordered_map/unordered_map_rehash_exception"
            || name == "unordered_map/unordered_map_multi_rehash_exception")
    {
        return true;
    }
    // Exercises the internal detail/utility/optional.h, which only the
    // cppbolt include tree provides.
    if feature == "stdlib"
        && (name == "utility/internal_optional" || name == "utility/internal_optional_move")
    {
        return true;
    }
    // Exercises cppbolt-internal libc++-style iterator traits.
    if feature == "stdlib" && name == "iterator/iterator_traits_aliases" {
        return true;
    }
    if feature != "cxx17" {
        return false;
    }
    match name {
        // Exercises cppbolt's internal compatibility macro, which the native
        // standard libraries do not define.
        "library/type_traits/conditional_noexcept_macro" => true,
        // The repository headers implement the C++17 conditional swap and
        // move-assignment specifications. libstdc++ and libc++ keep an
        // unconditional noexcept on swap for non-propagating allocators, so
        // their observed values cannot be the oracle.
        "library/allocators/noexcept_allocator_traits" => true,
        // Uses cppbolt-internal libc++-style traits (__is_allocator_v,
        // __has_input_iterator_category) and accepts a non-copyable comparator
        // in the heap algorithms; the native standard libraries support neither.
        "library/algorithms/iterator_traits_sfinae" => true,
        // libstdc++ does not support fancy pointers in deque internals and
        // lacks the C++17 priority_queue(InputIt, InputIt, Allocator) guide;
        // cppbolt compiles and runs all three.
        "library/deque/deque_fancy_ptr"
        | "library/deque/deque_fancy_ptr_min"
        | "library/queue/queue_fancy_ptr"
        | "library/queue/priority_queue_alloc_ctad" => true,
        // The native standard libraries do not portably compile an
        // unordered_map with a fancy-pointer allocator (libstdc++ accepts it
        // with g++ but rejects it with clang++).
        "library/unordered_map/unordered_map_fancy_pointer" => true,
        _ => false,
    }
}

/// Replays one test through one compiler.
fn run_one(compiler: &str, work: &Path, feature: &str, name: &str, cpp: &Path) -> OracleResult {
    if oracle_skips(feature, name) {
        return OracleResult::Skipped;
    }

    let sanitized = name.replace('/', "_");
    let binary: PathBuf = work.join(format!("{compiler}_{feature}_{sanitized}"));
    let compiled = Command::new("timeout")
        .arg("10s")
        .arg(compiler)
        .arg("-std=c++17")
        .arg("-O0")
        .arg(cpp)
        .arg("-o")
        .arg(&binary)
        .output();
    let compiled = match compiled {
        Ok(compiled) => compiled,
        Err(error) => return OracleResult::Failed(format!("cannot run {compiler}: {error}")),
    };
    if !compiled.status.success() {
        return OracleResult::Failed("compilation error or timeout".to_string());
    }

    let output = match run_with_input(&binary, input_path(feature, name).as_deref()) {
        Ok(output) => output,
        Err(error) => return OracleResult::Failed(format!("cannot run binary: {error}")),
    };
    let _ = fs::remove_file(&binary);

    if feature == "runtime_trap" {
        // Native compilers may legitimately not trap where the WebAssembly
        // runtime does, so a clean exit is a skip rather than a failure.
        return if output.status.success() {
            OracleResult::Skipped
        } else {
            OracleResult::Passed
        };
    }

    if feature == "stdlib" && name == "memory/unique_ptr_self_reset" {
        // In standard C++, p.reset(p.get()) is undefined behavior (precondition violation),
        // but cppbolt's stdlib guards against self-reset.
        return OracleResult::Skipped;
    }

    match compare_output(&output, feature, name) {
        Ok(()) => OracleResult::Passed,
        Err(message) => OracleResult::Failed(message),
    }
}

/// Returns true when a compiler is installed.
fn tool_available(compiler: &str) -> bool {
    Command::new(compiler)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}
