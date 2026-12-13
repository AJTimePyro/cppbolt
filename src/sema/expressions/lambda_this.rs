//! `this` capture for lambda bodies written in member functions.

use super::lambdas::LambdaCaptureInfo;
use crate::sema::state::LambdaThis;
use crate::sema::*;

impl Sema {
    /// The class whose members a lambda body may name: the class enclosing the
    /// innermost lambda, or the enclosing lambda's class when nested.
    pub(super) fn enclosing_member_context(&self) -> Option<LambdaThis> {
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
    pub(super) fn names_enclosing_member(&self, class: &str, name: &str) -> bool {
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

    pub(super) fn add_this_capture(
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
