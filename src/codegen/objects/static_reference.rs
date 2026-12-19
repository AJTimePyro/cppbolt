//! Reference bindings with static storage duration.
//!
//! A reference with static storage binds its referent once. A prvalue
//! initializer is materialized in static storage so the reference outlives
//! the initializing frame ([class.temporary]/6).

use crate::codegen::objects::GlobalInit;
use crate::codegen::*;

impl<'a> Codegen<'a> {
    /// Binds a reference at `target` to its referent. An lvalue or xvalue
    /// initializer names the object; a prvalue is materialized in a static
    /// slot, with its constructor and destructor registered for class types.
    pub(in crate::codegen) fn compile_static_reference_binding(
        &mut self,
        target: u32,
        referent_ty: &Type,
        init: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if self.is_expr_lvalue(init, ctx) || self.is_expr_xvalue(init, ctx) {
            self.compile_lvalue_addr(init, ctx, code)?;
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
        } else {
            let slot = self.reserve_static_storage(referent_ty);
            let global = GlobalInit {
                ty: referent_ty,
                init: &Some(init.clone()),
                offset: slot,
            };
            if let Type::Struct(sname) = referent_ty.strip_const() {
                self.compile_global_struct_init(&global, sname, ctx, code)?;
            } else {
                self.compile_global_scalar_init(&global, init, ctx, code)?;
            }
            code.push(OP_I32_CONST);
            write_i32(code, slot as i32);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
        }
        code.push(OP_I32_CONST);
        write_i32(code, target as i32);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, 0);
        Ok(())
    }

    /// Emits the guarded initializer of a static local reference.
    pub(in crate::codegen) fn compile_static_reference_init(
        &mut self,
        global: &GlobalInit<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Some(init_expr) = global.init else {
            return Ok(());
        };
        if self.is_expr_lvalue(init_expr, ctx) || self.is_expr_xvalue(init_expr, ctx) {
            self.compile_lvalue_addr(init_expr, ctx, code)?;
            let src_ty = self.get_expr_type(init_expr, ctx);
            if let (Some(target), Some(source)) = (
                global.ty.deref_type(),
                src_ty.deref_type().or(Some(&src_ty)),
            ) {
                self.emit_base_adjustment(target, source, code);
            }
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_CONST);
            write_i32(code, global.offset as i32);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, 0);
            return Ok(());
        }
        let referent = global
            .ty
            .deref_type()
            .cloned()
            .unwrap_or_else(|| global.ty.clone());
        self.compile_static_reference_binding(global.offset, &referent, init_expr, ctx, code)
    }
}
