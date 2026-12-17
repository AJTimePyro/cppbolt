//! Inherited constructors: `using Base::Base;` ([class.inhctor]).

use super::implicit_copy_move::synthesized_special_member;
use crate::sema::*;

impl Sema {
    /// The constructors a class inherits from `using Base::Base;`
    /// ([namespace.udecl]/16, [class.inhctor.init]/1). Copy/move and
    /// zero-parameter base constructors are not inherited.
    pub(in crate::sema) fn inherited_ctor_decls(
        &mut self,
        name: &str,
        inherited_ctor_bases: &[String],
        line: usize,
        col: usize,
    ) -> Result<Vec<FunctionDecl>, CompileError> {
        let mut ctors = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for base in inherited_ctor_bases {
            let canonical = self.canonical_class_name(base, Some(name));
            let base_short = QualifiedName::new(&canonical).class_short_name();
            let overloads = self.find_method_overloads_in_class(&canonical, base_short, false);
            for sig in overloads {
                if sig.param_types.len() <= 1
                    || sig.qualifiers.is_deleted
                    || self.deleted_functions.contains(&sig.mangled_name)
                {
                    continue;
                }
                if sig.param_types.len() == 2
                    && matches!(
                        sig.param_types[1].strip_reference().strip_const(),
                        Type::Struct(p)
                            if QualifiedName::new(p).matches(QualifiedName::new(&canonical))
                    )
                {
                    continue;
                }
                let params: Vec<Param> = sig
                    .param_types
                    .iter()
                    .skip(1)
                    .enumerate()
                    .map(|(i, ty)| Param {
                        name: format!("__p{i}"),
                        ty: ty.clone(),
                        default_val: sig.default_args.get(i + 1).cloned().flatten(),
                        is_pack: false,
                    })
                    .collect();
                let key = params
                    .iter()
                    .map(|p| p.ty.to_c_type())
                    .collect::<Vec<_>>()
                    .join(", ");
                if seen.contains(&key) {
                    return Err(CompileError::new(
                        format!("constructor inherited more than once by '{name}' is ambiguous"),
                        line,
                        col,
                    ));
                }
                seen.push(key);
                let args: Vec<Expr> = params
                    .iter()
                    .map(|p| Expr::Identifier(p.name.clone()))
                    .collect();
                let mut ctor = synthesized_special_member(
                    name,
                    Type::Void,
                    None,
                    Vec::new(),
                    vec![(canonical.clone(), args)],
                );
                ctor.params = params;
                ctors.push(ctor);
            }
        }
        Ok(ctors)
    }

    /// Declares inherited constructors for the classes of the program.
    pub(in crate::sema) fn synthesize_inherited_constructors(
        &mut self,
        program: &mut Program,
    ) -> Result<(), CompileError> {
        let mut registered: Vec<(String, FunctionDecl)> = Vec::new();
        for decl in &mut program.declarations {
            let Decl::StructDecl {
                name,
                inherited_ctor_bases,
                methods,
                line,
                col,
                ..
            } = decl
            else {
                continue;
            };
            if inherited_ctor_bases.is_empty() {
                continue;
            }
            let ctors = self.inherited_ctor_decls(name, inherited_ctor_bases, *line, *col)?;
            methods.extend(ctors.iter().cloned());
            registered.extend(ctors.into_iter().map(|c| (name.clone(), c)));
        }
        for (class, ctor) in registered {
            self.register_struct_method(&class, &ctor);
        }
        Ok(())
    }
}
