//! Receiver adjustment for member-pointer application.

use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// Returns the offset from the receiver's class to the class named by a
    /// member pointer. Applying a `Base::*` pointer to a `Derived` object must
    /// first move the receiver to the base subobject; conversions of the
    /// pointer itself (`Base::*` to `Derived::*`) already fold that offset in,
    /// so the delta is zero in that case and cannot be applied twice.
    pub(in crate::codegen) fn member_pointer_receiver_delta(
        &self,
        left: &Expr,
        right: &Expr,
        is_arrow: bool,
        ctx: &FunctionContext,
    ) -> usize {
        let left_ty = self.get_expr_type(left, ctx);
        let clean = left_ty.strip_reference().strip_const();
        let object_ty = if is_arrow {
            match clean {
                Type::Pointer(inner) => inner.strip_reference().strip_const(),
                _ => clean,
            }
        } else {
            clean
        };
        let Type::Struct(obj_class) = object_ty else {
            return 0;
        };
        let right_ty = self.get_expr_type(right, ctx);
        let Type::MemberPointer { class_name, .. } = right_ty.strip_reference().strip_const()
        else {
            return 0;
        };
        if obj_class == class_name {
            return 0;
        }
        self.sema
            .base_subobject_offset(obj_class, class_name)
            .unwrap_or(0)
    }

    /// The (object class, member-pointer class, declaring class) triple for
    /// a member-pointer application, when both sides name classes.
    fn member_pointer_classes(
        &self,
        left: &Expr,
        right: &Expr,
        is_arrow: bool,
        ctx: &FunctionContext,
    ) -> Option<(String, String, String)> {
        let left_ty = self.get_expr_type(left, ctx);
        let clean = left_ty.strip_reference().strip_const();
        let object_ty = if is_arrow {
            match clean {
                Type::Pointer(inner) => inner.strip_reference().strip_const(),
                _ => clean,
            }
        } else {
            clean
        };
        let Type::Struct(obj_class) = object_ty else {
            return None;
        };
        let right_ty = self.get_expr_type(right, ctx);
        let Type::MemberPointer {
            class_name: pm_class,
            member_type,
        } = right_ty.strip_reference().strip_const()
        else {
            return None;
        };
        // For function pointers the declaring class is the `this` parameter
        // type; the adjustment must reach it, not only the named class.
        let decl_class = match member_type.strip_const() {
            Type::Function { param_types, .. } => param_types
                .first()
                .and_then(|p| p.deref_type())
                .and_then(|d| match d.strip_const() {
                    Type::Struct(s) => Some(s.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| pm_class.clone()),
            _ => pm_class.clone(),
        };
        Some((obj_class.clone(), pm_class.clone(), decl_class))
    }

    /// Adjusts a receiver address that is already on the stack toward the
    /// member pointer's declaring class: dynamically through the vbptr when
    /// that class is a virtual base of the object's class, statically
    /// otherwise.
    pub(in crate::codegen) fn emit_member_pointer_receiver_adjustment(
        &self,
        left: &Expr,
        right: &Expr,
        is_arrow: bool,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        if let Some((obj_class, pm_class, decl_class)) =
            self.member_pointer_classes(left, right, is_arrow, ctx)
        {
            let obj_layout = self.sema.struct_layouts.get(&obj_class);
            let target = if decl_class != pm_class
                && obj_layout.is_some_and(|l| l.virtual_bases.contains(&decl_class))
            {
                &decl_class
            } else {
                &pm_class
            };
            let target_virtual = obj_layout.is_some_and(|l| {
                l.virtual_bases
                    .iter()
                    .any(|vb| vb == target || self.sema.base_subobject_offset(vb, target).is_some())
            });
            if target_virtual {
                // Applying a member pointer through a null arrow is UB, so
                // the vbptr load needs no null guard here.
                self.emit_base_adjustment(
                    &Type::Struct(target.clone()),
                    &Type::Struct(obj_class),
                    code,
                );
                return;
            }
        }
        let delta = self.member_pointer_receiver_delta(left, right, is_arrow, ctx);
        self.emit_receiver_base_adjustment(delta, is_arrow, code);
    }

    /// Adjusts a receiver address that is already on the stack by the delta
    /// between the object's class and the member pointer's class.
    pub(in crate::codegen) fn emit_receiver_base_adjustment(
        &self,
        delta: usize,
        is_arrow: bool,
        code: &mut Vec<u8>,
    ) {
        if delta == 0 {
            return;
        }
        if is_arrow {
            self.emit_guarded_pointer_adjustment(delta, true, code);
        } else {
            code.push(OP_I32_CONST);
            write_i32(code, delta as i32);
            code.push(OP_I32_ADD);
        }
    }
}
