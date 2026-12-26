//! Parsing and folding of non-type template argument expressions.

use crate::collections::HashMap;
use crate::diagnostics::ErrorKind;
use crate::sema::templates::packs::expand::TemplateArg;
use crate::sema::*;

use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::diagnostics::CompileError;

/// Replaces `sizeof(P)`/`alignof(P)` where `P` is a non-type parameter with
/// the parameter's declared type. Canonical template arguments carry values
/// only, so this must happen before value substitution erases the type.
fn substitute_nttp_query_types(expr: &mut Expr, types: &HashMap<String, Type>) {
    if types.is_empty() {
        return;
    }
    match expr {
        Expr::SizeofType(ty) | Expr::AlignofType(ty) | Expr::IsEmptyType(ty) => {
            if let Type::TypeParam(name) = ty
                && let Some(declared) = types.get(name)
            {
                *ty = declared.clone();
            }
        }
        Expr::Unary { expr, .. } | Expr::SizeofExpr(expr) | Expr::Noexcept(expr, _) => {
            substitute_nttp_query_types(expr, types)
        }
        Expr::Binary { left, right, .. } => {
            substitute_nttp_query_types(left, types);
            substitute_nttp_query_types(right, types);
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            substitute_nttp_query_types(cond, types);
            substitute_nttp_query_types(then_expr, types);
            substitute_nttp_query_types(else_expr, types);
        }
        Expr::Cast { expr, .. } => substitute_nttp_query_types(expr, types),
        Expr::Call { args, .. } => {
            for arg in args {
                substitute_nttp_query_types(arg, types);
            }
        }
        _ => {}
    }
}

impl Sema {
    pub(in crate::sema) fn resolve_nontype_expression(
        &mut self,
        expr_str: &str,
        mapping: Option<&HashMap<String, TemplateArg>>,
        pos: (usize, usize),
    ) -> Result<Type, CompileError> {
        self.resolve_nontype_expression_inner(expr_str, mapping, &HashMap::default(), pos)
    }

    /// Like `resolve_nontype_expression`, but substitutes a non-type
    /// parameter's declared type into `sizeof`/`alignof` operands before the
    /// value mapping erases it (canonical arguments are value-only).
    pub(in crate::sema) fn resolve_nontype_expression_with_nttp_types(
        &mut self,
        expr_str: &str,
        mapping: Option<&HashMap<String, TemplateArg>>,
        nttp_types: &HashMap<String, Type>,
        pos: (usize, usize),
    ) -> Result<Type, CompileError> {
        self.resolve_nontype_expression_inner(expr_str, mapping, nttp_types, pos)
    }

    fn resolve_nontype_expression_inner(
        &mut self,
        expr_str: &str,
        mapping: Option<&HashMap<String, TemplateArg>>,
        nttp_types: &HashMap<String, Type>,
        pos: (usize, usize),
    ) -> Result<Type, CompileError> {
        let invalid = || {
            CompileError::new(
                "template argument for non-type parameter must be a constant expression",
                pos.0,
                pos.1,
            )
            .with_kind(ErrorKind::Substitution)
        };
        let wrapped = format!("({expr_str})");
        let tokens = crate::lexer::Lexer::new(&wrapped)
            .tokenize()
            .map_err(|_| invalid())?;
        let mut parser = crate::parser::Parser::new(tokens);
        parser.allow_unknown_types = true;
        for name in self
            .class_templates
            .keys()
            .chain(self.alias_templates.keys())
            .chain(self.variable_templates.keys())
        {
            parser.register_template_name(name);
        }
        if let Some(mapping) = mapping {
            // NTTP names must be dependent too, so `sizeof(N)` parses as a
            // type-id rather than an opaque struct name.
            parser
                .active_type_params
                .push(mapping.keys().cloned().collect());
            for (name, arg) in mapping {
                if matches!(arg, TemplateArg::Template(..)) {
                    parser.register_template_name(name);
                }
            }
        }
        let mut expr = parser.parse_expr().map_err(|_| invalid())?;
        substitute_nttp_query_types(&mut expr, nttp_types);
        if let Some(mapping) = mapping {
            crate::sema::templates::substitution::substitute_expr(&mut expr, mapping, None)
                .map_err(|error| error.with_kind(ErrorKind::Substitution))?;
        }
        let (_, typed) = self.fold_nontype_expr(&mut expr, pos, |_| invalid())?;
        Ok(typed)
    }

    pub(in crate::sema) fn fold_nontype_expression(
        &mut self,
        expr: &Expr,
    ) -> Result<i128, CompileError> {
        self.fold_nontype_expr(
            &mut expr.clone(),
            (self.current_line, self.current_col),
            std::convert::identity,
        )
        .map(|(value, _)| value)
    }

    fn fold_nontype_expr(
        &mut self,
        expr: &mut Expr,
        pos: (usize, usize),
        map_eval_error: impl FnOnce(CompileError) -> CompileError,
    ) -> Result<(i128, Type), CompileError> {
        self.instantiate_nontype_refs(expr, pos)?;
        let constants = self.local_constants();
        let err = match crate::sema::constexpr::eval::eval_constexpr_with_sema(
            expr,
            self,
            Some(&constants),
        ) {
            Ok(value) => {
                let typed =
                    crate::sema::constexpr::eval::typed_nontype_arg(expr, value, Some(self));
                return Ok((value, typed));
            }
            Err(err) => err,
        };
        if !expr_contains_call(expr) {
            return Err(map_eval_error(err));
        }
        let mut probe = self.clone();
        let mut analyzed = expr.clone();
        if crate::sema::constexpr::opt_unless_static_assert(probe.analyze_expr(&mut analyzed))?
            .is_some()
        {
            let probe_constants = probe.local_constants();
            if let Some(value) = crate::sema::constexpr::opt_unless_static_assert(
                crate::sema::constexpr::eval::eval_constexpr_with_sema(
                    &analyzed,
                    &probe,
                    Some(&probe_constants),
                ),
            )? {
                let typed =
                    crate::sema::constexpr::eval::typed_nontype_arg(&analyzed, value, Some(&probe));
                return Ok((value, typed));
            }
        }
        Err(map_eval_error(err))
    }
}

pub(in crate::sema) fn expr_contains_call(expr: &Expr) -> bool {
    match expr {
        Expr::Call { .. } => true,
        Expr::Unary { expr, .. }
        | Expr::Cast { expr, .. }
        | Expr::SizeofExpr(expr)
        | Expr::Noexcept(expr, _)
        | Expr::MemberAccess { object: expr, .. } => expr_contains_call(expr),
        Expr::Binary { left, right, .. }
        | Expr::ArraySubscript {
            array: left,
            index: right,
            ..
        } => expr_contains_call(left) || expr_contains_call(right),
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            expr_contains_call(cond)
                || expr_contains_call(then_expr)
                || expr_contains_call(else_expr)
        }
        Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. } => {
            elements.iter().any(expr_contains_call)
        }
        _ => false,
    }
}
