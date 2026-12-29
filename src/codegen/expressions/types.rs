use crate::codegen::calls::MemberAccess;
use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// The text of a wide literal initializing an array of its element type.
    pub(in crate::codegen) fn wide_string_init_text<'e>(
        init: Option<&'e Expr>,
        elem_ty: &Type,
    ) -> Option<&'e str> {
        match init {
            Some(Expr::WideStringLiteral(t)) if matches!(elem_ty.strip_const(), Type::WideChar) => {
                Some(t)
            }
            Some(Expr::U16StringLiteral(t)) if matches!(elem_ty.strip_const(), Type::Char16) => {
                Some(t)
            }
            Some(Expr::U32StringLiteral(t)) if matches!(elem_ty.strip_const(), Type::Char32) => {
                Some(t)
            }
            _ => None,
        }
    }

    /// Returns the type of a materialized expression; references decay to the
    /// referred-to type.
    ///
    /// The query is kept out of line: it is called from every lowering
    /// helper, and inlining it duplicates its code at each call site.
    #[inline(never)]
    pub fn get_expr_type(&self, expr: &Expr, ctx: &FunctionContext) -> Type {
        let ty = self.get_expr_type_raw(expr, ctx);
        ty.strip_reference().clone()
    }

    /// Returns the expression's type as written, preserving references.
    ///
    /// The query is kept out of line for the same reason as
    /// [`get_expr_type`].
    #[inline(never)]
    pub fn get_expr_type_raw(&self, expr: &Expr, ctx: &FunctionContext) -> Type {
        match expr {
            Expr::IntLiteral(_, ty) => ty.clone(),
            Expr::FloatLiteral(_, ty) => ty.clone(),
            Expr::BoolLiteral(_) => Type::Bool,
            Expr::CharLiteral(_) => Type::Char,
            Expr::WideCharLiteral(_) => Type::WideChar,
            Expr::U16CharLiteral(_) => Type::Char16,
            Expr::U32CharLiteral(_) => Type::Char32,
            Expr::StringLiteral(s) => {
                Type::Array(Box::new(Type::Const(Box::new(Type::Char))), s.len() + 1)
            }
            Expr::WideStringLiteral(s) => Type::Array(
                Box::new(Type::Const(Box::new(Type::WideChar))),
                s.chars().count() + 1,
            ),
            Expr::U16StringLiteral(s) => Type::Array(
                Box::new(Type::Const(Box::new(Type::Char16))),
                crate::ast::expr::utf16_len(s) + 1,
            ),
            Expr::U32StringLiteral(s) => Type::Array(
                Box::new(Type::Const(Box::new(Type::Char32))),
                s.chars().count() + 1,
            ),
            Expr::This => {
                if let Some(ty) = ctx.var_types.get("this") {
                    ty.clone()
                } else if let Some(cls) = &ctx.current_class {
                    Type::Pointer(Box::new(Type::Struct(cls.clone())))
                } else {
                    Type::Int
                }
            }

            Expr::TypeidType(_) | Expr::TypeidExpr(_) => Type::Reference(Box::new(Type::Const(
                Box::new(Type::Struct("std::type_info".to_string())),
            ))),
            Expr::Identifier(name) => self.type_of_identifier(name, ctx),
            Expr::Binary { .. } => self.type_of_binary_chain(expr, ctx),
            Expr::Unary { op, expr, .. } => self.type_of_unary(op, expr, ctx),
            Expr::Assign { target, value, .. } => {
                let target_ty = self.get_expr_type(target, ctx);
                if let Some((_, sig)) = self.assign_operator_sig(target, value, &target_ty, ctx) {
                    return sig.return_type;
                }
                target_ty
            }
            Expr::CompoundAssign {
                op, target, value, ..
            } => self.type_of_compound_assign(op, target, value, ctx),
            Expr::Call { callee, args, .. } => {
                if let Expr::Identifier(name) = &**callee
                    && name == "__builtin_addressof"
                    && let Some(arg) = args.first()
                {
                    let arg_ty = self.get_expr_type(arg, ctx);
                    if matches!(&arg_ty, Type::Pointer(inner) if matches!(&**inner, Type::Function { .. }))
                        && matches!(arg, Expr::Identifier(_))
                    {
                        return arg_ty;
                    }
                    return Type::Pointer(Box::new(arg_ty.strip_reference().clone()));
                }
                self.type_of_call(callee, args, ctx)
            }
            Expr::MemberAccess {
                object,
                member,
                is_arrow,
                ..
            } => self.type_of_member_access(object, member, *is_arrow, ctx),
            Expr::ArraySubscript { array, index, .. } => {
                self.type_of_array_subscript(array, index, ctx)
            }
            Expr::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                let then_ty = self.get_expr_type(then_expr, ctx);
                let else_ty = self.get_expr_type(else_expr, ctx);
                then_ty.conditional_result_type(&else_ty)
            }
            Expr::Cast { target_type, .. } => target_type.clone(),
            Expr::TypedInitList { ty, .. } => ty.clone(),
            Expr::InitializerList { .. } => Type::Void,
            Expr::New { ty, .. } => Type::Pointer(Box::new(ty.clone())),
            Expr::Delete { .. } | Expr::Throw(..) => Type::Void,
            Expr::SizeofType(..) | Expr::SizeofExpr(..) | Expr::AlignofType(..) => {
                Type::UnsignedInt
            }
            Expr::Noexcept(..) | Expr::IsEmptyType(..) => Type::Bool,
            _ => Type::Int,
        }
    }

    fn type_of_identifier(&self, name: &str, ctx: &FunctionContext) -> Type {
        if let Some(ty) = ctx.var_types.get(name) {
            ty.clone()
        } else if self.sema.enum_values.contains_key(name) {
            Type::Int
        } else if let Some(sym) = self
            .sema
            .lookup_var_in_context(name, &ctx.current_func_name)
        {
            sym.ty.clone()
        } else if let Some(cls) = &ctx.current_class
            && let Some(ty) = self
                .sema
                .find_field_in_class(cls, name)
                .map(|f| f.ty.clone())
                .or_else(|| {
                    self.sema
                        .lookup_var(&format!("{}::{}", cls, name))
                        .map(|sym| sym.ty.clone())
                })
        {
            ty
        } else if let Some(sig) = self
            .sema
            .functions
            .get(name)
            .or_else(|| self.sema.functions.get(&format!("std::{}", name)))
            .or_else(|| self.sema.functions.get(QualifiedName::new(name).plain()))
            .and_then(|sigs| sigs.first())
        {
            Type::Pointer(Box::new(Type::Function {
                return_type: Box::new(sig.return_type.clone()),
                param_types: sig.param_types.clone(),
                qualifiers: FunctionQualifiers::default(),
            }))
        } else {
            Type::Int
        }
    }

    /// Type of a left-associative binary expression, walking the operator
    /// spine iteratively so long chains do not consume stack.
    fn type_of_binary_chain(&self, expr: &Expr, ctx: &FunctionContext) -> Type {
        // Logical operators always produce `bool`; the operands do not affect
        // the result type, so stop before recursing into them.
        if let Expr::Binary { op, .. } = expr
            && matches!(op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr)
        {
            return Type::Bool;
        }
        let mut spine: Vec<(&BinaryOp, &Expr, &Expr)> = Vec::new();
        let mut cur = expr;
        while let Expr::Binary {
            op, left, right, ..
        } = cur
        {
            if matches!(op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr) {
                break;
            }
            spine.push((op, right, left));
            cur = left;
        }
        let mut lty = self.get_expr_type(cur, ctx);
        let mut result = lty.clone();
        for (i, (op, right, left)) in spine.iter().rev().enumerate() {
            let rty = self.get_expr_type(right, ctx);
            // Reuse the previous step's result to classify `left` instead of
            // cloning the sub-spine and re-walking `type_of_binary_chain` O(2^n).
            let left_arg = if i == 0 {
                (*left).clone()
            } else if self.spine_operand_lvalue(left, ctx, result.is_lvalue_reference()) {
                Expr::Identifier(String::new())
            } else {
                crate::ast::expr::zero_literal_for_type(&Type::Int)
            };
            let args = [left_arg, (*right).clone()];
            result = self.binary_result_type(op, &lty, &rty, Some(&args));
            lty = result.strip_reference().clone();
        }
        result
    }

    pub(in crate::codegen) fn binary_result_type(
        &self,
        op: &BinaryOp,
        lty: &Type,
        rty: &Type,
        args: Option<&[Expr]>,
    ) -> Type {
        if (matches!(lty.strip_const(), Type::Struct(_) | Type::Enum(_))
            || matches!(rty.strip_const(), Type::Struct(_) | Type::Enum(_)))
            && let Some(op_name) = op.op_name()
            && let Some((_, sig)) = self.binary_operator_sig(op_name, lty, rty, args)
        {
            return sig.return_type.clone();
        }
        if *op == BinaryOp::DotStar || *op == BinaryOp::ArrowStar {
            if let Type::MemberPointer { member_type, .. } = rty.strip_reference().strip_const() {
                return *member_type.clone();
            }
            return Type::Int;
        }
        if *op == BinaryOp::Comma {
            rty.clone()
        } else {
            crate::ast::types::arithmetic::builtin_binary_result_type(op, lty, rty)
        }
    }

    fn type_of_unary(&self, op: &UnaryOp, expr: &Expr, ctx: &FunctionContext) -> Type {
        let ty = self.get_expr_type(expr, ctx);
        if let Type::Struct(sname) = ty.strip_const() {
            let op_m = match op {
                UnaryOp::BitNot => Some(("operator~", 1)),
                UnaryOp::Plus => Some(("operator+", 1)),
                UnaryOp::Not => Some(("operator!", 1)),
                UnaryOp::Neg => Some(("operator-", 1)),
                UnaryOp::PreInc => Some(("operator++", 1)),
                UnaryOp::PreDec => Some(("operator--", 1)),
                UnaryOp::PostInc => Some(("operator++", 2)),
                UnaryOp::PostDec => Some(("operator--", 2)),
                _ => None,
            };
            if let Some((m, count)) = op_m {
                if let Some(sig) = self.sema.find_method_with_param_count(
                    sname,
                    m,
                    count,
                    crate::sema::receiver_is_const_type(&ty),
                ) {
                    return sig.return_type.clone();
                }
                // Free operator overloads (ADL friends included) type the
                // same way; dispatch in unary.rs uses the same lookup order.
                if let Some((_, sig)) = self.find_free_operator(m, &ty) {
                    return sig.return_type.clone();
                }
            }
        }
        match op {
            UnaryOp::Not => Type::Bool,
            UnaryOp::Deref => {
                let ty = self.get_expr_type(expr, ctx);
                if let Type::Struct(sname) = ty.strip_const().strip_reference()
                    && let Some(sig) =
                        self.sema
                            .find_method_in_class_for_receiver(sname, "operator*", false)
                {
                    sig.return_type.clone()
                } else if let Some((_, sig)) = self.find_free_operator("operator*", &ty) {
                    // A free operator* proxy result types like the member
                    // case; without this the target types as Int and
                    // assignment silently stores into the proxy temporary.
                    sig.return_type.clone()
                } else {
                    ty.deref_type().cloned().unwrap_or(Type::Int)
                }
            }
            UnaryOp::AddrOf => {
                if let Expr::Identifier(name) = expr
                    && let Some(ty) = self.type_of_member_pointer_addrof(name)
                {
                    return ty;
                }
                Type::Pointer(Box::new(
                    self.get_expr_type(expr, ctx).strip_reference().clone(),
                ))
            }
            UnaryOp::BitNot | UnaryOp::Neg | UnaryOp::Plus => {
                self.get_expr_type(expr, ctx).integer_promotion()
            }
            _ => self.get_expr_type(expr, ctx),
        }
    }

    fn type_of_compound_assign(
        &self,
        op: &BinaryOp,
        target: &Expr,
        value: &Expr,
        ctx: &FunctionContext,
    ) -> Type {
        let ty = self.get_expr_type(target, ctx);
        let val_ty = self.get_expr_type(value, ctx);
        let op_name = format!("operator{}=", op.symbol());
        if let Type::Struct(sname) = ty.strip_const()
            && let Some((_, sig)) = self.find_method(sname, &op_name, std::slice::from_ref(&val_ty))
        {
            return sig.return_type.clone();
        }
        self.get_expr_type(target, ctx)
    }

    fn type_of_call(&self, callee: &Expr, args: &[Expr], ctx: &FunctionContext) -> Type {
        match callee {
            Expr::Identifier(name) => self.type_of_named_call(name, args, ctx),
            Expr::MemberAccess {
                object,
                member,
                is_arrow,
                ..
            } => self.type_of_member_call(
                MemberAccess {
                    object,
                    member,
                    is_arrow: *is_arrow,
                },
                args,
                ctx,
            ),
            _ => {
                // Derive the result from the callee's type so every callable
                // shape (including `.*`/`->*` PMF calls) is handled the same way.
                let callee_ty = self.get_expr_type(callee, ctx);
                crate::codegen::calls::abi::callee_return_type(&callee_ty)
            }
        }
    }

    /// The result type of a call through a plain name.
    fn type_of_named_call(&self, name: &str, args: &[Expr], ctx: &FunctionContext) -> Type {
        if crate::name::is_printf(name)
            || matches!(
                name,
                "__builtin_ctzg" | "__builtin_wasm_memory_size" | "print_double" | "print_int"
            )
        {
            Type::Int
        } else if name == "__builtin_mul_overflow" {
            Type::Bool
        } else if name == "print_char" || name == "free" || name == "exit" {
            Type::Void
        } else if name == "read_char" {
            Type::Int
        } else if matches!(
            name.strip_prefix("::").unwrap_or(name),
            "operator new" | "operator new[]"
        ) {
            Type::Pointer(Box::new(Type::Void))
        } else if matches!(
            name.strip_prefix("::").unwrap_or(name),
            "operator delete" | "operator delete[]"
        ) {
            Type::Void
        } else if self.sema.struct_layouts.contains_key(name) {
            Type::Struct(name.to_string())
        } else if let Some(ty) = ctx.var_types.get(name) {
            let clean = ty.strip_reference().strip_const();
            if let Type::Pointer(inner) | Type::Reference(inner) = clean {
                if let Type::Function { return_type, .. } = &**inner {
                    (**return_type).clone()
                } else {
                    Type::Int
                }
            } else if let Type::Function { return_type, .. } = clean {
                (**return_type).clone()
            } else {
                Type::Int
            }
        } else if let Some(sym) = self.sema.global_vars.get(name) {
            if let Type::Pointer(inner) = sym.ty.strip_const() {
                if let Type::Function { return_type, .. } = &**inner {
                    (**return_type).clone()
                } else {
                    Type::Int
                }
            } else if let Type::Function { return_type, .. } = sym.ty.strip_const() {
                (**return_type).clone()
            } else {
                Type::Int
            }
        } else {
            self.type_of_unresolved_named_call(name, args, ctx)
        }
    }

    /// The result type of a call through a member access.
    fn type_of_member_call(
        &self,
        access: MemberAccess<'_>,
        args: &[Expr],
        ctx: &FunctionContext,
    ) -> Type {
        let MemberAccess {
            object,
            member,
            is_arrow,
        } = access;
        if member.starts_with('~') {
            return Type::Void;
        }
        let obj_ty = self.get_expr_type_raw(object, ctx);
        let receiver_is_lvalue = is_arrow || self.is_expr_lvalue(object, ctx);
        let (sname, receiver_const) = self.member_class_and_const(&obj_ty, is_arrow);
        let (target_class, target_member) =
            self.sema.resolve_qualified_member_target(&sname, member);
        let arg_types: Vec<Type> = args.iter().map(|a| self.get_expr_type(a, ctx)).collect();
        if let Some((_, sig)) = self.find_method_for_receiver_category(
            &target_class,
            target_member,
            &arg_types,
            Some(args),
            (receiver_const, receiver_is_lvalue),
        ) {
            sig.return_type
        } else if let Some(sig) = self.sema.find_method_in_class_for_receiver_category(
            &target_class,
            target_member,
            receiver_const,
            receiver_is_lvalue,
        ) {
            sig.return_type.clone()
        } else {
            Type::Int
        }
    }

    fn type_of_member_access(
        &self,
        object: &Expr,
        member: &str,
        is_arrow: bool,
        ctx: &FunctionContext,
    ) -> Type {
        let obj_ty = self.get_expr_type_raw(object, ctx);
        let (sname, is_target_const) = self.member_class_and_const(&obj_ty, is_arrow);
        if let Some(fld) = self.sema.find_field_in_class(&sname, member) {
            let mut ty = fld.ty;
            if is_target_const && !fld.is_mutable && !ty.is_reference() && !ty.is_const() {
                ty = Type::Const(Box::new(ty));
            }
            ty
        } else if let Some(sym) = self.sema.find_static_member_symbol(&sname, member) {
            sym.ty
        } else {
            Type::Int
        }
    }

    fn type_of_array_subscript(&self, array: &Expr, index: &Expr, ctx: &FunctionContext) -> Type {
        let arr_ty = self.get_expr_type(array, ctx);
        let clean_ty = arr_ty.strip_const();
        if let Type::Struct(sname) = clean_ty {
            let idx_ty = self.get_expr_type(index, ctx);
            let receiver_const = crate::sema::receiver_is_const_type(&arr_ty);
            if let Some((_, sig)) = self.find_method_for_receiver_category(
                sname,
                "operator[]",
                &[idx_ty],
                Some(std::slice::from_ref(index)),
                (receiver_const, self.is_expr_lvalue(array, ctx)),
            ) {
                return sig.return_type.clone();
            }
        }
        arr_ty.deref_type().cloned().unwrap_or(Type::Int)
    }

    fn type_of_member_pointer_addrof(&self, name: &str) -> Option<Type> {
        if let Some((class_raw, mangled)) = decode_member_pointer_name(name)
            && let Some(sig) = self.sema.functions.get(mangled).and_then(|v| v.first())
        {
            let class_part = class_raw.strip_prefix("::").unwrap_or(class_raw);
            let class_name = self.sema.resolve_alias_in_qualified_name(class_part);
            return Some(Type::MemberPointer {
                class_name,
                member_type: Box::new(Type::Function {
                    return_type: Box::new(sig.return_type.clone()),
                    param_types: sig.param_types.iter().skip(1).cloned().collect(),
                    qualifiers: FunctionQualifiers::default(),
                }),
            });
        }
        let (class_raw, member_name) = name.rsplit_once("::")?;
        let class_part = class_raw.strip_prefix("::").unwrap_or(class_raw);
        let class_name = self.sema.resolve_alias_in_qualified_name(class_part);

        if let Some(fld) = self.sema.find_field_in_class(&class_name, member_name) {
            // Match sema and descriptor emission: the pointer is typed by
            // the declaring class, not the class named in `&D::x`.
            let owner = self
                .sema
                .field_declaring_owner(&class_name, member_name)
                .unwrap_or(class_name);
            return Some(Type::MemberPointer {
                class_name: owner,
                member_type: Box::new(fld.ty),
            });
        }
        if let Some(sig) = self.sema.find_method_in_class(&class_name, member_name) {
            let fn_type = Type::Function {
                return_type: Box::new(sig.return_type.clone()),
                param_types: if sig.is_static {
                    sig.param_types.clone()
                } else {
                    sig.param_types.iter().skip(1).cloned().collect()
                },
                qualifiers: FunctionQualifiers::default(),
            };
            if sig.is_static {
                return Some(Type::Pointer(Box::new(fn_type)));
            }
            return Some(Type::MemberPointer {
                class_name: class_name.to_string(),
                member_type: Box::new(fn_type),
            });
        }
        None
    }
}
