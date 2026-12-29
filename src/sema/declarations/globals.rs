//! Global variable analysis: type completion, initializer checks, registration.

use crate::sema::*;

fn resolve_array_bound(ty: &mut Type, len: usize) {
    match ty {
        Type::Const(inner)
        | Type::Aligned(inner, _)
        | Type::AlignedToType(inner, _)
        | Type::DependentAlignas(inner, _) => {
            resolve_array_bound(inner, len);
        }
        Type::Array(elem, bound) if *bound == crate::ast::types::UNBOUNDED_ARRAY => {
            *ty = Type::Array(elem.clone(), len);
        }
        _ => {}
    }
}

/// Completes an unbounded array type from an initializer list or string literal.
pub(in crate::sema) fn complete_array_bound_from_init(ty: &mut Type, init: &Option<Expr>) {
    if let Some(
        Expr::InitializerList { elements: list, .. } | Expr::TypedInitList { elements: list, .. },
    ) = init
    {
        resolve_array_bound(ty, list.len());
    }
    // [dcl.init.string]/2: the bound of a char array includes the null.
    if let Some(Expr::StringLiteral(text)) = init {
        resolve_array_bound(ty, text.len() + 1);
    }
    if let Some(Expr::WideStringLiteral(text) | Expr::U32StringLiteral(text)) = init {
        resolve_array_bound(ty, text.chars().count() + 1);
    }
    if let Some(Expr::U16StringLiteral(text)) = init {
        resolve_array_bound(ty, crate::ast::expr::utf16_len(text) + 1);
    }
}

impl Sema {
    /// Rejects abstract variable types and completes a zero-length array type
    /// from an initializer list.
    pub(in crate::sema) fn check_and_complete_var_type(
        &self,
        ty: &mut Type,
        init: &Option<Expr>,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        if let Type::Struct(sname) = ty.strip_const()
            && let Some(layout) = self.struct_layouts.get(sname)
            && layout.is_abstract
        {
            return Err(CompileError::new(
                format!("Variable type '{}' is an abstract class", sname),
                line,
                col,
            ));
        }
        complete_array_bound_from_init(ty, init);
        Ok(())
    }

    pub(in crate::sema) fn analyze_global_var(
        &mut self,
        name: &str,
        ty: &mut Type,
        init: &mut Option<Expr>,
        line: usize,
        col: usize,
    ) -> Result<(), CompileError> {
        self.current_line = line;
        self.current_col = col;
        let saved_open_namespaces = self.open_namespaces.clone();
        if let Some((ns, _)) = name.rsplit_once("::") {
            self.open_namespace_prefixes(ns);
        }
        let init_result = (|| {
            self.resolve_and_instantiate_type(ty, line, col)?;
            self.check_and_complete_var_type(ty, init, line, col)?;
            if let Some(init_expr) = init {
                let init_ty = match init_expr {
                    Expr::InitializerList { .. } | Expr::TypedInitList { .. } => {
                        self.resolve_var_init_type(ty, init_expr)?.0
                    }
                    _ => self.analyze_expr_keeping_reference(init_expr)?,
                };
                crate::sema::statements::variables::deduce_auto_type(ty, &init_ty);
                if !Self::string_literal_fits_array(ty, init_expr)
                    && !self.can_copy_init_assign(ty, &init_ty, Some(init_expr))
                {
                    return Err(CompileError::new(
                        format!(
                            "Type mismatch in global '{}': cannot assign {} to {}",
                            name,
                            init_ty.to_c_type(),
                            ty.to_c_type()
                        ),
                        line,
                        col,
                    ));
                }
            }
            self.global_vars.insert(
                name.to_string(),
                VarSymbol {
                    name: name.to_string(),
                    ty: ty.clone(),
                    is_global: true,
                    is_param: false,
                    stack_offset: 0,
                },
            );
            if let Some(alias) = QualifiedName::new(name).implicit_alias() {
                self.global_vars.insert(
                    alias.to_string(),
                    VarSymbol {
                        name: alias.to_string(),
                        ty: ty.clone(),
                        is_global: true,
                        is_param: false,
                        stack_offset: 0,
                    },
                );
            }
            Ok(())
        })();
        self.open_namespaces = saved_open_namespaces;
        init_result
    }
}
