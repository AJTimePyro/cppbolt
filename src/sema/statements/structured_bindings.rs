//! Semantic desugaring of C++17 structured bindings.

use crate::sema::templates::deduction::arguments::{parse_types_list, split_template_call_name};
use crate::sema::*;

/// What the bindings of one structured binding decompose.
enum BindingFields {
    /// Aggregate decomposition: fields in declaration order.
    Aggregate(Vec<StructField>),
    /// Tuple protocol ([dcl.struct.bind]/4): each binding is `get<i>(e)`.
    Tuple(usize),
}

impl Sema {
    pub(in crate::sema) fn desugar_structured_binding(
        &mut self,
        stmt: Stmt,
    ) -> Result<Stmt, CompileError> {
        let StmtKind::StructuredBinding {
            bindings,
            ty,
            mut init,
        } = stmt.kind
        else {
            return Ok(stmt);
        };
        let init_ty = self.analyze_expr(&mut init)?;
        let fields = self.resolve_binding_fields(&init_ty, stmt.line, stmt.col, bindings.len())?;

        let hidden_name = format!("__sb_{}_{}", stmt.line, stmt.col);
        let hidden_decl = Stmt::new(
            StmtKind::VarDecl {
                name: hidden_name.clone(),
                ty: ty.clone(),
                init: Some(init),
                is_direct: true,
                is_static: false,
            },
            stmt.line,
            stmt.col,
        );

        let is_const_ref = matches!(ty, Type::Reference(ref inner) if inner.is_const())
            || matches!(ty, Type::Const(_));
        let mut stmts = vec![hidden_decl];
        stmts.extend(self.build_binding_decls(
            &hidden_name,
            is_const_ref,
            &bindings,
            &fields,
            (stmt.line, stmt.col),
        ));

        Ok(Stmt::new(
            StmtKind::VarDeclGroup(stmts),
            stmt.line,
            stmt.col,
        ))
    }

    /// The element count of a `std::tuple` specialization, or `None` when the
    /// type is not a tuple. The stdlib declares `tuple_size` only for tuple,
    /// so pair and other aggregates keep the layout decomposition.
    fn tuple_element_count(&self, struct_name: &str) -> Option<usize> {
        let plain = QualifiedName::new(struct_name).plain();
        if plain == "tuple" {
            return Some(0);
        }
        let (head, args) = split_template_call_name(plain)?;
        if head != "tuple" {
            return None;
        }
        let known: Vec<String> = self.class_templates.keys().cloned().collect();
        parse_types_list(args, &known).ok().map(|types| types.len())
    }

    fn resolve_binding_fields(
        &self,
        init_ty: &Type,
        line: usize,
        col: usize,
        binding_count: usize,
    ) -> Result<BindingFields, CompileError> {
        let struct_name = match init_ty.strip_reference().strip_const() {
            Type::Struct(name) => name.clone(),
            _ => {
                return Err(CompileError::new(
                    "cannot decompose non-class type in structured binding",
                    line,
                    col,
                ));
            }
        };
        if let Some(count) = self.tuple_element_count(&struct_name) {
            if binding_count != count {
                return Err(CompileError::new(
                    format!(
                        "{} names provided in structured binding, but '{}' has {} elements",
                        binding_count, struct_name, count
                    ),
                    line,
                    col,
                ));
            }
            return Ok(BindingFields::Tuple(count));
        }
        let fields = match self.struct_layouts.get(&struct_name) {
            Some(layout) => layout.fields.clone(),
            None => {
                return Err(CompileError::new(
                    format!("undefined struct '{}'", struct_name),
                    line,
                    col,
                ));
            }
        };
        if binding_count != fields.len() {
            return Err(CompileError::new(
                format!(
                    "{} names provided in structured binding, but struct '{}' only has {} fields",
                    binding_count,
                    struct_name,
                    fields.len()
                ),
                line,
                col,
            ));
        }
        Ok(BindingFields::Aggregate(fields))
    }

    fn build_binding_decls(
        &self,
        hidden_name: &str,
        is_const_ref: bool,
        bindings: &[String],
        fields: &BindingFields,
        pos: (usize, usize),
    ) -> Vec<Stmt> {
        let (line, col) = pos;
        let exprs: Vec<Expr> = match fields {
            BindingFields::Aggregate(fields) => fields
                .iter()
                .map(|field| Expr::MemberAccess {
                    object: Box::new(Expr::Identifier(hidden_name.to_string())),
                    member: field.name.clone(),
                    is_arrow: false,
                    pos: ExprPos::new(line, col),
                })
                .collect(),
            BindingFields::Tuple(count) => (0..*count)
                .map(|index| Expr::Call {
                    callee: Box::new(Expr::Identifier(format!("std::get<{}>", index))),
                    args: vec![Expr::Identifier(hidden_name.to_string())],
                    pos: ExprPos::new(line, col),
                    dependent: false,
                })
                .collect(),
        };
        bindings
            .iter()
            .zip(exprs)
            .map(|(name, init)| {
                let binding_ty = if is_const_ref {
                    Type::Reference(Box::new(Type::Const(Box::new(Type::Auto))))
                } else {
                    Type::Reference(Box::new(Type::Auto))
                };
                Stmt::new(
                    StmtKind::VarDecl {
                        name: name.clone(),
                        ty: binding_ty,
                        init: Some(init),
                        is_direct: true,
                        is_static: false,
                    },
                    line,
                    col,
                )
            })
            .collect()
    }
}
