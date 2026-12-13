//! Semantic analysis and closure synthesis for C++17 lambda expressions.

use super::lambda_captures::FreeVarCollector;
use crate::collections::HashSet;
use crate::sema::declarations::program::this_param;
use crate::sema::state::LambdaThis;
use crate::sema::*;

#[derive(Default)]
struct LambdaCaptureInfo {
    fields: Vec<StructFieldDecl>,
    ctor_params: Vec<Param>,
    ctor_inits: Vec<(String, Vec<Expr>)>,
    ctor_call_args: Vec<Expr>,
    /// Set when the body reaches the enclosing class through a captured
    /// `this`, so the body is analyzed with that class in scope.
    this_context: Option<LambdaThis>,
}

impl Sema {
    pub(in crate::sema) fn analyze_lambda(
        &mut self,
        expr: &mut Expr,
    ) -> Result<Type, CompileError> {
        let Expr::Lambda {
            default_capture,
            captures,
            params,
            return_type,
            body,
            is_mutable,
            pos,
        } = expr
        else {
            return Err(crate::internal_error!(
                self.current_line,
                self.current_col,
                "unexpected expression kind"
            ));
        };

        self.lambda_counter += 1;
        let lambda_name = format!("__lambda_{}", self.lambda_counter);
        let capture_info =
            self.collect_lambda_captures(*default_capture, captures, body, params, *pos)?;

        let ctor_decl = build_lambda_ctor(&lambda_name, &capture_info, *pos);
        let mut op_decl = build_lambda_op(params, body, return_type.as_ref(), *is_mutable, *pos);

        self.register_lambda_closure(&lambda_name, &capture_info, &ctor_decl, &mut op_decl, *pos)?;

        *expr = Expr::Call {
            callee: Box::new(Expr::Identifier(lambda_name)),
            args: capture_info.ctor_call_args,
            pos: *pos,
            dependent: false,
        };
        self.analyze_call(expr)
    }

    fn register_lambda_closure(
        &mut self,
        lambda_name: &str,
        capture_info: &LambdaCaptureInfo,
        ctor_decl: &FunctionDecl,
        op_decl: &mut FunctionDecl,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        self.compute_struct_layout(RecordLayout {
            name: lambda_name,
            is_class: true,
            is_final: false,
            base_classes: &[],
            base_access: &[],
            fields: &capture_info.fields,
            methods: std::slice::from_ref(ctor_decl),
            private_members: &[],
            line: pos.line,
            col: pos.col,
            alignment: None,
        })?;

        self.register_struct_method(lambda_name, ctor_decl);
        self.analyze_lambda_operator(lambda_name, op_decl, capture_info.this_context.as_ref())?;
        self.register_struct_method(lambda_name, op_decl);

        let mut methods = vec![ctor_decl.clone(), op_decl.clone()];
        if capture_info.fields.is_empty() {
            let (invoke_decl, to_fn_ptr_decl) =
                build_lambda_fn_ptr_methods(lambda_name, op_decl, pos);
            self.register_struct_method(lambda_name, &invoke_decl);
            self.register_struct_method(lambda_name, &to_fn_ptr_decl);
            methods.push(invoke_decl);
            methods.push(to_fn_ptr_decl);
        }

        self.synthesized_decls.push(Decl::StructDecl {
            name: lambda_name.to_string(),
            is_class: true,
            is_final: false,
            base_classes: vec![],
            base_access: vec![],
            fields: capture_info.fields.clone(),
            methods,
            static_fields: vec![],
            private_members: vec![],
            nested_structs: vec![],
            static_asserts: vec![],
            friend_types: vec![],
            alignment: None,
            is_forward: false,
            line: pos.line,
            col: pos.col,
        });

        Ok(())
    }

    fn collect_lambda_captures(
        &self,
        default_capture: Option<DefaultCapture>,
        captures: &[LambdaCapture],
        body: &Stmt,
        params: &[Param],
        pos: ExprPos,
    ) -> Result<LambdaCaptureInfo, CompileError> {
        let mut info = LambdaCaptureInfo::default();
        let mut seen = HashSet::default();
        let mut wants_this = false;
        let mut copy_this = false;

        for cap in captures {
            if cap.is_pack {
                return Err(CompileError::new(
                    format!(
                        "'{}' does not refer to the name of a parameter pack",
                        cap.name
                    ),
                    pos.line,
                    pos.col,
                ));
            }
            if cap.name == "this" {
                if self.enclosing_member_context().is_none() {
                    return Err(CompileError::new(
                        "'this' cannot be captured outside of a member function",
                        pos.line,
                        pos.col,
                    ));
                }
                wants_this = true;
                copy_this = cap.by_copy;
                seen.insert(cap.name.clone());
                continue;
            }
            let Some((var_ty, _)) = self.lookup_capture_var(&cap.name) else {
                let msg = format!(
                    "variable '{}' cannot be implicitly captured in a lambda with no default capture",
                    cap.name
                );
                return Err(CompileError::new(msg, pos.line, pos.col));
            };
            self.add_capture(&mut info, &cap.name, &var_ty, cap.is_reference);
            seen.insert(cap.name.clone());
        }

        if let Some(def_cap) = default_capture {
            let is_ref = def_cap == DefaultCapture::ByReference;
            let mut locals = HashSet::default();
            let mut free_vars = Vec::new();
            let uses_this;
            {
                let mut collector = FreeVarCollector {
                    params,
                    explicit: &seen,
                    discovered: &mut free_vars,
                    uses_this: false,
                };
                collector.visit_stmt(body, &mut locals);
                uses_this = collector.uses_this;
            }
            wants_this |= uses_this;

            for var_name in free_vars {
                if let Some((var_ty, is_global)) = self.lookup_capture_var(&var_name)
                    && !is_global
                    && seen.insert(var_name.clone())
                {
                    self.add_capture(&mut info, &var_name, &var_ty, is_ref);
                } else if var_name == "this" {
                    wants_this = true;
                } else if let Some(context) = self.enclosing_member_context()
                    && self.names_enclosing_member(&context.class, &var_name)
                {
                    wants_this = true;
                }
            }
        }

        if wants_this {
            self.add_this_capture(&mut info, copy_this, pos)?;
        }

        Ok(info)
    }

    /// The class whose members a lambda body may name: the class enclosing the
    /// innermost lambda, or the enclosing lambda's class when nested.
    fn enclosing_member_context(&self) -> Option<LambdaThis> {
        if let Some(context) = self.lambda_this.last() {
            return Some(context.clone());
        }
        let class = self.current_class.as_deref()?;
        if class.starts_with("__lambda_") {
            return None;
        }
        let is_const = self.current_func_is_const;
        let mut inner = Type::Struct(class.to_string());
        if is_const {
            inner = Type::Const(Box::new(inner));
        }
        Some(LambdaThis {
            class: class.to_string(),
            capture: "__this".to_string(),
            is_copy: false,
            this_type: Type::Pointer(Box::new(inner)),
            is_const,
        })
    }

    /// Whether `name` names a member of `class` (a field, a method, or a
    /// qualified method such as `A::g`), which a lambda body reaches through
    /// the captured `this`.
    fn names_enclosing_member(&self, class: &str, name: &str) -> bool {
        if self.find_field_in_class(class, name).is_some()
            || self.find_method_in_class(class, name).is_some()
        {
            return true;
        }
        let Some((owner, member)) = name.rsplit_once("::") else {
            return false;
        };
        (owner == class || QualifiedName::new(owner).plain() == QualifiedName::new(class).plain())
            && (self.find_field_in_class(owner, member).is_some()
                || self.find_method_in_class(owner, member).is_some())
    }

    fn add_this_capture(
        &self,
        info: &mut LambdaCaptureInfo,
        by_copy: bool,
        pos: ExprPos,
    ) -> Result<(), CompileError> {
        let context = self.enclosing_member_context().ok_or_else(|| {
            CompileError::new(
                "'this' cannot be captured outside of a member function",
                pos.line,
                pos.col,
            )
        })?;
        // The object is built in the enclosing scope: there `this` is either a
        // member function's this or an outer closure's captured field.
        let source = if let Some(outer) = self.lambda_this.last() {
            Expr::MemberAccess {
                object: Box::new(Expr::Identifier("this".to_string())),
                member: outer.capture.clone(),
                is_arrow: true,
                pos,
            }
        } else if by_copy {
            Expr::Unary {
                op: UnaryOp::Deref,
                expr: Box::new(Expr::This),
                pos,
            }
        } else {
            Expr::This
        };
        let class_ty = Type::Struct(context.class.clone());
        let (field_name, field_ty, param_ty) = if by_copy {
            ("__self", class_ty.clone(), class_ty)
        } else {
            (
                "__this",
                context.this_type.clone(),
                context.this_type.clone(),
            )
        };
        let param_name = format!("__p_{}", field_name.trim_start_matches('_'));
        info.ctor_params.push(Param {
            name: param_name.clone(),
            ty: param_ty,
            default_val: None,
            is_pack: false,
        });
        info.ctor_inits
            .push((field_name.to_string(), vec![Expr::Identifier(param_name)]));
        info.ctor_call_args.push(source);
        info.fields.push((field_name.to_string(), field_ty, None));
        info.this_context = Some(LambdaThis {
            is_copy: by_copy,
            capture: field_name.to_string(),
            this_type: if by_copy {
                Type::Pointer(Box::new(Type::Struct(context.class.clone())))
            } else {
                context.this_type
            },
            ..context
        });
        Ok(())
    }

    fn lookup_capture_var(&self, name: &str) -> Option<(Type, bool)> {
        if let Some(var) = self.lookup_var(name) {
            Some((var.ty.clone(), var.is_global))
        } else if let Some(cls) = &self.current_class
            && let Some(fld) = self.find_field_in_class(cls, name)
        {
            Some((fld.ty.clone(), false))
        } else {
            None
        }
    }

    fn add_capture(
        &self,
        info: &mut LambdaCaptureInfo,
        name: &str,
        var_ty: &Type,
        is_reference: bool,
    ) {
        let (field_ty, param_ty) = if is_reference {
            let inner = var_ty.strip_reference().clone();
            let ref_ty = Type::Reference(Box::new(inner));
            (ref_ty.clone(), ref_ty)
        } else {
            let val_ty = var_ty.strip_reference().strip_const().clone();
            let p_ty = if let Type::Array(elem, _) = &val_ty {
                Type::Pointer(elem.clone())
            } else {
                val_ty.clone()
            };
            (val_ty, p_ty)
        };

        let param_name = format!("__p_{}", name);
        info.ctor_params.push(Param {
            name: param_name.clone(),
            ty: param_ty,
            default_val: None,
            is_pack: false,
        });
        info.ctor_inits
            .push((name.to_string(), vec![Expr::Identifier(param_name)]));
        info.ctor_call_args.push(Expr::Identifier(name.to_string()));
        info.fields.push((name.to_string(), field_ty, None));
    }

    fn analyze_lambda_operator(
        &mut self,
        lambda_name: &str,
        op_decl: &mut FunctionDecl,
        this_context: Option<&LambdaThis>,
    ) -> Result<(), CompileError> {
        let saved_scopes = std::mem::take(&mut self.scopes);
        let saved_class = self.current_class.take();
        let saved_func_ret = self.current_func_return_type.take();
        let saved_func_name = self.current_func_name.take();
        let saved_frame_size = self.current_frame_size;
        let saved_line = self.current_line;
        let saved_col = self.current_col;

        self.current_class = Some(lambda_name.to_string());
        if let Some(context) = this_context {
            self.lambda_this.push(context.clone());
        }

        let mut op_to_analyze = op_decl.clone();
        op_to_analyze
            .params
            .insert(0, this_param(lambda_name, op_to_analyze.is_const));

        let res = self.analyze_function(&mut op_to_analyze);

        if this_context.is_some() {
            self.lambda_this.pop();
        }
        self.scopes = saved_scopes;
        self.current_class = saved_class;
        self.current_func_return_type = saved_func_ret;
        self.current_func_name = saved_func_name;
        self.current_frame_size = saved_frame_size;
        self.current_line = saved_line;
        self.current_col = saved_col;

        res?;
        op_decl.return_type = op_to_analyze.return_type;
        op_decl.body = op_to_analyze.body;
        // Keep the resolved parameter types: the parsed form may still hold
        // unresolved template instances such as `unique_ptr<int>`.
        op_to_analyze.params.remove(0);
        op_decl.params = op_to_analyze.params;
        Ok(())
    }
}

/// The expression that `this` denotes inside a lambda body: the captured
/// pointer, or the address of the captured copy.
pub(in crate::sema) fn lambda_this_access(context: &LambdaThis, pos: ExprPos) -> Expr {
    let field = Expr::MemberAccess {
        object: Box::new(Expr::Identifier("this".to_string())),
        member: context.capture.clone(),
        is_arrow: true,
        pos,
    };
    if context.is_copy {
        Expr::Unary {
            op: UnaryOp::AddrOf,
            expr: Box::new(field),
            pos,
        }
    } else {
        field
    }
}

/// The object that names an enclosing-class member inside a lambda body:
/// `this->__this` for a captured pointer, `this->__self` for a captured copy.
pub(in crate::sema) fn lambda_member_object(context: &LambdaThis, pos: ExprPos) -> Expr {
    Expr::MemberAccess {
        object: Box::new(Expr::Identifier("this".to_string())),
        member: context.capture.clone(),
        is_arrow: true,
        pos,
    }
}

fn base_fn_decl(name: &str, pos: ExprPos) -> FunctionDecl {
    FunctionDecl {
        qualifiers: FunctionQualifiers::default(),
        noexcept_expr: None,
        substituted_noexcept_expr: None,
        name: name.to_string(),
        return_type: Type::Void,
        params: vec![],
        body: None,
        is_virtual: false,
        is_pure_virtual: false,
        is_const: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        is_static: false,
        ctor_initializers: vec![],
        template_params: vec![],
        line: pos.line,
        col: pos.col,
    }
}

fn build_lambda_ctor(name: &str, info: &LambdaCaptureInfo, pos: ExprPos) -> FunctionDecl {
    FunctionDecl {
        params: info.ctor_params.clone(),
        body: Some(Stmt::new(StmtKind::Compound(vec![]), pos.line, pos.col)),
        ctor_initializers: info.ctor_inits.clone(),
        ..base_fn_decl(name, pos)
    }
}

fn build_lambda_op(
    params: &[Param],
    body: &Stmt,
    return_type: Option<&Type>,
    is_mutable: bool,
    pos: ExprPos,
) -> FunctionDecl {
    FunctionDecl {
        return_type: return_type.cloned().unwrap_or(Type::Auto),
        params: params.to_vec(),
        body: Some(body.clone()),
        is_const: !is_mutable,
        ..base_fn_decl("operator()", pos)
    }
}

fn build_lambda_fn_ptr_methods(
    lambda_name: &str,
    op_decl: &FunctionDecl,
    pos: ExprPos,
) -> (FunctionDecl, FunctionDecl) {
    let invoke_decl = FunctionDecl {
        return_type: op_decl.return_type.clone(),
        params: op_decl.params.clone(),
        body: op_decl.body.clone(),
        is_static: true,
        ..base_fn_decl("__invoke", pos)
    };

    let fn_ptr_type = Type::Pointer(Box::new(Type::Function {
        return_type: Box::new(op_decl.return_type.clone()),
        param_types: op_decl.params.iter().map(|p| p.ty.clone()).collect(),
        qualifiers: FunctionQualifiers::default(),
    }));
    let ret_expr = Expr::Identifier(format!("{}::__invoke", lambda_name));
    let to_fn_ptr_decl = FunctionDecl {
        return_type: fn_ptr_type,
        body: Some(Stmt::new(
            StmtKind::Return(Some(ret_expr), None),
            pos.line,
            pos.col,
        )),
        is_const: true,
        ..base_fn_decl("__to_fn_ptr", pos)
    };

    (invoke_decl, to_fn_ptr_decl)
}
