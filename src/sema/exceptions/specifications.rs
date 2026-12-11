//! Helpers for evaluating dependent C++17 exception specifications.

use crate::ast::decl::{Decl, FunctionDecl, Program};
use crate::ast::expr::Expr;
use crate::ast::types::Type;
use crate::collections::HashMap;
use crate::diagnostics::CompileError;
use crate::name::{QualifiedName, replace_identifier};
use crate::sema::templates::deduction::arguments::split_template_call_name;
use crate::sema::{FunctionSig, Sema};

impl Sema {
    /// Keeps a function's exception-specification expression for lazy
    /// evaluation at `noexcept` operands.
    pub(in crate::sema) fn record_noexcept_expr(&mut self, mangled: &str, decl: &FunctionDecl) {
        if let Some(expr) = decl
            .substituted_noexcept_expr
            .clone()
            .or_else(|| decl.noexcept_expr.clone())
        {
            self.noexcept_exprs.insert(mangled.to_string(), expr);
        }
    }

    /// Resolves a static-constant name using the instantiated definitions
    /// available at the noexcept query. `owner` is the enclosing class of the
    /// function whose specification is being evaluated.
    pub(in crate::sema) fn lookup_named_constant(
        &self,
        name: &str,
        owner: Option<&str>,
    ) -> Option<i128> {
        if let Some(value) = self.static_const_values.get(name) {
            return Some(*value);
        }
        if let Some(owner) = owner
            && let Some(value) = self.static_const_values.get(&format!("{owner}::{name}"))
        {
            return Some(*value);
        }
        if let Some(value) = self.lookup_variable_template_constant(name) {
            return Some(value);
        }
        let (base, member) = name.rsplit_once("::")?;
        self.lookup_alias_member_constant(base, member)
            .or_else(|| self.lookup_nested_member_constant(base, member, owner))
    }

    /// Resolves a variable-template use such as `is_nothrow_swappable_v<T>`.
    fn lookup_variable_template_constant(&self, name: &str) -> Option<i128> {
        if !name.ends_with('>') {
            return None;
        }
        let mut probe = self.clone();
        let mut candidates = vec![name.to_string()];
        if !name.contains("::") {
            candidates.push(format!("std::{name}"));
        }
        for candidate in candidates {
            if probe
                .resolve_variable_template_use(&candidate, (0, 0), false)
                .ok()
                .flatten()
                .is_some()
                && let Some(value) = probe.static_const_values.get(&candidate)
            {
                return Some(*value);
            }
        }
        None
    }

    /// Resolves a member constant reached through a type alias.
    fn lookup_alias_member_constant(&self, base: &str, member: &str) -> Option<i128> {
        for prefix in [base.to_string(), format!("std::{base}")] {
            let Some(alias) = self.lookup_type_alias(&prefix) else {
                continue;
            };
            let spelled = alias.to_c_type();
            // Constant keys spell `integral_constant<bool, false>` as
            // `integral_constant<bool, 0>`.
            let normalized = spelled
                .replace("static_cast<bool>(false)", "0")
                .replace("static_cast<bool>(true)", "1")
                .replace("static_cast<bool>(0)", "0")
                .replace("static_cast<bool>(1)", "1");
            let normalized = replace_identifier(&normalized, "false", "0");
            let normalized = replace_identifier(&normalized, "true", "1");
            for owner in [spelled, normalized] {
                if let Some(value) = self.static_const_values.get(&format!("{owner}::{member}")) {
                    return Some(*value);
                }
            }
        }
        None
    }

    /// Resolves a member constant after instantiating its owning class.
    fn lookup_nested_member_constant(
        &self,
        base: &str,
        member: &str,
        owner: Option<&str>,
    ) -> Option<i128> {
        let mut probe = self.clone();
        if let Some(owner) = owner {
            probe.current_class = Some(owner.to_string());
        }
        let resolved = if let Some((tmpl_name, args_str)) = split_template_call_name(base) {
            let mut args = probe.parse_class_template_args(args_str).ok()?;
            for arg in &mut args {
                if let (Type::Struct(name), Some(owner)) = (&*arg, owner)
                    && !name.contains("::")
                    && let Some(alias) = probe.lookup_type_alias(&format!("{owner}::{name}"))
                {
                    *arg = alias;
                }
                probe.resolve_and_instantiate_type(arg, 0, 0).ok()?;
            }
            let inst = probe
                .instantiate_class_template(tmpl_name, &args, 0, 0)
                .ok()?;
            Type::Struct(inst)
        } else {
            probe.resolve_nested_type_name(base, 0, 0).ok()??.1?
        };
        let qualified = format!("{}::{}", resolved.to_c_type(), member);
        let plain = QualifiedName::new(&qualified).plain().to_string();
        let std_name = QualifiedName::new(&qualified).std_name().to_string();
        [qualified, plain, std_name]
            .into_iter()
            .find_map(|key| probe.static_const_values.get(&key).copied())
    }

    pub(in crate::sema) fn resolve_value_expr(&self, expr: &Expr, owner: Option<&str>) -> Expr {
        match expr {
            Expr::Identifier(name) => self
                .lookup_named_constant(name, owner)
                .map(|value| Expr::IntLiteral(value, Type::Bool))
                .unwrap_or_else(|| expr.clone()),
            Expr::Binary {
                op,
                left,
                right,
                pos,
            } => Expr::Binary {
                op: *op,
                left: Box::new(self.resolve_value_expr(left, owner)),
                right: Box::new(self.resolve_value_expr(right, owner)),
                pos: *pos,
            },
            Expr::Unary {
                op,
                expr: inner,
                pos,
            } => Expr::Unary {
                op: *op,
                expr: Box::new(self.resolve_value_expr(inner, owner)),
                pos: *pos,
            },
            Expr::Cast {
                kind,
                target_type,
                expr: inner,
            } => Expr::Cast {
                kind: *kind,
                target_type: target_type.clone(),
                expr: Box::new(self.resolve_value_expr(inner, owner)),
            },
            _ => expr.clone(),
        }
    }

    /// Selects the assignment operator with the ordinary scoring machinery
    /// and uses its exception specification for `noexcept(a = b)`.
    pub(in crate::sema) fn assignment_is_potentially_throwing(
        &self,
        target: &Expr,
        value: &Expr,
        var_types: Option<&HashMap<String, Type>>,
    ) -> bool {
        let Some(sname) = self.resolve_object_struct_name(target, var_types) else {
            return false;
        };
        let overloads = self.find_method_overloads_in_class(&sname, "operator=", false);
        if overloads.is_empty() {
            return false;
        }
        let mut probe = self.clone();
        let mut rhs = value.clone();
        let Ok(rhs_ty) = probe.analyze_expr_keeping_reference(&mut rhs) else {
            return true;
        };
        let mut best = None;
        let mut best_score = usize::MAX;
        for sig in overloads {
            let params = if sig.param_types.is_empty() {
                &[][..]
            } else {
                &sig.param_types[1..]
            };
            if let Ok(score) = self.score_arguments(
                params,
                std::slice::from_ref(&rhs_ty),
                Some(std::slice::from_ref(&rhs)),
            ) && score < best_score
            {
                best_score = score;
                best = Some(sig);
            }
        }
        best.is_none_or(|sig| !self.sig_is_noexcept(&sig))
    }

    /// Evaluates a retained exception specification when its context is
    /// already available. An unresolved specification keeps the conservative
    /// `false` so codegen never assumes `noexcept` optimistically.
    pub(in crate::sema) fn refresh_noexcept(&self, func: &mut FunctionDecl) {
        let _ = self.refresh_noexcept_checked(func);
    }

    /// Like [`Self::refresh_noexcept`], but an unresolvable specification is
    /// an error. Used where the declaration cannot be dependent.
    pub(in crate::sema) fn refresh_noexcept_checked(
        &self,
        func: &mut FunctionDecl,
    ) -> Result<(), CompileError> {
        let Some(expr) = func.noexcept_expr.clone() else {
            return Ok(());
        };
        let owner = func
            .name
            .rsplit_once("::")
            .map(|(owner, _)| owner.to_string());
        let resolved = self.resolve_value_expr(&expr, owner.as_deref());
        let evaluated = crate::sema::constexpr::eval::eval_constexpr_with_sema(
            &resolved,
            self,
            Some(&self.static_const_values),
        )
        .or_else(|error| {
            // Parameters are only in scope on a probe that binds them.
            crate::sema::templates::substitution::expressions::eval_noexcept_on_probe(
                self,
                func,
                &resolved,
                &HashMap::default(),
                None,
            )
            .map_err(|_| error)
        })?;
        func.qualifiers.is_noexcept = evaluated != 0;
        Ok(())
    }

    /// Materializes retained exception specifications once every
    /// specialization, alias and signature they can name has been registered.
    /// Class methods are left to instantiation, which evaluates their
    /// specifications in the specialization's context.
    pub(in crate::sema) fn finalize_exception_specs(&self, program: &mut Program) {
        for decl in &mut program.declarations {
            match decl {
                Decl::Function(f) if f.template_params.is_empty() => self.refresh_noexcept(f),
                Decl::FriendFunction { func, .. } if func.template_params.is_empty() => {
                    self.refresh_noexcept(func);
                }
                _ => {}
            }
        }
    }

    /// Evaluates a retained dependent exception specification with the
    /// semantic state available at the point of the `noexcept` query.
    pub(in crate::sema) fn sig_is_noexcept(&self, sig: &FunctionSig) -> bool {
        if let Some(expr) = self.noexcept_exprs.get(&sig.mangled_name) {
            let owner = sig
                .declaring_class
                .as_deref()
                .or_else(|| sig.name.rsplit_once("::").map(|(owner, _)| owner));
            let resolved = self.resolve_value_expr(expr, owner);
            if let Ok(value) = crate::sema::constexpr::eval::eval_constexpr_with_sema(
                &resolved,
                self,
                Some(&self.static_const_values),
            ) {
                return value != 0;
            }
        }
        sig.qualifiers.is_noexcept
    }
}
