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
    ) -> Option<(usize, i64)> {
        let key = crate::sema::VirtualKey::from_sig(self.sema, sig);
        let layout = self.sema.struct_layouts.get(class_name)?;
        let table = layout
            .vtables
            .iter()
            .find(|t| t.slots.iter().any(|s| !s.is_deleting_dtor && s.key == key))?;
        let idx = layout
            .virtual_bases
            .iter()
            .position(|vb| vb == &table.owner)?;
        let standalone = layout
            .virtual_base_offsets
            .iter()
            .find(|(n, _)| n == &table.owner)
            .map(|(_, o)| *o)?;
        Some((idx, (vptr_offset - standalone) as i64))
    }

    /// Registry encoding base: `adj = -(4097 + decl_id)` marks a descriptor
    /// whose slot lives in a dropped (cell-colliding) table owned by the
    /// class with this `struct_order` index. No collision with the
    /// virtual-base-owner range `-(idx)-1`, null (0), or byte offsets.
    pub(in crate::codegen) fn pmf_decl_id(&self, owner: &str) -> Option<i64> {
        self.sema
            .struct_order
            .iter()
            .position(|n| QualifiedName::new(n).matches(QualifiedName::new(owner)))
            .map(|i| i as i64)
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
        let key = VirtualKey::from_sig(self.sema, sig);
        let vslot = self.sema.struct_layouts.get(class_name).and_then(|l| {
            l.vtables.iter().find_map(|t| {
                t.slots
                    .iter()
                    .position(|s| !s.is_deleting_dtor && s.key == key)
                    .map(|idx| (idx, t.vptr_offset))
            })
        });
        let dropped_slot = if vslot.is_none() {
            self.sema.struct_layouts.get(class_name).and_then(|l| {
                l.dropped_vtables.iter().find_map(|t| {
                    t.slots
                        .iter()
                        .position(|s| !s.is_deleting_dtor && s.key == key)
                        .and_then(|idx| self.pmf_decl_id(&t.owner).map(|decl_id| (idx, decl_id)))
                })
            })
        } else {
            None
        };
        let (ptr, adj) = if let Some((slot_idx, vptr_offset)) = vslot {
            // When the slot's table lives in a virtual base of the named
            // class, the adjustment is the vptr offset within that
            // subobject; the receiver adjustment reaches it dynamically.
            let adj = match self.virtual_slot_inner_adj(class_name, sig, vptr_offset) {
                Some((idx, _inner)) => -(idx as i64) - 1,
                None => vptr_offset as i64,
            };
            ((((slot_idx as i64) << 1) | 1), adj)
        } else if let Some((slot_idx, decl_id)) = dropped_slot {
            // Slot lives in a dropped table: encode the declaring class so
            // apply routes through the PMF registry.
            (((slot_idx as i64) << 1) | 1, -(4097 + decl_id))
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
            let offset = match self.sema.field_declaring_owner(&class_name, member_name) {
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

        // Mixed-class comparisons convert the base-class operand to the
        // derived class's member-pointer type first ([expr.eq] via
        // [conv.mem]); comparing raw descriptors would miss the offset
        // the conversion folds in.
        let (lclass, rclass) = match (lty.strip_const(), rty.strip_const()) {
            (
                Type::MemberPointer { class_name: l, .. },
                Type::MemberPointer { class_name: r, .. },
            ) => (Some(l.clone()), Some(r.clone())),
            _ => (None, None),
        };
        let convert_left = match (&lclass, &rclass) {
            (Some(l), Some(r)) if l != r => self
                .sema
                .base_subobject_offset(r, l)
                .is_some()
                .then_some((l.clone(), r.clone())),
            _ => None,
        };
        let convert_right = match (&lclass, &rclass) {
            (Some(l), Some(r)) if l != r && convert_left.is_none() => self
                .sema
                .base_subobject_offset(l, r)
                .is_some()
                .then_some((r.clone(), l.clone())),
            _ => None,
        };

        if let Some(left) = left {
            self.compile_expr(left, ctx, code)?;
            Self::normalize_member_pointer_operand(
                lty,
                is_func,
                Sema::is_null_pointer_constant(left),
                code,
            );
            if convert_left.is_some() {
                self.emit_conversion(lty, rty, code);
            }
        }
        self.compile_expr(right, ctx, code)?;
        Self::normalize_member_pointer_operand(
            rty,
            is_func,
            Sema::is_null_pointer_constant(right),
            code,
        );
        if convert_right.is_some() {
            self.emit_conversion(rty, lty, code);
        }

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

        // A negative adj encodes a virtual-base slot owner (see formation):
        // reach that subobject dynamically through the vbptr, then add the
        // inner vptr offset recomputed from the pm class's layout. A
        // non-negative adj is the plain static adjustment.
        let adj_slot = ctx.alloc_frame(4, 4)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch_i64);
        code.push(OP_I64_CONST);
        write_i64(code, 32);
        code.push(OP_I64_SHR_S);
        code.push(OP_I32_WRAP_I64);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, adj_slot);

        let pm_class = match self
            .get_expr_type(right, ctx)
            .strip_reference()
            .strip_const()
        {
            Type::MemberPointer { class_name, .. } => Some(class_name.clone()),
            _ => None,
        };
        let virtual_owners: Vec<(usize, String, usize)> = pm_class
            .as_deref()
            .and_then(|cls| self.sema.struct_layouts.get(cls))
            .map(|layout| {
                layout
                    .virtual_bases
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, vb)| {
                        // The shared vptr sits in the owner subobject at
                        // the owner's own primary-table offset, whatever
                        // the pm class's layout calls the owning table.
                        let inner = self
                            .sema
                            .struct_layouts
                            .get(vb)?
                            .vtables
                            .first()
                            .map(|t| t.vptr_offset)?;
                        Some((idx, vb.clone(), inner))
                    })
                    .collect()
            })
            .unwrap_or_default();

        // Registry descriptors (adj <= -4097): reach the primary vptr cell
        // dynamically from the pm-class pointer (direct-dispatch logic),
        // resolve the dropped table by (loaded primary vptr, decl_id),
        // and dispatch through it with the table preloaded. A registry
        // miss (standalone object) falls back to the loaded primary vptr.
        let registry_helper = self
            .func_indices
            .get("__cppbolt_pmf_registry_lookup")
            .copied();
        let primary_cell = pm_class.as_deref().and_then(|cls| {
            let layout = self.sema.struct_layouts.get(cls)?;
            let primary = layout.vtables.first()?;
            let virtual_owner = layout.virtual_bases.contains(&primary.owner).then(|| {
                let standalone = layout
                    .virtual_base_offsets
                    .iter()
                    .find(|(n, _)| n == &primary.owner)
                    .map(|(_, o)| *o as u32)
                    .unwrap_or(0);
                (
                    primary.owner.clone(),
                    primary.vptr_offset as u32 - standalone,
                )
            });
            Some((cls.to_string(), primary.vptr_offset as u32, virtual_owner))
        });
        let use_registry =
            registry_helper.is_some() && primary_cell.is_some() && self.pmf_registry_count > 0;
        if use_registry {
            let (pm_name, primary_vptr_offset, primary_virtual) =
                primary_cell.clone().expect("checked by use_registry");
            let helper_idx = registry_helper.expect("checked by use_registry");
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, adj_slot);
            code.push(OP_I32_CONST);
            write_i32(code, -4097);
            code.push(OP_I32_LE_S);
            code.push(OP_IF);
            code.push(0x40);
            // this_slot := primary vptr cell address.
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, this_slot);
            if let Some((owner, inner)) = &primary_virtual {
                self.emit_base_adjustment(
                    &Type::Struct(owner.clone()),
                    &Type::Struct(pm_name.clone()),
                    code,
                );
                if *inner != 0 {
                    code.push(OP_I32_CONST);
                    write_i32(code, *inner as i32);
                    code.push(OP_I32_ADD);
                }
            } else if primary_vptr_offset != 0 {
                code.push(OP_I32_CONST);
                write_i32(code, primary_vptr_offset as i32);
                code.push(OP_I32_ADD);
            }
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, this_slot);
            // scratch2 := primary vptr; then helper lookup.
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, 0);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch2);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch2);
            code.push(OP_I32_CONST);
            write_i32(code, 0);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, adj_slot);
            code.push(OP_I32_SUB);
            code.push(OP_I32_CONST);
            write_i32(code, 4097);
            code.push(OP_I32_SUB);
            code.push(OP_I32_CONST);
            write_i32(code, self.pmf_registry_addr as i32);
            code.push(OP_I32_CONST);
            write_i32(code, self.pmf_registry_count as i32);
            code.push(OP_CALL);
            write_u32(code, helper_idx);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_EQZ);
            code.push(OP_IF);
            code.push(0x40);
            code.push(OP_ELSE);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch2);
            code.push(OP_END);
            self.emit_pmf_resolve_fn_slot(this_slot, fn_slot, ret_adjust_slot, ctx, code, true);
            code.push(OP_ELSE);
        }

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, adj_slot);
        code.push(OP_I32_CONST);
        write_i32(code, 0);
        code.push(OP_I32_LT_S);
        code.push(OP_IF);
        code.push(0x40);
        for (idx, owner, inner) in &virtual_owners {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, adj_slot);
            code.push(OP_I32_CONST);
            write_i32(code, -((*idx as i32) + 1));
            code.push(OP_I32_EQ);
            code.push(OP_IF);
            code.push(0x40);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, this_slot);
            let Some(pm_name) = &pm_class else { continue };
            self.emit_base_adjustment(
                &Type::Struct(owner.clone()),
                &Type::Struct(pm_name.clone()),
                code,
            );
            if *inner != 0 {
                code.push(OP_I32_CONST);
                write_i32(code, *inner as i32);
                code.push(OP_I32_ADD);
            }
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, this_slot);
            code.push(OP_END);
        }
        // The loaded primary table may be a derived complete object's:
        // consult the registry by (primary, pm-class decl id) so a slot
        // from this class's dropped table resolves there. A miss keeps
        // the loaded primary table (standalone object), exactly what the
        // non-preloaded path would load.
        let vb_decl_id = pm_class.as_deref().and_then(|c| self.pmf_decl_id(c));
        match (registry_helper, vb_decl_id) {
            (Some(helper), Some(decl_id))
                if primary_cell.is_some() && self.pmf_registry_count > 0 =>
            {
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
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.scratch2);
                code.push(OP_I32_CONST);
                write_i32(code, decl_id as i32);
                code.push(OP_I32_CONST);
                write_i32(code, self.pmf_registry_addr as i32);
                code.push(OP_I32_CONST);
                write_i32(code, self.pmf_registry_count as i32);
                code.push(OP_CALL);
                write_u32(code, helper);
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch1);
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.scratch1);
                code.push(OP_I32_EQZ);
                code.push(OP_IF);
                code.push(0x40);
                code.push(OP_ELSE);
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.scratch1);
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch2);
                code.push(OP_END);
                self.emit_pmf_resolve_fn_slot(this_slot, fn_slot, ret_adjust_slot, ctx, code, true);
            }
            _ => {
                self.emit_pmf_resolve_fn_slot(
                    this_slot,
                    fn_slot,
                    ret_adjust_slot,
                    ctx,
                    code,
                    false,
                );
            }
        }
        code.push(OP_ELSE);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, this_slot);
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, adj_slot);
        code.push(OP_I32_ADD);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, this_slot);
        self.emit_pmf_resolve_fn_slot(this_slot, fn_slot, ret_adjust_slot, ctx, code, false);
        code.push(OP_END);

        if use_registry {
            code.push(OP_END);
        }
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
        table_preloaded: bool,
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
        self.emit_pmf_virtual_entry(this_slot, ret_adjust_slot, ctx, code, table_preloaded);
        code.push(OP_ELSE);
        Self::emit_pmf_slot_index(ctx, code);
        code.push(OP_END);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, fn_slot);
    }

    /// Emits the virtual branch: resolves the function index and applies the
    /// entry's `this` adjustment, leaving the function index on the stack.
    /// With `table_preloaded`, `scratch2` already holds the table address
    /// (registry resolution) and `this_slot` holds its vptr cell address.
    fn emit_pmf_virtual_entry(
        &mut self,
        this_slot: u32,
        ret_adjust_slot: u32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
        table_preloaded: bool,
    ) {
        if !table_preloaded {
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
        }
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
