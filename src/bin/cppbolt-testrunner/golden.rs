//! Golden-output baseline for behavior-preserving refactors.
//!
//! `--golden <manifest>` writes `<feature>/<test> <wasm-sha256> <stdout-sha256>`
//! for every positive test that compiles. `--check-golden <manifest>` recomputes
//! the same values and reports added, removed, or changed entries.

use super::Paths;
use super::run::run_wasm;
use cppbolt::corpus::{FEATURES, cpp_files, input_path, test_name};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

pub(super) enum Mode {
    Write,
    Check,
}

pub(super) fn run(mode: Mode, manifest: &Path, compiler: PathBuf) -> ExitCode {
    let work = std::env::temp_dir().join(format!("cppbolt-golden-{}", std::process::id()));
    if let Err(error) = fs::create_dir_all(&work) {
        eprintln!("cannot create {}: {error}", work.display());
        return ExitCode::FAILURE;
    }
    let paths = Paths { compiler, work };

    let mut entries = BTreeMap::new();
    let mut skipped = 0usize;
    for feature in FEATURES {
        let directory = Path::new("tests").join(feature);
        if let Err(error) = fs::create_dir_all(paths.work.join(feature)) {
            eprintln!("cannot create work directory for {feature}: {error}");
            let _ = fs::remove_dir_all(&paths.work);
            return ExitCode::FAILURE;
        }
        let tests = match cpp_files(&directory) {
            Ok(tests) => tests,
            Err(error) => {
                eprintln!("cannot list {}: {error}", directory.display());
                let _ = fs::remove_dir_all(&paths.work);
                return ExitCode::FAILURE;
            }
        };
        for cpp in tests {
            let Some(name) = test_name(&directory, &cpp) else {
                continue;
            };
            match hash_one(&paths, feature, &name, &cpp) {
                Ok(Some(entry)) => {
                    entries.insert(format!("{feature}/{name}"), entry);
                }
                Ok(None) => skipped += 1,
                Err(error) => {
                    eprintln!("[FAIL] {feature}/{name}: {error}");
                    let _ = fs::remove_dir_all(&paths.work);
                    return ExitCode::FAILURE;
                }
            }
        }
    }
    let _ = fs::remove_dir_all(&paths.work);

    match mode {
        Mode::Write => write_manifest(manifest, &entries, skipped),
        Mode::Check => check_manifest(manifest, &entries),
    }
}

fn hash_one(
    paths: &Paths,
    feature: &str,
    name: &str,
    cpp: &Path,
) -> Result<Option<(String, String)>, String> {
    let wasm = paths.output(feature, name, "wasm");
    if let Some(parent) = wasm.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let compiled = Command::new("timeout")
        .arg(super::COMPILE_TIMEOUT)
        .arg(&paths.compiler)
        .arg(cpp)
        .arg("-o")
        .arg(&wasm)
        .output()
        .map_err(|error| format!("cannot run compiler: {error}"))?;
    if !compiled.status.success() {
        return Ok(None);
    }

    let output = run_wasm(&wasm, input_path(feature, name).as_deref())
        .map_err(|error| format!("cannot run node: {error}"))?;
    let bytes =
        fs::read(&wasm).map_err(|error| format!("cannot read {}: {error}", wasm.display()))?;
    let hash = |bytes: &[u8]| sha256_hex(bytes).map_err(|error| error.to_string());
    Ok(Some((hash(&bytes)?, hash(&output.stdout)?)))
}

fn write_manifest(
    manifest: &Path,
    entries: &BTreeMap<String, (String, String)>,
    skipped: usize,
) -> ExitCode {
    let mut text = String::new();
    for (name, (wasm, output)) in entries {
        text.push_str(name);
        text.push(' ');
        text.push_str(wasm);
        text.push(' ');
        text.push_str(output);
        text.push('\n');
    }
    if let Some(parent) = manifest.parent()
        && !parent.as_os_str().is_empty()
        && let Err(error) = fs::create_dir_all(parent)
    {
        eprintln!("cannot create {}: {error}", parent.display());
        return ExitCode::FAILURE;
    }
    if let Err(error) = fs::write(manifest, text) {
        eprintln!("cannot write {}: {error}", manifest.display());
        return ExitCode::FAILURE;
    }
    println!(
        "Golden baseline: {} entries written to {}, {} uncompilable tests skipped.",
        entries.len(),
        manifest.display(),
        skipped
    );
    ExitCode::SUCCESS
}

fn check_manifest(manifest: &Path, entries: &BTreeMap<String, (String, String)>) -> ExitCode {
    let text = match fs::read_to_string(manifest) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("cannot read {}: {error}", manifest.display());
            return ExitCode::FAILURE;
        }
    };
    let mut expected = BTreeMap::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        let Some(wasm) = parts.next() else {
            eprintln!("malformed golden entry: {line}");
            return ExitCode::FAILURE;
        };
        let Some(output) = parts.next() else {
            eprintln!("malformed golden entry: {line}");
            return ExitCode::FAILURE;
        };
        expected.insert(name.to_string(), (wasm.to_string(), output.to_string()));
    }

    let mut failures = 0usize;
    for (name, value) in &expected {
        match entries.get(name) {
            None => {
                eprintln!("[FAIL] golden test no longer compiles: {name}");
                failures += 1;
            }
            Some(actual) if actual != value => {
                eprintln!("[FAIL] golden hashes changed: {name}");
                failures += 1;
            }
            Some(_) => {}
        }
    }
    for name in entries.keys() {
        if !expected.contains_key(name) {
            eprintln!("[FAIL] golden test newly compiles: {name}");
            failures += 1;
        }
    }

    if failures == 0 {
        println!(
            "Golden baseline: all {} entries match {}.",
            entries.len(),
            manifest.display()
        );
        ExitCode::SUCCESS
    } else {
        eprintln!("{failures} golden entries differ");
        ExitCode::FAILURE
    }
}

pub(super) fn sha256_hex(data: &[u8]) -> io::Result<String> {
    let mut child = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| io::Error::other(format!("cannot run sha256sum: {error}")))?;
    let write = child
        .stdin
        .take()
        .ok_or_else(|| io::Error::other("sha256sum stdin was not piped"))
        .and_then(|mut stdin| stdin.write_all(data));
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "sha256sum exited with {}",
            output.status
        )));
    }
    write?;
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .map(str::to_owned)
        .ok_or_else(|| io::Error::other("sha256sum returned an invalid digest"))
}

#[cfg(test)]
mod tests {
    use super::sha256_hex;

    #[test]
    fn hashes_known_vectors() -> std::io::Result<()> {
        assert_eq!(
            sha256_hex(b"")?,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc")?,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        Ok(())
    }
}
