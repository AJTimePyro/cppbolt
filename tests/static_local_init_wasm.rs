use cppbolt::{IncludeProvider, ResolvedInclude, compile_with_provider};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone)]
struct RepoIncludes {
    stdlib: PathBuf,
}

impl IncludeProvider for RepoIncludes {
    fn read_include(&self, name: &str) -> Option<String> {
        fs::read_to_string(name).ok()
    }
    fn resolve_include(
        &self,
        name: &str,
        including_file: Option<&str>,
        quoted: bool,
    ) -> Option<ResolvedInclude> {
        let mut candidates = Vec::new();
        if quoted
            && let Some(including) = including_file
            && let Some(parent) = Path::new(including).parent()
            && !parent.as_os_str().is_empty()
        {
            candidates.push(parent.join(name));
        }
        candidates.push(self.stdlib.join(name));
        candidates.push(PathBuf::from(name));
        for cand in candidates {
            if let Some(content) = self.read_include(cand.to_string_lossy().as_ref()) {
                return Some(ResolvedInclude {
                    name: cand.to_string_lossy().to_string(),
                    content,
                });
            }
        }
        None
    }
}

static COUNTER: AtomicU64 = AtomicU64::new(0);
fn run(source: &str) -> Result<String, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let includes = RepoIncludes {
        stdlib: root.join("stdlib"),
    };
    let wasm = compile_with_provider(source, "<input>", 256, &includes)
        .map_err(|e| format!("Compilation error: {e}"))?;
    let id = std::process::id();
    let c = COUNTER.fetch_add(1, Ordering::Relaxed);
    let wasm_path = std::env::temp_dir().join(format!("sli_wasm_{id}_{c}.wasm"));
    fs::write(&wasm_path, wasm).map_err(|e| format!("Failed to write wasm: {e}"))?;
    let host_js = root.join("web/host.js");
    let script = format!(
        r#"
const fs = require("fs");
const {{ createWasmHost }} = require({:?});
const bytes = fs.readFileSync({:?});
const host = createWasmHost({{ stdin: "", onExit: (code) => {{ process.exit(code); }} }});
WebAssembly.instantiate(bytes, host.imports).then(({{ instance }}) => {{
    try {{ if (instance.exports.main) instance.exports.main(); }}
    catch (e) {{ console.error("WASM_TRAP: " + e.message); process.exit(134); }}
    process.stdout.write(host.getStdout());
}}).catch((e) => {{ console.error(e); process.exit(134); }});
"#,
        host_js.to_string_lossy(),
        wasm_path.to_string_lossy()
    );
    let node = std::env::var("NODE").unwrap_or_else(|_| "node".to_string());
    let output = Command::new(node)
        .arg("-e")
        .arg(&script)
        .output()
        .map_err(|e| format!("Failed to run node: {e}"))?;
    let _ = fs::remove_file(&wasm_path);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    if !output.status.success() {
        return Err(format!(
            "Execution failed: {}\nstdout: {stdout}\nstderr: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    Ok(stdout)
}

#[test]
fn multiple_static_locals_during_global_init() -> Result<(), String> {
    let src = r#"#include <cstddef>
#include <cstdio>
#include <new>

struct Box {
    int val;
    Box() : val(42) {}
};

Box* get_box() {
    static std::max_align_t buf[(sizeof(Box) + sizeof(std::max_align_t) - 1) / sizeof(std::max_align_t)];
    static Box* ptr = ::new ((void*)&buf) Box();
    return ptr;
}

struct Init {
    Init() {
        Box* b = get_box();
        std::printf("ctor=%d\n", b->val);
    }
};
Init init;

int main() {
    Box* b = get_box();
    std::printf("main=%d\n", b->val);
    std::printf("same=%d\n", (int)(get_box() == b));
    return 0;
}
"#;
    assert_eq!(run(src)?, "ctor=42\nmain=42\nsame=1\n");
    Ok(())
}

#[test]
fn dependent_static_locals_and_distinct_addresses() -> Result<(), String> {
    let src = r#"#include <cstdio>

int calls = 0;
int bump(int x) {
    ++calls;
    return x + 10;
}

void check_pair(int& out_a, int& out_b, int*& ptr_a, int*& ptr_b) {
    static int a = bump(5);
    static int b = bump(a);
    out_a = a;
    out_b = b;
    ptr_a = &a;
    ptr_b = &b;
}

int main() {
    int a1, b1, a2, b2;
    int *pa1, *pb1, *pa2, *pb2;
    check_pair(a1, b1, pa1, pb1);
    check_pair(a2, b2, pa2, pb2);
    std::printf("%d %d %d %d %d %d %d\n",
        a1, b1, a2, b2,
        (int)(pa1 == pa2),
        (int)(pb1 == pb2),
        (int)(pa1 != pb1 && calls == 2));
    return 0;
}
"#;
    assert_eq!(run(src)?, "15 25 15 25 1 1 1\n");
    Ok(())
}

#[test]
fn static_local_exception_retry_and_dtor() -> Result<(), String> {
    let src = r#"#include <cstdio>

int attempt = 0;

struct Guarded {
    int id;
    Guarded() : id(++attempt) {
        std::printf("try=%d\n", id);
        if (id == 1) {
            throw 1;
        }
        std::printf("ok=%d\n", id);
    }
    ~Guarded() {
        std::printf("dtor=%d\n", id);
    }
};

int get_id() {
    static Guarded g;
    return g.id;
}

int main() {
    try {
        get_id();
    } catch (int) {
        std::printf("caught\n");
    }
    std::printf("second=%d\n", get_id());
    std::printf("third=%d\n", get_id());
    return 0;
}
"#;
    assert_eq!(
        run(src)?,
        "try=1\ncaught\ntry=2\nok=2\nsecond=2\nthird=2\ndtor=2\n"
    );
    Ok(())
}

#[test]
fn static_local_init_and_dtor_ordering() -> Result<(), String> {
    let src = r#"#include <cstdio>

struct Item {
    int id;
    Item(int i) : id(i) { std::printf("ctor %d\n", id); }
    ~Item() { std::printf("dtor %d\n", id); }
};

int& get_local() {
    static Item loc(2);
    return loc.id;
}

int& get_unreached(bool init) {
    if (init) {
        static Item never(99);
        return never.id;
    }
    static int fallback = 0;
    return fallback;
}

Item g1(1);
struct Caller {
    Caller() { std::printf("val %d\n", get_local()); }
};
Caller g2;
Item g3(3);

int main() {
    get_unreached(false);
    std::printf("main %d\n", get_local());
    return 0;
}
"#;
    assert_eq!(
        run(src)?,
        "ctor 1\nctor 2\nval 2\nctor 3\nmain 2\ndtor 3\ndtor 2\ndtor 1\n"
    );
    Ok(())
}

#[test]
fn static_local_in_class_method() -> Result<(), String> {
    let src = r#"#include <cstdio>

struct Holder {
    static int& counter() {
        static int c = 100;
        return c;
    }
};

struct Init {
    Init() {
        Holder::counter() += 5;
        std::printf("ctor=%d\n", Holder::counter());
    }
};
Init init;

int main() {
    Holder::counter() += 1;
    std::printf("main=%d\n", Holder::counter());
    return 0;
}
"#;
    assert_eq!(run(src)?, "ctor=105\nmain=106\n");
    Ok(())
}

#[test]
fn class_method_static_local_identity() -> Result<(), String> {
    let src = r#"#include <cstdio>

struct A {
    int& get() {
        static int x = 10;
        return x;
    }
};

struct B {
    int& get() {
        static int x = 20;
        return x;
    }
};

struct S {
    int& get(int) {
        static int x = 30;
        return x;
    }
    int& get(double) {
        static int x = 40;
        return x;
    }
};

template <typename T>
struct Box {
    static T& get() {
        static T x = (T)50;
        return x;
    }
};

int main() {
    A a1, a2;
    B b1;
    a1.get() += 1;
    b1.get() += 2;
    S s1, s2;
    s1.get(0) += 3;
    s2.get(0.0) += 4;
    Box<int>::get() += 5;
    Box<long>::get() += 6;
    std::printf("%d %d %d %d %d %d %d %d\n",
        a1.get(), a2.get(), b1.get(),
        s1.get(1), s2.get(1.0),
        (int)Box<int>::get(), (int)Box<long>::get(),
        (int)(&a1.get() == &a2.get() && (void*)&Box<int>::get() != (void*)&Box<long>::get()));
    return 0;
}
"#;
    assert_eq!(run(src)?, "11 11 22 33 44 55 56 1\n");
    Ok(())
}
