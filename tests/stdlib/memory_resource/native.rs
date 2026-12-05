use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub(super) fn run_embedded(
    src: &str,
    compiler: &str,
    extra_flags: &[&str],
) -> Result<String, String> {
    let stdlib = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("stdlib");
    let mut cmd = Command::new(compiler);
    cmd.args(["-nostdinc++", "-pthread", "-fvisibility=hidden", "-I"])
        .arg(stdlib)
        .args(extra_flags);
    run_native(src, cmd)
}

pub(super) fn run_native(src: &str, mut cmd: Command) -> Result<String, String> {
    let compiler = cmd.get_program().to_string_lossy().into_owned();
    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let src_path = std::env::temp_dir().join(format!("pmr_native_{id}_{c}.cpp"));
    let bin_path = std::env::temp_dir().join(format!("pmr_native_{id}_{c}.bin"));
    fs::write(&src_path, src).map_err(|e| e.to_string())?;

    cmd.arg("-std=c++17")
        .arg(&src_path)
        .arg("-o")
        .arg(&bin_path);
    let compile = cmd.output();
    let _ = fs::remove_file(&src_path);
    let compile = compile.map_err(|e| format!("{compiler}: {e}"))?;
    if !compile.status.success() {
        let _ = fs::remove_file(&bin_path);
        return Err(format!(
            "{compiler} compile failed: {}",
            String::from_utf8_lossy(&compile.stderr)
        ));
    }

    let run = Command::new(&bin_path).output();
    let _ = fs::remove_file(&bin_path);
    let run = run.map_err(|e| e.to_string())?;
    if !run.status.success() {
        return Err(format!(
            "{compiler} run failed ({}): {}",
            run.status,
            String::from_utf8_lossy(&run.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&run.stdout).into_owned())
}
