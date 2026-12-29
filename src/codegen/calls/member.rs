//! Lowering of member calls: `object.member(...)` and `ptr->member(...)`.

use super::abi::{emit_return_adjustment, wasm_params_from_types, wasm_result_types};
use super::{CallSite, MemberAccess};
use crate::codegen::objects::values::*;
use crate::codegen::*;
use crate::sema::VirtualKey;

impl<'a> Codegen<'a> {
    /// Lowers a member call.
    fn resolve_member_call_target<'b>(
        &self,
        sname: &str,
        member: &'b str,
        this_slot: u32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) -> (String, &'b str, bool) {
        let (target_class, target_member) =
            self.sema.resolve_qualified_member_target(sname, member);
        let is_qualified = member.contains("::") && target_member != member;
        if is_qualified {
            Self::emit_slot_load(this_slot, ctx.fp_local, code);
            self.emit_base_adjustment(
                &Type::Struct(target_class.clone()),
                &Type::Struct(sname.to_string()),
                code,
            );
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch1);
            Self::emit_slot_store(this_slot, ctx.fp_local, ctx.scratch1, code);
        }
        (target_class, target_member, is_qualified)
    }

    pub(in crate::codegen) fn compile_member_call(
        &mut self,
        access: MemberAccess<'_>,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let MemberAccess {
            object,
            member,
            is_arrow,
        } = access;
        if self.try_compile_pseudo_destructor(&access, ctx, code)? {
            return Ok(());
        }
        let arg_types: Vec<Type> = args
            .iter()
            .map(|a| self.get_expr_type_raw(a, ctx))
            .collect();
        let obj_ty = self.get_expr_type_raw(object, ctx);
        let (sname, receiver_const) = self.member_class_and_const(&obj_ty, is_arrow);

        let (this_slot, fn_slot, ret_adjust_slot) = (
            ctx.alloc_frame(4, 4)?,
            ctx.alloc_frame(4, 4)?,
            ctx.alloc_frame(4, 4)?,
        );

        // Evaluate the object once and keep its address in a frame slot;
        // argument evaluation may clobber the scratch locals.
        self.emit_member_receiver(object, is_arrow, this_slot, ctx, code)?;
        let receiver_is_lvalue = !obj_ty.is_rvalue_reference()
            && (is_arrow || obj_ty.is_reference() || object.is_lvalue());
        let (target_class, target_member, is_qualified) =
            self.resolve_member_call_target(&sname, member, this_slot, ctx, code);
        let resolved = self.find_method_for_receiver_category(
            &target_class,
            target_member,
            &arg_types,
            Some(args),
            (receiver_const, receiver_is_lvalue),
        );
        let sig_for_key = self.find_method_sig(
            &target_class,
            target_member,
            &arg_types,
            Some(args),
            (receiver_const, receiver_is_lvalue),
        );
        let virtual_slot = if is_qualified {
            None
        } else {
            sig_for_key
                .as_ref()
                .and_then(|sig| self.find_virtual_slot(&sname, member, sig))
        };
        let site = CallSite {
            // Receiver adjustment anchors on the static receiver class's
            // layout, not the declaring class's (inherited virtuals).
            class_name: &sname,
            args,
            slot_idx: 0,
            vptr_offset: 0,
            vptr_virtual_owner: None,
            registry_decl_id: None,
            this_slot,
            fn_slot,
            ret_adjust_slot,
        };

        self.dispatch_member_call(
            MemberDispatch {
                site,
                sname: &target_class,
                member: target_member,
                virtual_slot,
                resolved,
                sig_for_key,
            },
            ctx,
            code,
        )
    }

    fn dispatch_member_call(
        &mut self,
        call: MemberDispatch<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let MemberDispatch {
            site,
            sname,
            member,
            virtual_slot,
            resolved,
            sig_for_key,
        } = call;
        if let Some((slot_idx, vptr_offset, vptr_virtual_owner, registry_decl_id)) = virtual_slot {
            self.compile_member_call_virtual(
                CallSite {
                    slot_idx,
                    vptr_offset,
                    vptr_virtual_owner,
                    registry_decl_id,
                    ..site
                },
                sig_for_key.unwrap_or_else(|| default_sig_from_class(sname)),
                ctx,
                code,
            )
        } else if let Some((m_idx, sig)) = resolved {
            self.compile_member_call_direct(site, &sig, m_idx, ctx, code)
        } else {
            Err(CompileError::new(
                format!("Method '{}' not found in class '{}'", member, sname),
                self.current_line,
                self.current_col,
            ))
        }
    }

    fn find_virtual_slot(
        &self,
        sname: &str,
        member: &str,
        sig: &FunctionSig,
    ) -> Option<(usize, u32, Option<(String, u32)>, Option<i64>)> {
        let key = if member.starts_with('~') {
            VirtualKey::new("~")
        } else {
            VirtualKey::from_sig(self.sema, sig)
        };
        let layout = self.sema.struct_layouts.get(sname)?;
        let installed = layout.vtables.iter().find_map(|t| {
            t.slots
                .iter()
                .position(|s| !s.is_deleting_dtor && s.key == key)
                .map(|slot_idx| {
                    // A table whose vptr lives in a virtual base
                    // subobject is reached dynamically through the
                    // vbptr; report the owner and inner offset.
                    let virtual_owner = layout.virtual_bases.contains(&t.owner).then(|| {
                        let standalone = layout
                            .virtual_base_offsets
                            .iter()
                            .find(|(n, _)| n == &t.owner)
                            .map(|(_, o)| *o as u32)
                            .unwrap_or(0);
                        (t.owner.clone(), t.vptr_offset as u32 - standalone)
                    });
                    (slot_idx, t.vptr_offset as u32, virtual_owner)
                })
        });
        if let Some((slot_idx, vptr_offset, virtual_owner)) = installed {
            // The complete object's primary table may be a different
            // class's; the registry resolves this class's dropped table
            // by (loaded primary, decl_id of the static class).
            return Some((
                slot_idx,
                vptr_offset,
                virtual_owner,
                self.pmf_decl_id(sname),
            ));
        }
        // Dropped-table fallback: the slot lives only in a cell-colliding
        // secondary table. The shared cell offset is the dropped table's
        // (static in `sname` objects; reached dynamically when it lies
        // inside a virtual base subobject of `sname`).
        layout.dropped_vtables.iter().find_map(|t| {
            t.slots
                .iter()
                .position(|s| !s.is_deleting_dtor && s.key == key)
                .map(|slot_idx| {
                    let virtual_owner = layout.virtual_bases.iter().find_map(|vb| {
                        let voff = layout
                            .virtual_base_offsets
                            .iter()
                            .find(|(n, _)| n == vb)
                            .map(|(_, o)| *o)?;
                        let vb_size = self
                            .sema
                            .struct_layouts
                            .get(vb)
                            .map(|l| l.size)
                            .unwrap_or(0);
                        let cell = t.vptr_offset;
                        (cell >= voff && cell < voff + vb_size)
                            .then(|| (vb.clone(), (cell - voff) as u32))
                    });
                    (
                        slot_idx,
                        t.vptr_offset as u32,
                        virtual_owner,
                        self.pmf_decl_id(&t.owner),
                    )
                })
        })
    }

    fn try_compile_pseudo_destructor(
        &mut self,
        access: &MemberAccess<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<bool, CompileError> {
        if !access.member.starts_with('~') {
            return Ok(false);
        }
        let obj_ty = self.get_expr_type_raw(access.object, ctx);
        let clean = obj_ty.strip_reference().strip_const();
        let target = if access.is_arrow {
            match clean {
                Type::Pointer(inner) => inner.strip_reference().strip_const(),
                _ => clean,
            }
        } else {
            clean
        };
        let target_is_scalar = target.is_scalar();
        // A class without a declared or synthesized destructor has only trivial
        // subobjects, so an explicit `p->~T()` call is a no-op.
        let target_is_trivial_class = if let Type::Struct(name) = target {
            self.lookup_struct_dtor(name).is_none()
        } else {
            false
        };
        if target_is_scalar || target_is_trivial_class {
            let ty = self.get_expr_type(access.object, ctx);
            self.compile_expr(access.object, ctx, code)?;
            if ty != Type::Void {
                code.push(OP_DROP);
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Returns the class name and effective receiver constness after walking
    /// any `operator->()` chain.
    pub(in crate::codegen) fn member_class_and_const(
        &self,
        obj_ty: &Type,
        is_arrow: bool,
    ) -> (String, bool) {
        let clean = obj_ty.strip_reference().strip_const();
        let fallback_const = crate::sema::receiver_is_const_type(obj_ty);
        if is_arrow {
            if let Type::Pointer(inner) = clean
                && let Type::Struct(s) = inner.strip_reference().strip_const()
            {
                return (
                    QualifiedName::new(s).strip_root().to_string(),
                    crate::sema::receiver_is_const_type(inner),
                );
            }
            if let Type::Struct(s) = clean {
                return self
                    .sema
                    .resolve_arrow_struct_name(s, fallback_const, crate::ast::ExprPos::new(0, 0))
                    .map(|(name, is_const)| {
                        (QualifiedName::new(&name).strip_root().to_string(), is_const)
                    })
                    .unwrap_or_else(|_| (String::new(), fallback_const));
            }
            return (String::new(), fallback_const);
        }
        if let Type::Struct(s) = clean {
            return (
                QualifiedName::new(s).strip_root().to_string(),
                fallback_const,
            );
        }
        (String::new(), fallback_const)
    }

    pub(in crate::codegen) fn member_class_name(&self, obj_ty: &Type, is_arrow: bool) -> String {
        self.member_class_and_const(obj_ty, is_arrow).0
    }

    /// Evaluates chained operator->() calls or pointer expressions to leave the
    /// target object pointer on the stack.
    pub(in crate::codegen) fn emit_arrow_chain(
        &mut self,
        object: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let obj_ty = self.get_expr_type_raw(object, ctx);
        let clean = obj_ty.strip_reference().strip_const();
        if let Type::Struct(s) = clean {
            let mut current = s.clone();
            let mut current_is_const = crate::sema::receiver_is_const_type(&obj_ty);
            self.compile_lvalue_addr(object, ctx, code)?;
            let mut visited = Vec::new();
            while !visited.iter().any(|v| v == &current) && visited.len() < 128 {
                visited.push(current.clone());
                let Some((m_idx, sig)) =
                    self.find_method_for_receiver(&current, "operator->", &[], current_is_const)
                else {
                    break;
                };
                code.push(OP_CALL);
                write_u32(code, m_idx);
                let ret = sig.return_type.strip_const();
                if let Type::Pointer(inner) = ret {
                    if matches!(inner.strip_reference().strip_const(), Type::Struct(_)) {
                        return Ok(());
                    }
                } else if let Type::Reference(inner) | Type::RvalueReference(inner) = ret {
                    let clean_inner = inner.strip_const();
                    if let Type::Pointer(ptr_inner) = clean_inner {
                        if matches!(ptr_inner.strip_reference().strip_const(), Type::Struct(_)) {
                            self.emit_load(clean_inner, 0, code);
                            return Ok(());
                        }
                    } else if let Type::Struct(next) = clean_inner {
                        current = next.clone();
                        current_is_const = inner.is_const();
                        continue;
                    }
                } else if let Type::Struct(next) = ret {
                    self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
                    current = next.clone();
                    current_is_const = sig.return_type.is_const();
                    continue;
                }
                break;
            }
            Ok(())
        } else {
            self.compile_expr(object, ctx, code)
        }
    }

    /// Evaluates the receiver and stores its address in a frame slot.
    fn emit_member_receiver(
        &mut self,
        object: &Expr,
        is_arrow: bool,
        this_slot: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if is_arrow {
            self.emit_arrow_chain(object, ctx, code)?;
        } else {
            self.compile_lvalue_addr(object, ctx, code)?;
        }
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1); // this_ptr
        Self::emit_slot_store(this_slot, ctx.fp_local, ctx.scratch1, code);
        Ok(())
    }

    /// Emits a virtual method call through the object's vtable.
    pub(in crate::codegen) fn compile_member_call_virtual(
        &mut self,
        site: CallSite<'_>,
        sig: FunctionSig,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let CallSite {
            class_name,
            args,
            slot_idx,
            vptr_offset,
            vptr_virtual_owner,
            registry_decl_id,
            this_slot,
            fn_slot,
            ret_adjust_slot,
            ..
        } = site;
        // The stored return adjustment converts the overrider's return
        // value to the slot owner's return type; when the static type is
        // more derived (covariant), subtract the owner->static adjustment
        // so the caller receives a static-type pointer.
        let ret_correction = self.covariant_ret_correction(class_name, &sig, slot_idx, vptr_offset);
        let ret_correction_hit = match registry_decl_id {
            Some(decl_id) => {
                let decl_ret =
                    self.sema
                        .struct_order
                        .get(decl_id as usize)
                        .and_then(|decl_class| {
                            crate::sema::find_sig(
                                self.sema,
                                decl_class,
                                &VirtualKey::from_sig(self.sema, &sig),
                            )
                            .map(|s| s.return_type.clone())
                        });
                match decl_ret {
                    Some(decl_ret) if decl_ret != sig.return_type => {
                        crate::sema::return_adjustment(&decl_ret, &sig.return_type, self.sema)
                    }
                    _ => 0,
                }
            }
            None => 0,
        };
        // Virtual dispatch via the vtable of this slot's owning subobject.
        self.load_vtable_slot(
            VTableDispatch {
                class_name: class_name.to_string(),
                vptr_virtual_owner,
                vptr_offset,
                slot_idx,
                this_slot,
                fn_slot,
                ret_adjust_slot,
                ret_correction,
                registry_decl_id,
                ret_correction_hit,
            },
            ctx,
            code,
        )?;

        // The implicit `this` argument comes first.
        Self::emit_slot_load(this_slot, ctx.fp_local, code);
        self.compile_call_arguments(
            args,
            (&sig.param_types, sig.qualifiers.is_variadic, 1),
            &[],
            ctx,
            code,
        )?;
        Self::emit_slot_load(fn_slot, ctx.fp_local, code);

        // The indirect call site needs the callee's exact Wasm signature
        // type, including the implicit `this` parameter.
        let mut params_wasm = wasm_params_from_types(&sig.param_types);
        if sig.qualifiers.is_variadic {
            params_wasm.push(TYPE_I32); // hidden varargs block
        }
        let results_wasm = wasm_result_types(&sig.return_type);
        let type_idx = self.module.add_type(params_wasm, results_wasm);

        code.push(OP_CALL_INDIRECT);
        write_u32(code, type_idx);
        code.push(0);
        if matches!(
            sig.return_type.strip_const(),
            Type::Pointer(_) | Type::Reference(_)
        ) {
            emit_return_adjustment(ret_adjust_slot, ctx, code);
        }
        self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
        Ok(())
    }

    fn covariant_ret_correction(
        &self,
        class_name: &str,
        sig: &FunctionSig,
        slot_idx: usize,
        vptr_offset: u32,
    ) -> i32 {
        if sig.return_type == Type::Void {
            return 0;
        }
        let key = VirtualKey::from_sig(self.sema, sig);
        let Some(layout) = self.sema.struct_layouts.get(class_name) else {
            return 0;
        };
        let Some(table) = layout
            .vtables
            .iter()
            .chain(layout.dropped_vtables.iter())
            .find(|t| {
                t.vptr_offset as u32 == vptr_offset
                    && t.slots.get(slot_idx).is_some_and(|s| s.key == key)
            })
        else {
            return 0;
        };
        let owner_ret =
            crate::sema::find_sig(self.sema, &table.owner, &key).map(|s| s.return_type.clone());
        match owner_ret {
            Some(owner_ret) if owner_ret != sig.return_type => {
                crate::sema::return_adjustment(&owner_ret, &sig.return_type, self.sema)
            }
            _ => 0,
        }
    }

    fn emit_this_address(&self, site: VTableDispatch, ctx: &FunctionContext, code: &mut Vec<u8>) {
        Self::emit_slot_load(site.this_slot, ctx.fp_local, code);
        if let Some((owner, inner)) = &site.vptr_virtual_owner {
            self.emit_base_adjustment(
                &Type::Struct(owner.clone()),
                &Type::Struct(site.class_name.clone()),
                code,
            );
            if *inner != 0 {
                code.push(OP_I32_CONST);
                write_i32(code, *inner as i32);
                code.push(OP_I32_ADD);
            }
        } else if site.vptr_offset != 0 {
            code.push(OP_I32_CONST);
            write_i32(code, site.vptr_offset as i32);
            code.push(OP_I32_ADD);
        }
    }

    fn emit_vptr_of_this(
        &mut self,
        site: VTableDispatch,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        self.emit_this_address(site.clone(), ctx, code);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0); // vptr
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch2);
    }

    fn emit_vtable_field_store(
        &mut self,
        field_offset: i32,
        target_slot: u32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        self.emit_vtable_field_load(field_offset, ctx, code);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, target_slot);
    }

    /// Loads the function index of a virtual call from the vtable and applies
    /// the entry's `this` adjustment. Each entry is twelve bytes:
    /// `[function_table_index: i32, this_adjustment: i32, return_adjustment: i32]`.
    fn load_vtable_slot(
        &mut self,
        site: VTableDispatch,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let slot_idx = site.slot_idx;
        // scratch2 holds the vtable base address.
        self.emit_vptr_of_this(site.clone(), ctx, code);
        // The loaded primary table may belong to a complete object whose
        // table for this slot's declaring class was dropped (cell
        // collision): resolve it through the registry. A miss keeps the
        // loaded primary table (standalone/static-primary objects).
        let consult = site.registry_decl_id.is_some()
            && self
                .func_indices
                .contains_key("__cppbolt_pmf_registry_lookup")
            && self.pmf_registry_count > 0;
        if let (Some(decl_id), Some(helper)) = (
            site.registry_decl_id,
            self.func_indices
                .get("__cppbolt_pmf_registry_lookup")
                .copied(),
        ) && consult
        {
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
            // Record which path's covariant correction applies: primary
            // entry adjustments are relative to the slot owner's return
            // type, dropped-table entries to the declaring class's.
            let store_correction = |code: &mut Vec<u8>, correction: i32| {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                code.push(OP_I32_CONST);
                write_i32(code, site.ret_adjust_slot as i32);
                code.push(OP_I32_ADD);
                code.push(OP_I32_CONST);
                write_i32(code, correction);
                code.push(OP_I32_STORE);
                write_u32(code, 2);
                write_u32(code, 0);
            };
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_I32_EQZ);
            code.push(OP_IF);
            code.push(0x40);
            store_correction(code, site.ret_correction);
            code.push(OP_ELSE);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.scratch2);
            store_correction(code, site.ret_correction_hit);
            code.push(OP_END);
        }
        self.emit_vtable_field_store((slot_idx * 12) as i32, site.fn_slot, ctx, code);
        // Adjust `this` by the vptr offset plus the per-slot adjustment.
        // Without a registry consult, reload the vptr (the adjustment
        // path may clobber scratch2); with one, scratch2 already holds
        // the resolved table and must not be reset to the primary.
        if !consult {
            self.emit_vptr_of_this(site.clone(), ctx, code);
        }
        self.emit_this_address(site.clone(), ctx, code);
        self.emit_vtable_field_load((slot_idx * 12 + 4) as i32, ctx, code);
        code.push(OP_I32_ADD);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Self::emit_slot_store(site.this_slot, ctx.fp_local, ctx.scratch1, code);
        // Load the covariant-return adjustment for after the call.
        if !consult {
            self.emit_vptr_of_this(site.clone(), ctx, code);
        }
        self.emit_vtable_field_load((slot_idx * 12 + 8) as i32, ctx, code);
        if consult {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, site.ret_adjust_slot);
            code.push(OP_I32_SUB);
        } else if site.ret_correction != 0 {
            code.push(OP_I32_CONST);
            write_i32(code, site.ret_correction);
            code.push(OP_I32_SUB);
        }
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1);
        Self::emit_slot_store(site.ret_adjust_slot, ctx.fp_local, ctx.scratch1, code);
        Ok(())
    }

    /// Emits a direct (non-virtual) method call.
    pub(in crate::codegen) fn compile_member_call_direct(
        &mut self,
        site: CallSite<'_>,
        sig: &FunctionSig,
        m_idx: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let CallSite {
            args, this_slot, ..
        } = site;
        if !sig.is_static {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, this_slot);
            if let Some(Type::Pointer(inner)) = sig.param_types.first()
                && let Type::Struct(method_class) = inner.strip_const()
            {
                self.emit_base_adjustment(
                    &Type::Struct(method_class.clone()),
                    &Type::Struct(site.class_name.to_string()),
                    code,
                );
            }
        }
        self.compile_call_arguments(
            args,
            (
                &sig.param_types,
                sig.qualifiers.is_variadic,
                usize::from(!sig.is_static),
            ),
            &[],
            ctx,
            code,
        )?;
        code.push(OP_CALL);
        write_u32(code, m_idx);
        self.register_returned_struct_temp(&sig.return_type, ctx, code)?;
        Ok(())
    }
}
