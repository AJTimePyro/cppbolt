//! Additional array lowering helpers.

use super::emit_context::{ArrayFailureDelete, ArrayNewSetup, ArrayPlacementDelete};
use super::*;

impl<'a> Codegen<'a> {
    pub(super) fn emit_array_placement_delete(
        &mut self,
        delete: &ArrayPlacementDelete,
        base_slot: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        Self::emit_slot_load(base_slot, ctx.fp_local, code);
        if let Some(align) = delete.alignment {
            code.push(OP_I32_CONST);
            write_i32(code, align);
        }
        let before = ctx.temp_objects.len();
        for (slot, ty) in &delete.args {
            self.emit_saved_argument(*slot, ty, ctx, code)?;
        }
        self.deactivate_byval_arguments((before..ctx.temp_objects.len()).collect(), ctx, code);
        code.push(OP_CALL);
        write_u32(code, delete.index);
        // These parameter copies are created only on the exception path.
        for (_, slot, _, _) in ctx.temp_objects.drain(before..) {
            Self::emit_slot_load(slot, ctx.fp_local, code);
            code.push(OP_CALL);
            write_u32(code, self.func_indices["free"]);
        }
        Ok(())
    }

    pub(super) fn emit_selected_array_placement(
        &mut self,
        ty: &Type,
        input: ArrayNewSetup,
        (index, sig, args): (u32, &FunctionSig, &[Expr]),
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<ArrayFailureDelete, CompileError> {
        let offset = sig
            .param_types
            .len()
            .checked_sub(args.len())
            .ok_or_else(|| self.internal_error("array allocation argument count mismatch"))?;
        let alignment = (offset == 2).then_some(input.align);
        if let Some(align) = alignment {
            code.push(OP_I32_CONST);
            write_i32(code, align);
        }
        let delete = if matches!(ty.strip_const(), Type::Struct(_)) {
            self.sema
                .resolve_array_placement_delete(ty, input.is_global, sig)
        } else {
            None
        };
        let delete_index = delete
            .as_ref()
            .and_then(|sig| self.func_indices.get(&sig.mangled_name).copied());
        let saved_args = if delete_index.is_some() {
            self.array_placement_argument_slots(args, &sig.param_types[offset..], ctx)?
        } else {
            None
        };
        self.compile_call_arguments(
            args,
            (&sig.param_types, offset),
            saved_args.as_deref().unwrap_or(&[]),
            ctx,
            code,
        )?;
        code.push(OP_CALL);
        write_u32(code, index);
        Ok(match (delete_index, saved_args) {
            (Some(index), Some(saved_args)) => {
                ArrayFailureDelete::Placement(ArrayPlacementDelete {
                    index,
                    alignment,
                    args: saved_args,
                })
            }
            // The default global nothrow delete is lowered to the runtime fallback.
            (None, _)
                if input.nothrow && delete.is_some_and(|sig| sig.declaring_class.is_none()) =>
            {
                ArrayFailureDelete::Ordinary
            }
            _ => ArrayFailureDelete::None,
        })
    }

    fn array_placement_argument_slots(
        &self,
        args: &[Expr],
        params: &[Type],
        ctx: &mut FunctionContext,
    ) -> Result<Option<Vec<(u32, Type)>>, CompileError> {
        let mut saved = Vec::new();
        for (arg, param) in args.iter().zip(params) {
            let slot_ty = if let Type::Struct(name) = param.strip_const() {
                let reusable_source =
                    !self.is_expr_xvalue(arg, ctx) && self.is_struct_lvalue(arg, ctx);
                // The current ABI destroys moved or temporary parameters at callee
                // exit. Reusing these objects requires a caller-owned lifetime.
                if !reusable_source && self.lookup_struct_dtor(name).is_some() {
                    return Ok(None);
                }
                let is_const = self.get_expr_type(arg, ctx).strip_reference().is_const();
                if reusable_source && self.find_copy_constructor(name, is_const).is_some() {
                    if is_const {
                        Type::Const(Box::new(param.strip_const().clone()))
                    } else {
                        param.clone()
                    }
                } else {
                    Type::Int
                }
            } else {
                match param.to_wasm_type() {
                    Some(WasmType::I64) => Type::LongLong,
                    Some(WasmType::F32) => Type::Float,
                    Some(WasmType::F64) => Type::Double,
                    _ => Type::Int,
                }
            };
            let size = if matches!(slot_ty, Type::LongLong | Type::Double) {
                8
            } else {
                4
            };
            saved.push((ctx.alloc_frame(size, size)?, slot_ty));
        }
        Ok(Some(saved))
    }

    pub(super) fn compile_saved_placement_argument(
        &mut self,
        expr: &Expr,
        (param, (slot, ty)): (&Type, &(u32, Type)),
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<usize, CompileError> {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        let before = ctx.temp_objects.len();
        if matches!(ty.strip_const(), Type::Struct(_)) {
            // Keep the source object alive while each callee owns its parameter copy.
            let source = Type::Reference(Box::new(ty.clone()));
            self.compile_call_arg(expr, Some(&source), ctx, code)?;
            self.emit_store(&Type::Int, *slot, code);
            let before = ctx.temp_objects.len();
            self.emit_saved_argument(*slot, ty, ctx, code)?;
            return Ok(before);
        }
        self.compile_call_arg(expr, Some(param), ctx, code)?;
        self.emit_store(ty, *slot, code);
        self.emit_saved_argument(*slot, ty, ctx, code)?;
        Ok(before)
    }

    fn emit_saved_argument(
        &mut self,
        slot: u32,
        ty: &Type,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if matches!(ty.strip_const(), Type::Struct(_)) {
            let name = format!("@placement_arg_{slot}");
            ctx.var_offsets.insert(name.clone(), slot);
            ctx.var_types
                .insert(name.clone(), Type::Reference(Box::new(ty.clone())));
            let result =
                self.compile_call_arg(&Expr::Identifier(name.clone()), Some(ty), ctx, code);
            ctx.var_offsets.remove(&name);
            ctx.var_types.remove(&name);
            result
        } else {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            self.emit_load(ty, slot, code);
            Ok(())
        }
    }

    pub(super) fn emit_array_plain_zero_loop(
        &mut self,
        ty: &Type,
        slots: &ArraySlots,
        start_idx: usize,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let ArraySlots {
            elem_size,
            count_slot,
            base_slot,
            ..
        } = *slots;
        code.push(OP_I32_CONST);
        write_i32(code, start_idx as i32);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.ret_temp_i32);

        code.push(OP_BLOCK);
        code.push(0x40);
        code.push(OP_LOOP);
        code.push(0x40);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.ret_temp_i32);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, count_slot);
        code.push(OP_I32_GE_S);
        code.push(OP_BR_IF);
        write_u32(code, 1);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, base_slot);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.ret_temp_i32);
        code.push(OP_I32_CONST);
        write_i32(code, elem_size);
        code.push(OP_I32_MUL);
        code.push(OP_I32_ADD);

        self.emit_zero_value(ty, code);
        self.emit_store(ty, 0, code);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.ret_temp_i32);
        code.push(OP_I32_CONST);
        write_i32(code, 1);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.ret_temp_i32);

        code.push(OP_BR);
        write_u32(code, 0);

        code.push(OP_END);
        code.push(OP_END);
    }

    pub(super) fn compile_array_new_count(
        &mut self,
        array_size: Option<&Expr>,
        count_slot: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some(sz_expr) = array_size {
            let size_ty = self.get_expr_type(sz_expr, ctx);
            self.compile_expr(sz_expr, ctx, code)?;
            self.emit_conversion(&size_ty, &Type::UnsignedInt, code);
        } else {
            code.push(OP_I32_CONST);
            write_i32(code, 1);
        }
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2); // count
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, count_slot);

        // Reject negative element counts instead of letting the size wrap.
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        code.push(OP_I32_CONST);
        write_i32(code, 0);
        code.push(OP_I32_LT_S);
        code.push(OP_IF);
        code.push(0x40);
        self.emit_bad_array_new_length(ctx, code)?;
        code.push(OP_END);
        Ok(())
    }
}
