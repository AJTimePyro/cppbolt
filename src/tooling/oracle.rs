//! Verifies recorded corpus output with GCC and Clang using their system
//! headers. The sanitizer gate covers cppbolt's embedded headers separately.

use crate::corpus::{compare_output, cpp_files, input_path, run_with_input, test_name};
use crate::fixture_jobs;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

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

    static NEXT_RUN: AtomicUsize = AtomicUsize::new(0);
    let work = std::env::temp_dir().join(format!(
        "cppbolt-oracle-{}-{}",
        std::process::id(),
        NEXT_RUN.fetch_add(1, Ordering::Relaxed)
    ));
    if fs::create_dir(&work).is_err() {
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
            let jobs: Vec<_> = tests.iter().enumerate().collect();
            let results = fixture_jobs::run(&jobs, |(index, cpp)| {
                let name = test_name(&directory, cpp).unwrap_or_default();
                let binary = work.join(index.to_string());
                let result = run_one(compiler, &binary, feature, &name, cpp);
                (name, result)
            });
            for (name, result) in results {
                match result {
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
    matches!(
        (feature, name),
        // Includes the internal detail/containers/hash_table.h, which only the
        // cppbolt include tree provides.
        ("stdlib", "unordered_map/hash_table_smoke")
        // Same internal table header, plus C++ exceptions.
        | ("stdlib", "unordered_map/unordered_map_rehash_exception")
        | ("stdlib", "unordered_map/unordered_map_multi_rehash_exception")
        // Exercises the internal detail/utility/optional.h, which only the
        // cppbolt include tree provides.
        | ("stdlib", "utility/internal_optional")
        | ("stdlib", "utility/internal_optional_move")
        // Exercises cppbolt-internal libc++-style iterator traits.
        | ("stdlib", "iterator/iterator_traits_aliases")
        // Exercises cppbolt's internal compatibility macro, which the native
        // standard libraries do not define.
        | ("cxx17", "library/type_traits/conditional_noexcept_macro")
        // The repository headers implement the C++17 conditional swap and
        // move-assignment specifications. libstdc++ and libc++ keep an
        // unconditional noexcept on swap for non-propagating allocators, so
        // their observed values cannot be the oracle.
        | ("cxx17", "library/allocators/noexcept_allocator_traits")
        // Uses cppbolt-internal libc++-style traits (__is_allocator_v,
        // __has_input_iterator_category) and accepts a non-copyable comparator
        // in the heap algorithms; the native standard libraries support neither.
        | ("cxx17", "library/algorithms/iterator_traits_sfinae")
        // libstdc++ does not support fancy pointers in deque internals and
        // lacks the C++17 priority_queue(InputIt, InputIt, Allocator) guide;
        // cppbolt compiles and runs all three.
        | ("cxx17", "library/deque/deque_fancy_ptr")
        | ("cxx17", "library/deque/deque_fancy_ptr_min")
        | ("cxx17", "library/queue/queue_fancy_ptr")
        | ("cxx17", "library/queue/priority_queue_alloc_ctad")
        // The native standard libraries do not portably compile an
        // unordered_map with a fancy-pointer allocator (libstdc++ accepts it
        // with g++ but rejects it with clang++).
        | ("cxx17", "library/unordered_map/unordered_map_fancy_pointer")
        // Fixtures that pin cppbolt-specific semantics the native libraries
        // do not share: ios_base::hexfloat/clear spellings, the libc++
        // bitset __const_reference name, the char ctype do_is override
        // libstdc++ rejects, facets that are never destroyed, narrow
        // widening into char16_t streams, <string> end-including
        // <stdexcept>, canonical exception payloads whose what() spells
        // "std::exception", and typename-less dependent typedefs.
        | ("stdlib", "iostream/hexfloat_format")
        | ("stdlib", "iostream/stream_move")
        | ("stdlib", "bitset/proxy_positive_controls")
        | ("stdlib", "iostream/ctype_do_is_override")
        | ("stdlib", "iostream/facet_lifetime")
        | ("stdlib", "iostream/wide_from_narrow")
        | ("stdlib", "string/string_throws_no_stdexcept")
        | ("cxx17", "allocation/canonical_exception_what")
        | ("cxx17", "templates/dependent_expressions/qualified_dependent_typedef")
        // Pins the C++17 const bitset subscript returning the proxy rather
        // than bool; libstdc++ rejects the assertion.
        | ("stdlib", "bitset/bitset_api")
        // Upstream libc++ tests ported to C++17: libc++ hash is the XOR of
        // words (equal to N for these cases) and its C++17 const subscript
        // returns a live proxy; libstdc++ hashes differently and snapshots.
        | ("stdlib", "bitset/upstream/bitset.hash/bitset.pass")
        | ("stdlib", "bitset/upstream/bitset.members/index_const.pass")
        // cppbolt spells locale::money as an alias of monetary; neither
        // libstdc++ nor libc++ (llvmorg-23.1.5) provides that member.
        | ("stdlib", "iostream/locale_named")
        // libc++ locale::combine takes the facet from the other locale;
        // libstdc++ keeps this locale's facet, so its widening differs.
        | ("stdlib", "iostream/user_facet")
        // libstdc++ <execution> needs -ltbb at link time.
        | ("stdlib", "numeric/numeric_basic")
        // Pin iterator == const_iterator; the native libraries keep them
        // distinct types.
        | ("stdlib", "unordered_set/unordered_multiset_basic")
        | ("stdlib", "unordered_set/unordered_set_basic")
        // libstdc++ headers fail to compile this fixture natively.
        | ("stdlib", "unordered_set/unordered_set_node_handle")
        // clang++ fails inside libstdc++ <functional> on this fixture;
        // g++ accepts it.
        | ("stdlib", "unordered_set/unordered_set_fancy_pmr")
        // Pins leniency for a dependent template name used without the
        // template keyword; native compilers reject it.
        | ("cxx17", "classes/template_defect_regressions")
        // Uses the cppbolt-internal compat/compiler/compiler.h header.
        | ("cxx17", "exceptions/throw_helpers")
    )
}

/// Retry cap for a native compile that timed out at the first-attempt cap.
/// `CPPBOLT_ORACLE_TIMEOUT` overrides it, mirroring `CPPBOLT_COMPILE_TIMEOUT`.
fn oracle_retry_timeout() -> String {
    std::env::var("CPPBOLT_ORACLE_TIMEOUT").unwrap_or_else(|_| "60s".to_string())
}

fn compile_native(
    compiler: &str,
    binary: &Path,
    cpp: &Path,
    cap: &str,
) -> std::io::Result<std::process::Output> {
    Command::new("timeout")
        .arg(cap)
        .arg(compiler)
        .arg("-std=c++17")
        .arg("-O0")
        .arg(cpp)
        .arg("-o")
        .arg(binary)
        .output()
}

fn run_one(compiler: &str, binary: &Path, feature: &str, name: &str, cpp: &Path) -> OracleResult {
    if oracle_skips(feature, name) {
        return OracleResult::Skipped;
    }

    let mut cap = "10s".to_string();
    let mut compiled = match compile_native(compiler, binary, cpp, &cap) {
        Ok(compiled) => compiled,
        Err(error) => return OracleResult::Failed(format!("cannot run {compiler}: {error}")),
    };
    if compiled.status.code() == Some(124) {
        cap = oracle_retry_timeout();
        compiled = match compile_native(compiler, binary, cpp, &cap) {
            Ok(compiled) => compiled,
            Err(error) => return OracleResult::Failed(format!("cannot run {compiler}: {error}")),
        };
    }
    if !compiled.status.success() {
        return OracleResult::Failed(if compiled.status.code() == Some(124) {
            format!("compilation timed out after {cap}")
        } else {
            "compilation error".to_string()
        });
    }

    let output = match run_with_input(binary, input_path(feature, name).as_deref()) {
        Ok(output) => output,
        Err(error) => return OracleResult::Failed(format!("cannot run binary: {error}")),
    };
    let _ = fs::remove_file(binary);

    if feature == "runtime_trap" {
        // Checked before the timeout codes: a native trap fixture may hang
        // or be killed (e.g. memory exhaustion) instead of exiting cleanly.
        // Native compilers may legitimately not trap where the WebAssembly
        // runtime does, so a clean exit is a skip rather than a failure.
        return if output.status.success() {
            OracleResult::Skipped
        } else {
            OracleResult::Passed
        };
    }
    if matches!(output.status.code(), Some(124..=127 | 137)) {
        return OracleResult::Failed(format!("runtime failed or timed out: {}", output.status));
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
