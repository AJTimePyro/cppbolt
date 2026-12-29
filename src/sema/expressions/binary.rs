use crate::ast::types::arithmetic::builtin_binary_result_type;
use crate::sema::*;

/// Splits the left-associative binary spine of `expr` into its base operand
/// and trailing (operator, right operand, position) triples.
fn unwind_binary_spine(expr: &mut Expr) -> (Expr, Vec<(BinaryOp, Expr, ExprPos)>) {
    let placeholder = Expr::IntLiteral(0, Type::Int);
    let mut owned = std::mem::replace(expr, placeholder);
    let mut spine = Vec::new();
    while let Expr::Binary {
        op,
        left,
        right,
        pos,
    } = &mut owned
    {
        let op = *op;
        let pos = *pos;
        let left_owned = std::mem::replace(&mut **left, Expr::BoolLiteral(false));
        let right_owned = std::mem::replace(&mut **right, Expr::BoolLiteral(false));
        spine.push((op, right_owned, pos));
        owned = left_owned;
    }
    (owned, spine)
}

impl Sema {
    /// Result type of a binary operator once both operand types are known.
    ///
    /// Kept separate from `analyze_binary` so left-associative operator chains
    /// can be type-checked by walking the chain iteratively instead of
    /// recursing once per term.
    pub(in crate::sema) fn binary_result_type(
        &mut self,
        op: &BinaryOp,
        lty: &Type,
        rty: &Type,
        meta: (bool, ExprPos, Option<&[Expr]>),
    ) -> Result<Type, CompileError> {
        let (dependent, pos, args) = meta;
        let clean_lty = lty.strip_reference().strip_const();
        let clean_rty = rty.strip_reference().strip_const();
        if (matches!(clean_lty, Type::Struct(_) | Type::Enum(_))
            || matches!(clean_rty, Type::Struct(_) | Type::Enum(_)))
            && let Some(op_str) = op.op_name()
            && let Some(res) =
                self.resolve_overloaded_binary_type(op_str, lty, rty, dependent, args)
        {
            return Ok(res);
        }

        if *op == BinaryOp::Comma {
            return Ok(rty.clone());
        }
        if *op == BinaryOp::DotStar || *op == BinaryOp::ArrowStar {
            return Ok(self
                .check_member_pointer_binary(*op, lty, rty, ExprPos::default())
                .unwrap_or(Type::Int));
        }

        let (l_clean, r_clean) = (
            lty.strip_reference().strip_const(),
            rty.strip_reference().strip_const(),
        );
        if let Type::Struct(s) = l_clean
            && !matches!(r_clean, Type::Struct(_))
            && let Some(sig) = self.find_conversion_to(s, r_clean, lty.strip_reference().is_const())
        {
            let conv = sig.return_type.strip_reference().clone();
            return self.binary_result_type(op, &conv, rty, (dependent, pos, args));
        }
        if let Type::Struct(s) = r_clean
            && !matches!(l_clean, Type::Struct(_))
            && let Some(sig) = self.find_conversion_to(s, l_clean, rty.strip_reference().is_const())
        {
            let conv = sig.return_type.strip_reference().clone();
            return self.binary_result_type(op, lty, &conv, (dependent, pos, args));
        }

        // A class-type operand needs an overload. Leaving it unresolved would
        // let codegen bind a later declaration that ordinary lookup cannot see.
        // Check the substituted operand types, not the definition-time
        // dependence flag, which stays set after substitution.
        let operands_dependent =
            crate::sema::templates::classes::nested_lookup::type_is_dependent(lty)
                || crate::sema::templates::classes::nested_lookup::type_is_dependent(rty);
        let class_operand = match (l_clean, r_clean) {
            (Type::Struct(s), _) => Some(s.as_str()),
            (_, Type::Struct(s)) => Some(s.as_str()),
            _ => None,
        };
        if !operands_dependent
            && let Some(sname) = class_operand
            && let Some(op_str) = op.op_name()
            && !self.operator_template_declared_for_class(sname, op_str)
        {
            return Err(CompileError::unresolved_name(
                "invalid operands to binary expression",
                pos.line,
                pos.col,
            ));
        }

        Ok(builtin_binary_result_type(op, lty, rty))
    }

    /// True when a function template named `op_str` could accept a `class`
    /// operand: a member template or a free function template. Non-template
    /// overloads were already tried by overload resolution, so a failure with
    /// only those declarations is a real error. Templates, by contrast,
    /// resolve only after instantiation.
    pub(crate) fn operator_template_declared_for_class(&self, class: &str, op_str: &str) -> bool {
        let class_name = crate::name::QualifiedName::new(class);
        if self.member_templates.iter().any(|(owner, templates)| {
            crate::name::QualifiedName::new(owner).matches(class_name)
                && templates.iter().any(|m| m.name == op_str)
        }) {
            return true;
        }
        !self.ordinary_function_templates(op_str).is_empty()
            || !self
                .ordinary_function_templates(&format!("std::{}", op_str))
                .is_empty()
    }

    pub(in crate::sema) fn analyze_binary(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        if !matches!(expr, Expr::Binary { .. }) {
            return Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expression kind"
            ));
        }

        // Take the left-associative spine apart so a chain of `n` operators
        // needs one stack frame, not `n`.
        let (mut base, mut spine) = unwind_binary_spine(expr);
        let mut lty = self.analyze_expr(&mut base)?;
        let mut left_is_lval = base.is_lvalue() || lty.is_lvalue_reference();
        for (op, right, pos) in spine.iter_mut().rev() {
            let mut rty = self.analyze_expr(right)?;
            if *op == BinaryOp::DotStar || *op == BinaryOp::ArrowStar {
                lty = self.check_member_pointer_binary(*op, &lty, &rty, *pos)?;
                left_is_lval = lty.is_lvalue_reference();
                continue;
            }
            let dependent = self.expression_is_dependent(*pos);
            apply_binary_conversions(self, *op, (&mut base, &mut lty), (right, &mut rty), *pos)?;
            // Adding two pointers is not a C++ expression.
            if *op == BinaryOp::Add
                && lty.decay_array().is_pointer()
                && rty.decay_array().is_pointer()
            {
                return Err(CompileError::new(
                    "invalid operands to binary expression: two pointers cannot be added",
                    pos.line,
                    pos.col,
                ));
            }
            let left_arg = if left_is_lval {
                Expr::Identifier(String::new())
            } else {
                Expr::IntLiteral(0, Type::Int)
            };
            let args = [left_arg, right.clone()];
            let raw = self.binary_result_type(op, &lty, &rty, (dependent, *pos, Some(&args)))?;
            left_is_lval = raw.is_lvalue_reference();
            lty = raw;
        }

        let mut rebuilt = base;
        for (op, right, pos) in spine.into_iter().rev() {
            rebuilt = Expr::Binary {
                op,
                left: Box::new(rebuilt),
                right: Box::new(right),
                pos,
            };
        }
        *expr = rebuilt;
        Ok(lty)
    }

    fn resolve_overloaded_binary_type(
        &mut self,
        op_str: &str,
        lty: &Type,
        rty: &Type,
        dependent: bool,
        call_args: Option<&[Expr]>,
    ) -> Option<Type> {
        let clean_lty = lty.strip_reference().strip_const();
        let member_res = self.resolve_member_binary_type(op_str, lty, rty, clean_lty, call_args);
        // An exact-match free operator beats a member operator that needs a
        // conversion on the right operand (real overload ranking does the
        // same; otherwise member operator<<(const void*) would swallow a
        // narrow string inserted into a wide stream).
        if let Some((ret, true)) = &member_res {
            return Some(ret.clone());
        }
        let args = [lty.clone(), rty.clone()];
        // An enum operand must not bind through a bogus enum->int->pointer->
        // string chain to an already-instantiated string operator; only
        // exact-match parameters are viable for enum operands.
        let clean_rty = rty.strip_reference().strip_const();
        let enum_involved =
            matches!(clean_lty, Type::Enum(_)) || matches!(clean_rty, Type::Enum(_));
        let exact = |sig: &FunctionSig| {
            !enum_involved
                || (sig.param_types.len() == 2
                    && sig.param_types[0].strip_reference().strip_const() == clean_lty
                    && sig.param_types[1].strip_reference().strip_const() == clean_rty)
        };
        // Take the best-scoring already-instantiated candidate. A merely
        // viable one (e.g. an allocator<char> instantiation reached through
        // its templated converting constructor) must not shadow the exact
        // specialization that template resolution below would deduce.
        let mut best: Option<(usize, Type)> = None;
        let mut best_exactish: Option<Type> = None;
        if let Some(sigs) = self.find_call_candidates(op_str, &args, dependent) {
            for sig in &sigs {
                if exact(sig)
                    && let Ok(score) = self.score_call_candidate(sig, &args, call_args)
                {
                    if self.free_binds_exactish(sig, clean_lty, clean_rty)
                        && best_exactish.is_none()
                    {
                        best_exactish = Some(sig.return_type.clone());
                    }
                    if best.as_ref().is_none_or(|(bs, _)| score < *bs) {
                        best = Some((score, sig.return_type.clone()));
                    }
                }
            }
        }
        if best.as_ref().is_none_or(|(score, _)| *score > 0) {
            let pos = ExprPos::new(self.current_line, self.current_col);
            let operand_args = call_args.unwrap_or(&[]);
            let mut consider = |sema: &Self,
                                sig: FunctionSig,
                                best: &mut Option<(usize, Type)>,
                                best_exactish: &mut Option<Type>| {
                if exact(&sig)
                    && let Ok(score) = sema.score_call_candidate(&sig, &args, call_args)
                {
                    if sema.free_binds_exactish(&sig, clean_lty, clean_rty)
                        && best_exactish.is_none()
                    {
                        *best_exactish = Some(sig.return_type.clone());
                    }
                    if best.as_ref().is_none_or(|(bs, _)| score < *bs) {
                        *best = Some((score, sig.return_type.clone()));
                    }
                }
            };
            if let Ok(Some(sig)) = self.try_resolve_free_function_template_call(
                op_str,
                &args,
                operand_args,
                pos,
                dependent,
            ) {
                consider(self, sig, &mut best, &mut best_exactish);
            }
            let std_op = format!("std::{}", op_str);
            if let Ok(Some(sig)) =
                self.try_resolve_function_template_call(&std_op, &args, operand_args, pos)
            {
                consider(self, sig, &mut best, &mut best_exactish);
            }
        }
        if let Some(ret) = best_exactish {
            return Some(ret);
        }
        if let Some((ret, _)) = member_res {
            return Some(ret);
        }
        if let Some((_, ret)) = best {
            return Some(ret);
        }
        // A member overload that is viable but tied on score still needs a
        // type. Ranking improvements (cv-qualified pointer conversions)
        // resolve the tie; this gate never applies when no member is viable.
        if let Type::Struct(sname) = clean_lty {
            let receiver = (
                crate::sema::classes::receiver::receiver_is_const_type(lty),
                lty.is_lvalue_reference(),
            );
            let member_args = call_args.map(|a| &a[a.len().saturating_sub(1)..]);
            let pos = ExprPos::new(self.current_line, self.current_col);
            if let Err(err) = self.select_member_overload(
                (sname, op_str),
                receiver,
                std::slice::from_ref(rty),
                member_args,
                pos,
            ) && err.message.contains("ambiguous")
                && let Some(sig) = self.find_method_in_class(sname, op_str)
            {
                let _ = self.instantiate_pending_method(&sig.mangled_name);
                return Some(sig.return_type.clone());
            }
        }
        None
    }

    /// Whether a free binary candidate binds both operands without a
    /// conversion on the right and with at most a derived-to-base binding
    /// on the left.
    fn free_binds_exactish(&self, sig: &FunctionSig, clean_lty: &Type, clean_rty: &Type) -> bool {
        if sig.param_types.len() != 2
            || sig.param_types[1]
                .strip_reference()
                .strip_const()
                .decay_array()
                != clean_rty.decay_array()
        {
            return false;
        }
        let param0 = sig.param_types[0].strip_reference().strip_const();
        if param0 == clean_lty
            || matches!((param0, clean_lty), (Type::Struct(p), Type::Struct(l))
                if QualifiedName::new(p).matches(QualifiedName::new(l)))
        {
            return true;
        }
        let (Type::Struct(base), Type::Struct(derived)) = (param0, clean_lty) else {
            return false;
        };
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![derived.clone()];
        while let Some(name) = stack.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            let alt = QualifiedName::new(&name).alternate().into_owned();
            let Some(layout) = self
                .struct_layouts
                .get(&name)
                .or_else(|| self.struct_layouts.get(&alt))
            else {
                continue;
            };
            for parent in &layout.base_classes {
                if QualifiedName::new(parent).matches(QualifiedName::new(base)) {
                    return true;
                }
                stack.push(parent.clone());
            }
        }
        false
    }

    fn resolve_member_binary_type(
        &mut self,
        op_str: &str,
        lty: &Type,
        rty: &Type,
        clean_lty: &Type,
        call_args: Option<&[Expr]>,
    ) -> Option<(Type, bool)> {
        let Type::Struct(sname) = clean_lty else {
            return None;
        };
        let operands_dependent =
            crate::sema::templates::classes::nested_lookup::type_is_dependent(lty)
                || crate::sema::templates::classes::nested_lookup::type_is_dependent(rty);
        if operands_dependent && let Some(sig) = self.find_method_in_class(sname, op_str) {
            let _ = self.instantiate_pending_method(&sig.mangled_name);
            let exact = Self::member_call_params(&sig).0.first().is_some_and(|p| {
                p.strip_reference().strip_const().decay_array()
                    == rty.strip_reference().strip_const().decay_array()
            });
            return Some((sig.return_type.clone(), exact));
        }
        let receiver = (
            crate::sema::classes::receiver::receiver_is_const_type(lty),
            lty.is_lvalue_reference(),
        );
        let pos = ExprPos::new(self.current_line, self.current_col);
        let member_arg_exprs = call_args.map(|a| &a[a.len().saturating_sub(1)..]);
        // Even when sema's ranking ties (ambiguous), instantiate the
        // best-scoring overload so codegen's re-resolution finds its body.
        if let Ok(Some((sig, _))) = self.select_member_overload_scored(
            (sname, op_str),
            receiver,
            std::slice::from_ref(rty),
            member_arg_exprs,
            pos,
        ) {
            let _ = self.instantiate_pending_method(&sig.mangled_name);
        } else if let Ok(Some(sig)) = self.best_member_overload_tolerant(
            (sname, op_str),
            receiver,
            std::slice::from_ref(rty),
            member_arg_exprs,
            pos,
        ) {
            let _ = self.instantiate_pending_method(&sig.mangled_name);
        }
        self.select_member_overload(
            (sname, op_str),
            receiver,
            std::slice::from_ref(rty),
            member_arg_exprs,
            pos,
        )
        .ok()
        .flatten()
        .and_then(|sig| {
            if let Some(args) = member_arg_exprs {
                let (params, _) = Self::member_call_params(&sig);
                self.ensure_copy_init_constructors(params, args, std::slice::from_ref(rty), pos)
                    .ok()?;
            }
            let _ = self.instantiate_pending_method(&sig.mangled_name);
            let exact = Self::member_call_params(&sig).0.first().is_some_and(|p| {
                p.strip_reference().strip_const().decay_array()
                    == rty.strip_reference().strip_const().decay_array()
            });
            Some((sig.return_type, exact))
        })
    }
}

fn apply_binary_conversions(
    sema: &mut Sema,
    op: BinaryOp,
    left: (&mut Expr, &mut Type),
    right: (&mut Expr, &mut Type),
    pos: ExprPos,
) -> Result<(), CompileError> {
    let (base, lty) = left;
    let (right, rty) = right;
    let clean_lty = lty.strip_reference().strip_const().clone();
    let clean_rty = rty.strip_reference().strip_const().clone();
    let has_overload = op.op_name().is_some_and(|op_str| {
        let args = [lty.clone(), rty.clone()];
        if let Type::Struct(sname) = &clean_lty
            && sema.find_method_in_class(sname, op_str).is_some()
        {
            return true;
        }
        let enum_involved =
            matches!(clean_lty, Type::Enum(_)) || matches!(clean_rty, Type::Enum(_));
        sema.find_call_candidates(op_str, &args, false)
            .is_some_and(|sigs| {
                sigs.iter().any(|sig| {
                    (!enum_involved
                        || (sig.param_types.len() == 2
                            && *sig.param_types[0].strip_reference().strip_const() == clean_lty
                            && *sig.param_types[1].strip_reference().strip_const() == clean_rty))
                        && sema.score_call_candidate(sig, &args, None).is_ok()
                })
            })
    });
    if has_overload || op == BinaryOp::Comma {
        return Ok(());
    }
    if let Type::Struct(ref sname) = clean_lty
        && !matches!(clean_rty, Type::Struct(_))
    {
        let is_const = lty.strip_reference().is_const();
        if let Some(sig) = sema.find_conversion_to(sname, &clean_rty, is_const) {
            sema.wrap_conversion_call(base, &sig, pos)?;
            *lty = sig.return_type.strip_reference().clone();
        }
    }
    if let Type::Struct(ref sname) = clean_rty
        && !matches!(clean_lty, Type::Struct(_))
    {
        let is_const = rty.strip_reference().is_const();
        if let Some(sig) = sema.find_conversion_to(sname, &clean_lty, is_const) {
            sema.wrap_conversion_call(right, &sig, pos)?;
            *rty = sig.return_type.strip_reference().clone();
        }
    }
    if matches!(
        op,
        BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
    ) && let (Type::Struct(ls), Type::Struct(rs)) = (&clean_lty, &clean_rty)
    {
        let lc = sema.find_conversion_to(ls, &Type::Bool, lty.strip_reference().is_const());
        let rc = sema.find_conversion_to(rs, &Type::Bool, rty.strip_reference().is_const());
        if let Some(conv) = lc {
            sema.wrap_conversion_call(base, &conv, pos)?;
            *lty = Type::Bool;
        }
        if let Some(conv) = rc {
            sema.wrap_conversion_call(right, &conv, pos)?;
            *rty = Type::Bool;
        }
    }
    Ok(())
}
