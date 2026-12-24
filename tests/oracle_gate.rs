//! The integration gate requires both GCC and Clang. The standalone oracle
//! command can run with either compiler.

use cppbolt::corpus::FEATURES;
use cppbolt::oracle;

#[test]
fn every_expected_file_matches_the_native_compilers() -> Result<(), Box<dyn std::error::Error>> {
    let report = oracle::run_oracle(FEATURES);
    if report.compilers.len() != oracle::COMPILERS.len() {
        return Err(format!(
            "oracle requires {}, found {:?}",
            oracle::COMPILERS.join(" and "),
            report.compilers
        )
        .into());
    }
    println!(
        "oracle: {} matched, {} mismatched, {} skipped across {} compiler(s)",
        report.matched,
        report.mismatched,
        report.skipped,
        report.compilers.len()
    );
    if !report.failures.is_empty() {
        return Err(format!(
            "the native compilers disagree with the recorded expectations:\n{}",
            report.failures.join("\n")
        )
        .into());
    }
    Ok(())
}
