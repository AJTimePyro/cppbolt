//! Pointer-to-member lowering.

use super::PmfInvokeSite;
use super::operands::PmfSlots;
use crate::codegen::*;
use crate::sema::VirtualKey;

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn compile_member_pointer_lvalue(
        &mut self,
        left: &Expr,
        right: &Expr,
        is_arrow: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if is_arrow {
            self.compile_expr(left, ctx, code)?;
        } else {
            self.compile_lvalue_addr(left, ctx, code)?;
        }
        self.emit_member_pointer_receiver_adjustment(left, right, is_arrow, ctx, code);
        self.compile_expr(right, ctx, code)?;
        code.push(OP_I32_ADD);
        Ok(())
    }

    /// Emits a member-function pointer for one exact overload.
    /// Resolves a member function to an indirect-call table index, registering
    /// one if the candidate pass missed it (e.g. template specializations).
    /// A failed lookup is an error, never a silent use of table index zero.
    fn member_function_table_index(&mut self, mangled: &str) -> Result<u32, CompileError> {
        if let Some(idx) = self.func_table_indices.get(mangled).copied() {
            return Ok(idx);
        }
        let fn_idx = self.func_indices.get(mangled).copied().ok_or_else(|| {
            CompileError::new(
                format!(
                    "cannot resolve member function pointer target '{}'",
                    mangled
                ),
                0,
                0,
            )
        })?;
        let idx = self.vtable_func_indices.len() as u32;
        self.vtable_func_indices.push(fn_idx);
        self.func_table_indices.insert(mangled.to_string(), idx);
        Ok(idx)
    }

    /// The vptr offset within its owning subobject when the slot's table
    /// owner is a virtual base of `class_name` (standalone offsets differ
    /// from complete-object offsets there).
    fn virtual_slot_inner_adj(
        &self,
        class_name: &str,
        sig: &FunctionSig,
        vptr_offset: usize,
    ) -> Option<i64> {
        let key = crate::sema::VirtualKey::from_sig(sig);
        let layout = self.sema.struct_layouts.get(class_name)?;
        let table = layout
            .vtables
            .iter()
            .find(|t| t.slots.iter().any(|s| !s.is_deleting_dtor && s.key == key))?;
        if !layout.virtual_bases.contains(&table.owner) {
            return None;
        }
        let standalone = layout
            .virtual_base_offsets
            .iter()
            .find(|(n, _)| n == &table.owner)
            .map(|(_, o)| *o)?;
        Some((vptr_offset - standalone) as i64)
    }

    fn emit_member_function_pointer(
        &mut self,
        class_name: &str,
        sig: &FunctionSig,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        // A virtual member is reached through the vptr of the subobject that
        // owns its slot. That subobject's offset within `class_name` becomes
        // the pointer's `this` adjustment; the vtable entry then performs the
        // final-overrider adjustment at the call site.
        let key = VirtualKey::from_sig(sig);
        let vslot = self.sema.struct_layouts.get(class_name).and_then(|l| {
            l.vtables.iter().find_map(|t| {
                t.slots
                    .iter()
                    .position(|s| !s.is_deleting_dtor && s.key == key)
                    .map(|idx| (idx, t.vptr_offset))
            })
        });
        let (ptr, adj) = if let Some((slot_idx, vptr_offset)) = vslot {
            // When the slot's table lives in a virtual base of the named
            // class, the adjustment is the vptr offset within that
            // subobject; the receiver adjustment reaches it dynamically.
            let adj = self
                .virtual_slot_inner_adj(class_name, sig, vptr_offset)
                .unwrap_or(vptr_offset as i64);
            ((((slot_idx as i64) << 1) | 1), adj)
        } else {
            let table_idx = self.member_function_table_index(&sig.mangled_name)?;
            let mut this_adjustment = 0i64;
            if let Some(first_param) = sig.param_types.first()
                && let Some(this_struct) = first_param.strip_reference().deref_type()
                && let Type::Struct(decl_class) = this_struct.strip_const()
                && decl_class != class_name
                && !self
                    .sema
                    .struct_layouts
                    .get(class_name)
                    .is_some_and(|l| l.virtual_bases.contains(decl_class))
                && let Some(off) = self.sema.base_subobject_offset(class_name, decl_class)
            {
                this_adjustment = off as i64;
            }
            ((table_idx as i64) << 1, this_adjustment)
        };
        let val = (adj << 32) | (ptr & 0xFFFFFFFF);
        code.push(OP_I64_CONST);
        write_i64(code, val);
        Ok(true)
    }

    pub(in crate::codegen) fn try_compile_member_pointer_addrof(
        &mut self,
        name: &str,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        if let Some((class_raw, mangled)) = decode_member_pointer_name(name)
            && let Some(sig) = self.sema.functions.get(mangled).and_then(|v| v.first())
        {
            let class_part = class_raw.strip_prefix("::").unwrap_or(class_raw);
            let class_name = self.sema.resolve_alias_in_qualified_name(class_part);
            return self.emit_member_function_pointer(&class_name, sig, code);
        }

        let Some((class_raw, member_name)) = name.rsplit_once("::") else {
            return Ok(false);
        };
        let class_part = class_raw.strip_prefix("::").unwrap_or(class_raw);
        let class_name = self.sema.resolve_alias_in_qualified_name(class_part);

        if let Some(fld) = self.sema.find_field_in_class(&class_name, member_name) {
            // Descriptors are relative to the declaring class (the member
            // pointer's class); a field found through a derived class is
            // re-based on its owner.
            let offset =
                match self.sema.field_declaring_owner(&class_name, member_name) {
                    Some(owner) if owner != class_name => self
                        .sema
                        .find_field_in_class(&owner, member_name)
                        .map(|f| f.offset)
                        .unwrap_or(fld.offset),
                    _ => fld.offset,
                };
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            return Ok(true);
        }

        if let Some(sig) = self.sema.find_method_in_class(&class_name, member_name)
            && !sig.is_static
        {
            return self.emit_member_function_pointer(&class_name, &sig, code);
        }

        Ok(false)
    }

    pub(in crate::codegen) fn compile_member_pointer_eq_ne(
        &mut self,
        cmp: MemberPointerCmp<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let MemberPointerCmp {
            op,
            lty,
            rty,
            left,
            right,
        } = cmp;
        let mptr_ty = if matches!(lty.strip_const(), Type::MemberPointer { .. }) {
            lty.strip_const()
        } else {
            rty.strip_const()
        };
        let is_func = match mptr_ty {
            Type::MemberPointer { member_type, .. } => {
                matches!(member_type.strip_const(), Type::Function { .. })
            }
            _ => false,
        };

        if let Some(left) = left {
            self.compile_expr(left, ctx, code)?;
            Self::normalize_member_pointer_operand(
                lty,
                is_func,
                Sema::is_null_pointer_constant(left),
                code,
            );
        }
        self.compile_expr(right, ctx, code)?;
        Self::normalize_member_pointer_operand(
            rty,
            is_func,
            Sema::is_null_pointer_constant(right),
            code,
        );

        if is_func {
            code.push(if *op == BinaryOp::Eq {
                OP_I64_EQ
            } else {
                OP_I64_NE
            });
        } else {
            code.push(if *op == BinaryOp::Eq {
                OP_I32_EQ
            } else {
                OP_I32_NE
            });
        }
        Ok(())
    }

    pub(in crate::codegen) fn emit_pmf_target(
        &mut self,
        right: &Expr,
        slots: PmfSlots,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let PmfSlots {
            this: this_slot,
            fn_slot,
            ret_adjust: ret_adjust_slot,
        } = slots;
        self.compile_expr(right, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch_i64);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, this_slot);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch_i64);
        code.push(OP_I64_CONST);
        write_i64(code, 32);
        code.push(OP_I64_SHR_S);
        code.push(OP_I32_WRAP_I64);
        code.push(OP_I32_ADD);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, this_slot);

        self.emit_pmf_resolve_fn_slot(this_slot, fn_slot, ret_adjust_slot, ctx, code);
        Ok(())
    }
    /// Pushes the address of the current PMF's 8-byte vtable entry. The vptr
    /// is expected in `scratch2`; the slot comes from the PMF's low bits.
    fn emit_pmf_entry_address(ctx: &FunctionContext, code: &mut Vec<u8>) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        Self::emit_pmf_slot_index(ctx, code);
        code.push(OP_I32_CONST);
        write_i32(code, 12);
        code.push(OP_I32_MUL);
        code.push(OP_I32_ADD);
    }

    fn emit_pmf_slot_index(ctx: &FunctionContext, code: &mut Vec<u8>) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch_i64);
        code.push(OP_I32_WRAP_I64);
        code.push(OP_I32_CONST);
        write_i32(code, 1);
        code.push(OP_I32_SHR_U);
    }

    fn emit_pmf_resolve_fn_slot(
        &mut self,
        this_slot: u32,
        fn_slot: u32,
        ret_adjust_slot: u32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch_i64);
        code.push(OP_I32_WRAP_I64);
        code.push(OP_I32_CONST);
        write_i32(code, 1);
        code.push(OP_I32_AND);
        code.push(OP_IF);
        code.push(TYPE_I32);
        self.emit_pmf_virtual_entry(this_slot, ret_adjust_slot, ctx, code);
        code.push(OP_ELSE);
        Self::emit_pmf_slot_index(ctx, code);
        code.push(OP_END);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, fn_slot);
    }

    /// Emits the virtual branch: resolves the function index and applies the
    /// entry's `this` adjustment, leaving the function index on the stack.
    fn emit_pmf_virtual_entry(
        &mut self,
        this_slot: u32,
        ret_adjust_slot: u32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, this_slot);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2);
        Self::emit_pmf_entry_address(ctx, code);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        // entry[1]: this adjustment.
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, this_slot);
        Self::emit_pmf_entry_address(ctx, code);
        code.push(OP_I32_CONST);
        write_i32(code, 4);
        code.push(OP_I32_ADD);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);

        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch1);

        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, this_slot);
        // entry[2]: covariant-return adjustment for after the call.
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        Self::emit_pmf_entry_address(ctx, code);
        code.push(OP_I32_CONST);
        write_i32(code, 8);
        code.push(OP_I32_ADD);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, ret_adjust_slot);
    }

    pub(in crate::codegen) fn emit_pmf_invocation(
        &mut self,
        site: PmfInvokeSite<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let PmfInvokeSite {
            this_slot,
            fn_slot,
            ret_adjust_slot,
            args,
            param_types,
            ret_ty,
        } = site;

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, this_slot);

        for (i, a) in args.iter().enumerate() {
            let aty = self.get_expr_type(a, ctx);
            let pty = param_types.get(i);
            if pty.map(|p| p.is_reference()).unwrap_or(false) {
                self.compile_lvalue_addr(a, ctx, code)?;
            } else {
                self.compile_expr(a, ctx, code)?;
                if let Some(pty) = pty {
                    self.emit_conversion(&aty, pty, code);
                }
            }
        }

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, fn_slot);

        let mut params_wasm = vec![TYPE_I32];
        for pty in param_types {
            params_wasm.push(crate::codegen::calls::abi::wasm_value_type(pty));
        }
        let results_wasm = crate::codegen::calls::abi::wasm_result_types(ret_ty);
        let type_idx = self.module.add_type(params_wasm, results_wasm);

        code.push(OP_CALL_INDIRECT);
        write_u32(code, type_idx);
        code.push(0);
        if matches!(ret_ty.strip_const(), Type::Pointer(_) | Type::Reference(_)) {
            crate::codegen::calls::abi::emit_return_adjustment(ret_adjust_slot, ctx, code);
        }

        self.register_returned_struct_temp(ret_ty, ctx, code)?;
        Ok(())
    }
}
