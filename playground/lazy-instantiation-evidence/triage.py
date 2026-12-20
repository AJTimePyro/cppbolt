from pathlib import Path
p = Path("tree/src/sema/templates/classes/instantiate.rs")
s = p.read_text()
a = """            if let Ok(Some(name)) = self.ensure_class_instantiated(base, line, col) {
                *base = name;
            }"""
b = """            match self.ensure_class_instantiated(base, line, col) {
                Ok(Some(name)) => {
                    if std::env::var_os("CPPBOLT_PROTOTYPE_BASE_TRACE").is_some() {
                        eprintln!("[DEBUG-a4f2] {inst_name} base {base} resolves to {name}");
                    }
                    *base = name;
                }
                Err(error) if std::env::var_os("CPPBOLT_PROTOTYPE_BASE_TRACE").is_some() => {
                    eprintln!("[DEBUG-a4f2] {inst_name} base {base} failed: {error}");
                }
                _ => {}
            }"""
assert s.count(a) == 1
p.write_text(s.replace(a,b))
