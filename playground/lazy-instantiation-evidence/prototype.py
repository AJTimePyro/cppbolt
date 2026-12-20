from pathlib import Path

def replace(file, old, new):
    p = Path("tree/src/sema") / file
    s = p.read_text()
    assert s.count(old) == 1, (file, s.count(old))
    p.write_text(s.replace(old, new))

r = "templates/resolve_types.rs"
i = "templates/classes/instantiate.rs"
replace("state.rs", "    pub defer_template_array_bounds: bool,", """    pub defer_template_array_bounds: bool,
    pub prototype_identity_only: bool,
    pub prototype_forming_ids: Vec<(String, Vec<Type>)>,
    pub prototype_lazy_args: bool,
    pub prototype_lazy_aliases: bool,""")
p = Path("tree/src/sema/state.rs")
s = p.read_text()
end = s.rfind("\n}")
p.write_text(s[:end] + """

    pub(in crate::sema) fn with_prototype_class_demand<T>(
        &mut self,
        identity_only: bool,
        f: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = std::mem::replace(&mut self.prototype_identity_only, identity_only);
        let result = f(self);
        self.prototype_identity_only = previous;
        result
    }""" + s[end:])
print("state ready")
replace(r, """        let inst_name = self.instantiate_class_template(name, args, line, col)?;
        Ok(Type::Struct(inst_name))""", """        let inst_name = if self.prototype_identity_only {
            self.form_prototype_class_id(name, args, (line, col))?.2
        } else {
            self.instantiate_class_template(name, args, line, col)?
        };
        Ok(Type::Struct(inst_name))""")
replace(r, """                self.resolve_and_instantiate_type(arg, line, col)?;""", """                if self.prototype_lazy_args {
                    self.with_prototype_class_demand(true, |sema| {
                        sema.resolve_and_instantiate_type(arg, line, col)
                    })?;
                } else {
                    self.resolve_and_instantiate_type(arg, line, col)?;
                }""")
replace(i, """        let (template_class, template_params, matched_key) =
            self.resolve_class_template(name, line, col)?;

        // A non-type argument spelled as a static const member of another
        // class template (`Trait<T>::value`) must be folded to its constant
        // value before argument-kind validation.
        let mut resolved_args = args.to_vec();
        self.resolve_nontype_template_args(&template_params, &mut resolved_args, (line, col))?;

        let effective_args =
            self.resolve_template_defaults(name, &template_params, &resolved_args, (line, col))?;
""", """        let (template_class, template_params, inst_name, effective_args) =
            self.form_prototype_class_id(name, args, (line, col))?;
        if std::env::var_os("CPPBOLT_PROTOTYPE_TRACE").is_some() {
            let head = QualifiedName::new(name).plain();
            if matches!(head, "Bomb" | "Envelope" | "conjunction" | "disjunction") {
                eprintln!("[DEBUG-a4f2] demand {inst_name}\\n{}", std::backtrace::Backtrace::force_capture());
            }
        }
        self.with_prototype_class_demand(false, |sema| {
            sema.complete_prototype_class_body(name, template_class, template_params, inst_name,
                                               effective_args, (line, col))
        })
    }

    pub(in crate::sema) fn form_prototype_class_id(
        &mut self,
        name: &str,
        args: &[Type],
        pos: (usize, usize),
    ) -> Result<(TemplateClass, Vec<TemplateParam>, String, Vec<Type>), CompileError> {
        let (line, col) = pos;
        let (class, params, matched_key) = self.resolve_class_template(name, line, col)?;
        let key = (matched_key.clone(), args.to_vec());
        if self.prototype_forming_ids.len() >= 128 || self.prototype_forming_ids.contains(&key) {
            return Err(CompileError::new(format!("recursive class template identity: {name}"), line, col));
        }
        self.prototype_forming_ids.push(key);
        let result = self.with_prototype_class_demand(self.prototype_lazy_args, |sema| {
            let mut resolved_args = args.to_vec();
            sema.resolve_nontype_template_args(&params, &mut resolved_args, pos)?;
            let effective_args = sema.resolve_template_defaults(name, &params, &resolved_args, pos)?;
            let inst_name = specialization_name(&matched_key, &effective_args);
            Ok((class, params, inst_name, effective_args))
        });
        self.prototype_forming_ids.pop();
        result
    }

    fn complete_prototype_class_body(
        &mut self,
        name: &str,
        template_class: TemplateClass,
        template_params: Vec<TemplateParam>,
        inst_name: String,
        effective_args: Vec<Type>,
        (line, col): (usize, usize),
    ) -> Result<String, CompileError> {
""")
replace(i, "        let inst_name = specialization_name(&matched_key, &effective_args);\n        // A completed", "        // A completed")
s = "templates/classes/registry.rs"
for indentkind in (0, 1):
    if not indentkind:
        old = """            for arg in &mut args {
                let _ = self.resolve_and_instantiate_type(arg, line, col);
            }
            let inst = self.instantiate_class_template(&name,"""
        head = "&name"
    else:
        old = """            for arg in &mut args {
                let _ = self.resolve_and_instantiate_type(arg, line, col);
            }
            let inst = self.instantiate_class_template(base,"""
        head = "base"
    replace(s, old, f"""            if self.prototype_lazy_args {{
                self.resolve_template_arg_types({head}, &mut args, false, (line, col))?;
            }} else {{
                for arg in &mut args {{
                    let _ = self.resolve_and_instantiate_type(arg, line, col);
                }}
            }}
            let inst = self.instantiate_class_template({head},""")
replace("declarations/program.rs",
"""            let result = self.resolve_and_instantiate_type(&mut ty, pos.0, pos.1);
            self.active_alias_visibility""",
"""            let result = self.with_prototype_class_demand(self.prototype_lazy_aliases, |sema| {
                sema.resolve_and_instantiate_type(&mut ty, pos.0, pos.1)
            });
            self.active_alias_visibility""")
replace("declarations/program.rs", """        self.validate_namespace_aliases(program)?;""", """        self.prototype_lazy_args = std::env::var_os("CPPBOLT_PROTOTYPE_LAZY").is_some();
        self.prototype_lazy_aliases = std::env::var_os("CPPBOLT_PROTOTYPE_ALIASES").is_some();
        self.validate_namespace_aliases(program)?;""")
