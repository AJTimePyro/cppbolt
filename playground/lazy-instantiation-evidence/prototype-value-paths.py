from pathlib import Path
p = Path("tree/src/sema/templates/non_type/dependencies.rs")
s = p.read_text()
old = """            for arg in &mut args {
                if self.resolve_and_instantiate_type(arg, line, col).is_err() {
                    return Ok(None);
                }
            }
            match self.instantiate_class_template"""
new = """            if self.prototype_lazy_args {
                self.resolve_template_arg_types(base, &mut args, false, (line, col))?;
            } else {
                for arg in &mut args {
                    if self.resolve_and_instantiate_type(arg, line, col).is_err() {
                        return Ok(None);
                    }
                }
            }
            match self.instantiate_class_template"""
assert s.count(old) == 1
p.write_text(s.replace(old,new))
p = Path("tree/src/sema/templates/variables/instantiate.rs")
s = p.read_text()
old = """            } else {
                self.resolve_and_instantiate_type(arg, pos.0, pos.1)?;
            }
        }
        self.resolve_template_defaults(base, params, &args, pos)"""
new = """            } else {
                self.with_prototype_class_demand(self.prototype_lazy_args, |sema| {
                    sema.resolve_and_instantiate_type(arg, pos.0, pos.1)
                })?;
            }
        }
        self.with_prototype_class_demand(self.prototype_lazy_args, |sema| {
            sema.resolve_template_defaults(base, params, &args, pos)
        })"""
assert s.count(old) == 1
p.write_text(s.replace(old,new))
