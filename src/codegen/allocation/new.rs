use crate::codegen::*;
use crate::sema::StructLayout;
use std::collections::HashSet;
pub(in crate::codegen) fn collect_alloc_call<'a>(
    expr: &'a Expr,
    stack: &mut Vec<&'a Expr>,
    calls: &mut HashSet<String>,
) {
    match expr {
        Expr::New {
            ty,
            args,
            array_size,
            placement,
            ..
        } => {
            if let Type::Struct(sname) = ty.strip_const() {
                crate::codegen::program::reachability::insert_lifecycle_calls(sname, calls);
            }
            for op in [
                "operator new",
                "operator new[]",
                "operator delete",
                "operator delete[]",
                "__cppbolt_aligned_allocate",
                "__cppbolt_aligned_deallocate",
                "__cppbolt_default_allocate_aligned_nothrow",
            ] {
                calls.insert(op.to_string());
            }
            stack.extend(args.iter());
            stack.extend(placement.iter());
            stack.extend(array_size.as_deref());
        }
        Expr::Delete { expr, .. } => {
            calls.insert("operator delete".to_string());
            calls.insert("operator delete[]".to_string());
            stack.push(expr);
        }
        _ => {}
    }
}
struct NewConstructSite<'a> {
    ty: &'a Type,
    args: &'a [Expr],
    obj_slot: u32,
    dealloc: Option<(u32, FunctionSig)>,
    placement: &'a [Expr],
    is_global: bool,
    value_init: bool,
}
impl<'a> Codegen<'a> {
    /// Lowers scalar/array `new`, including placement new.
    ///
    /// Class arrays reserve a four-byte element-count cookie before the user
    /// pointer so `delete[]` can run the right number of destructors.
    pub(in crate::codegen) fn compile_new(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::New {
            ty,
            args,
            is_array,
            placement,
            is_global,
            value_init,
            ..
        } = expr
        else {
            return Err(self.internal_error("unexpected expression kind"));
        };
        if *is_array {
            return self.compile_array_new(expr, ctx, code);
        }
        if !placement.is_empty() {
            return self.compile_placement_new(expr, ctx, code);
        }
        self.compile_scalar_new(ty, args, *value_init, *is_global, ctx, code)
    }
    /// Installs the vtable and runs the constructor (or scalar store) for an
    /// object whose address is stored in `obj_slot`.
    fn emit_construct_object_at(
        &mut self,
        ty: &Type,
        args: &[Expr],
        value_init: bool,
        obj_slot: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Type::Struct(sname) = ty.strip_const() {
            let arg_types: Vec<Type> = args.iter().map(|a| self.get_expr_type(a, ctx)).collect();
            let ctor = self.find_constructor_sig_with_args(sname, &arg_types, Some(args));
            // `new T()` zero-initializes before an implicit default ctor runs.
            // A user-provided ctor is left untouched, matching C++.
            // `new T()` zero-initializes the storage before any constructor
            // runs. A user-provided ctor cannot observe this except through
            // reads of uninitialized members, which are undefined.
            if value_init
                && args.is_empty()
                && let Some(layout) = self.sema.struct_layouts.get(sname)
            {
                let size = layout.size as u32;
                self.emit_zero_bytes_at(size, obj_slot, ctx, code);
            }
            self.emit_vtable_stores(&self.vtable_installs(sname), code, |code| {
                Self::emit_slot_load(obj_slot, ctx.fp_local, code);
            });
            if let Some((ctor_idx, sig)) = ctor {
                Self::emit_slot_load(obj_slot, ctx.fp_local, code); // this
                self.emit_ctor_call_with_caller_cleanup((ctor_idx, &sig), args, ctx, code)?;
            } else if args.len() == 1
                && matches!(
                arg_types[0].strip_const().strip_reference(),
                Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(sname))
                )
            {
                let size = self
                    .sema
                    .struct_layouts
                    .get(sname)
                    .map(|l| l.size)
                    .ok_or_else(|| self.internal_error("missing struct layout"))?;
                self.compile_lvalue_addr(&args[0], ctx, code)?;
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch1);
                crate::codegen::objects::cleanup::emit_struct_byte_copy(
                    size,
                    0,
                    crate::codegen::objects::cleanup::ByteCopyAddr::Slot {
                        fp_local: ctx.fp_local,
                        slot: obj_slot,
                    },
                    crate::codegen::objects::cleanup::ByteCopyAddr::Local(ctx.scratch1),
                    code,
                );
            } else if let Some(layout) = self.sema.struct_layouts.get(sname).cloned() {
                self.emit_construct_aggregate_at(&layout, args, obj_slot, ctx, code)?;
            }
        } else {
            self.emit_construct_scalar_at(ty, args, obj_slot, ctx, code)?;
        }
        Ok(())
    }
    fn emit_construct_aggregate_at(
        &mut self,
        layout: &StructLayout,
        args: &[Expr],
        obj_slot: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let mut field_idx = 0;
        for a in args {
            if let Some(fld) = layout.fields.get(field_idx) {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, obj_slot); // this
                let a_ty = self.get_expr_type(a, ctx);
                self.compile_expr(a, ctx, code)?;
                self.emit_conversion(&a_ty, &fld.ty, code);
                self.emit_store(&fld.ty, fld.offset as u32, code);
                field_idx += 1;
            }
        }
        while field_idx < layout.fields.len() {
            let fld = &layout.fields[field_idx];
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, obj_slot); // this
            self.emit_field_init_or_zero(fld, ctx, code)?;
            self.emit_store(&fld.ty, fld.offset as u32, code);
            field_idx += 1;
        }
        Ok(())
    }
    fn emit_construct_scalar_at(
        &mut self,
        ty: &Type,
        args: &[Expr],
        obj_slot: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, obj_slot);
        if args.is_empty() {
            self.emit_zero_value(ty, code);
        } else {
            let value_ty = self.get_expr_type(&args[0], ctx);
            self.compile_expr(&args[0], ctx, code)?;
            self.emit_conversion(&value_ty, ty, code);
        }
        self.emit_store(ty, 0, code);
        Ok(())
    }
    /// Zeroes `size` bytes at the address held in `addr_slot`. Whole words
    /// are stored in a loop and the tail byte by byte, so nothing past the
    /// object is written.
    pub(in crate::codegen) fn emit_zero_bytes_at(
        &self,
        size: u32,
        addr_slot: u32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        let words = size / 4 * 4;
        if words > 0 {
            code.push(OP_I32_CONST);
            write_i32(code, 0);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.ret_temp_i32);
            code.push(OP_BLOCK);
            code.push(0x40);
            code.push(OP_LOOP);
            code.push(0x40);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.ret_temp_i32);
            code.push(OP_I32_CONST);
            write_i32(code, words as i32);
            code.push(OP_I32_GE_U);
            code.push(OP_BR_IF);
            write_u32(code, 1);
            Self::emit_slot_load(addr_slot, ctx.fp_local, code);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.ret_temp_i32);
            code.push(OP_I32_ADD);
            code.push(OP_I32_CONST);
            write_i32(code, 0);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, 0);
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.ret_temp_i32);
            code.push(OP_I32_CONST);
            write_i32(code, 4);
            code.push(OP_I32_ADD);
            code.push(OP_LOCAL_SET);
            write_u32(code, ctx.ret_temp_i32);
            code.push(OP_BR);
            write_u32(code, 0);
            code.push(OP_END);
            code.push(OP_END);
        }
        for offset in words..size {
            Self::emit_slot_load(addr_slot, ctx.fp_local, code);
            code.push(OP_I32_CONST);
            write_i32(code, offset as i32);
            code.push(OP_I32_ADD);
            code.push(OP_I32_CONST);
            write_i32(code, 0);
            code.push(OP_I32_STORE8);
            write_u32(code, 2);
            write_u32(code, 0);
        }
    }

    pub(in crate::codegen) fn compile_implicit_alloc_call(
        &mut self,
        name: &str,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let is_new = name == "operator new" || name == "operator new[]";
        if is_new && let [sz] = args {
            if name == "operator new[]"
                && let Some((idx, _)) =
                    self.find_user_allocation("operator new", &[Type::UnsignedInt])
            {
                self.compile_expr(sz, ctx, code)?;
                code.push(OP_CALL);
                write_u32(code, idx);
                return Ok(());
            }
            let sz_ty = self.get_expr_type(sz, ctx);
            self.compile_expr(sz, ctx, code)?;
            self.emit_conversion(&sz_ty, &Type::UnsignedInt, code);
            if self.func_indices.contains_key("__cppbolt_default_allocate") {
                code.push(OP_CALL);
                write_u32(code, self.func_indices["__cppbolt_default_allocate"]);
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch1);
            } else {
                code.push(OP_CALL);
                write_u32(code, self.func_indices["malloc"]);
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch1);
                self.emit_new_null_check(code, ctx.scratch1, ctx)?;
            }
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.scratch1);
            return Ok(());
        }
        if is_new && args.len() >= 2 {
            return self.emit_tagged_alloc(args, ctx, code);
        }
        if !is_new && (1..=3).contains(&args.len()) {
            return self.emit_tagged_dealloc(name, args, ctx, code);
        }
        Err(self.internal_error("invalid implicit allocation/deallocation call"))
    }
    fn emit_construct_with_delete_guard(
        &mut self,
        site: NewConstructSite<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let NewConstructSite {
            ty,
            args,
            obj_slot,
            dealloc,
            placement,
            is_global,
            value_init,
        } = site;
        let can_throw = matches!(ty.strip_const(), Type::Struct(_))
            && self.sema.is_potentially_throwing(&Expr::New {
                ty: ty.clone(),
                args: args.to_vec(),
                is_array: false,
                array_size: None,
                placement: placement.to_vec(),
                is_global: false,
                value_init,
            });
        let has_dealloc = placement.is_empty() || dealloc.is_some();
        if !can_throw || !has_dealloc {
            return self.emit_construct_object_at(ty, args, value_init, obj_slot, ctx, code);
        }
        self.emit_ctor_guard_open(code);
        self.emit_construct_object_at(ty, args, value_init, obj_slot, ctx, code)?;
        self.emit_ctor_guard_catch(ctx, code);
        Self::emit_slot_load(obj_slot, ctx.fp_local, code);
        if let Some((del_idx, del_sig)) = dealloc {
            if del_sig.param_types.get(1).is_some_and(|p| {
                matches!(p.strip_const().strip_reference(), Type::Struct(n) | Type::Enum(n)
                    if n.contains("align_val_t"))
            }) {
                code.push(OP_I32_CONST);
                write_i32(code, ty.align_of(&self.sema.struct_aligns) as i32);
                for (i, p) in placement.iter().enumerate() {
                    self.compile_call_arg(p, del_sig.param_types.get(i + 2), ctx, code)?;
                }
            } else {
                for (i, p) in placement.iter().enumerate() {
                    let p_ty = del_sig.param_types.get(i + 1);
                    self.compile_call_arg(p, p_ty, ctx, code)?;
                }
            }
            code.push(OP_CALL);
            write_u32(code, del_idx);
        } else {
            self.emit_deallocate_stack_ptr(ty, false, is_global, code);
        }
        self.emit_ctor_guard_rethrow(ctx, code);
        Ok(())
    }

    pub(in crate::codegen) fn emit_ctor_guard_open(&mut self, code: &mut Vec<u8>) {
        code.push(OP_BLOCK);
        code.push(0x40);
        code.push(OP_BLOCK);
        code.push(TYPE_EXNREF);
        code.push(OP_TRY_TABLE);
        code.push(0x40);
        write_u32(code, 1);
        code.push(0x03); // catch_all_ref to the inner block
        write_u32(code, 0);
        self.current_block_depth += 3;
    }

    pub(in crate::codegen) fn emit_ctor_guard_catch(
        &mut self,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_END);
        code.push(OP_BR);
        write_u32(code, 1);
        code.push(OP_END);
        self.current_block_depth -= 2;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.unwind_exnref_local);
        self.emit_exit_guard(ctx.unwind_exnref_local, code);
    }

    pub(in crate::codegen) fn emit_ctor_guard_rethrow(
        &mut self,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.unwind_exnref_local);
        code.push(OP_THROW_REF);
        code.push(OP_END);
        self.current_block_depth -= 1;
    }

    fn compile_placement_new(
        &mut self,
        expr: &Expr,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Expr::New {
            ty,
            args,
            placement,
            is_global,
            value_init,
            ..
        } = expr
        else {
            return Err(self.internal_error("unexpected expression kind"));
        };
        let is_global = *is_global;
        let place_slot = ctx.alloc_frame(4, 4)?;
        let placement_types: Vec<Type> = placement
            .iter()
            .map(|p| self.get_expr_type(p, ctx))
            .collect();
        let pass_align = if let Some((alloc_idx, alloc_sig)) =
            self.find_alloc_func(ty, (false, is_global), placement, &placement_types)
        {
            self.emit_selected_placement_alloc(ty, placement, (alloc_idx, &alloc_sig), ctx, code)?
        } else if let ([arg], [tag_ty]) = (placement.as_slice(), placement_types.as_slice()) {
            self.emit_placement_alloc_fallback(ty, arg, tag_ty, ctx, code)?
        } else {
            return Err(self.internal_error("missing placement allocation function"));
        };
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1); // placement ptr
        Self::emit_slot_store(place_slot, ctx.fp_local, ctx.scratch1, code);
        let nothrow =
            placement_types.len() == 1 && placement_types[0].to_c_type().contains("nothrow_t");
        if nothrow {
            Self::emit_slot_load(place_slot, ctx.fp_local, code);
            code.push(OP_IF);
            code.push(0x40);
        }
        let mut dealloc_types = placement_types;
        if pass_align {
            dealloc_types.insert(0, Type::Enum("align_val_t".to_string()));
        }
        let dealloc = self.find_dealloc_func(ty, (false, is_global), &dealloc_types);
        self.emit_construct_with_delete_guard(
            NewConstructSite {
                ty,
                args,
                obj_slot: place_slot,
                dealloc,
                placement,
                is_global,
                value_init: *value_init,
            },
            ctx,
            code,
        )?;
        if nothrow {
            code.push(OP_END);
        }
        Self::emit_slot_load(place_slot, ctx.fp_local, code);
        Ok(())
    }
    fn compile_scalar_new(
        &mut self,
        ty: &Type,
        args: &[Expr],
        value_init: bool,
        is_global: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let size = i32::try_from(ty.size_of(&self.sema.struct_sizes))
            .map_err(|_| self.internal_error("object is too large"))?;
        if size <= 0 {
            return Err(self.internal_error("object has no size"));
        }
        let obj_slot = ctx.alloc_frame(4, 4)?;
        let align = ty.align_of(&self.sema.struct_aligns) as i32;
        code.push(OP_I32_CONST);
        write_i32(code, size);
        self.emit_scalar_allocation(ty, align, is_global, ctx, code)?;
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1); // heap obj ptr
        self.emit_new_null_check(code, ctx.scratch1, ctx)?;
        Self::emit_slot_store(obj_slot, ctx.fp_local, ctx.scratch1, code);
        self.emit_construct_with_delete_guard(
            NewConstructSite {
                ty,
                args,
                obj_slot,
                dealloc: None,
                placement: &[],
                is_global,
                value_init,
            },
            ctx,
            code,
        )?;
        Self::emit_slot_load(obj_slot, ctx.fp_local, code);
        Ok(())
    }
    /// A throwing allocation function reports failure by raising
    /// `std::bad_alloc`. The null result from the underlying allocator is
    /// turned into that exception through the standard library's throw helper.
    pub(in crate::codegen) fn emit_new_null_check(
        &mut self,
        code: &mut Vec<u8>,
        pointer_local: u32,
        ctx: &mut FunctionContext,
    ) -> Result<(), CompileError> {
        code.push(OP_LOCAL_GET);
        write_u32(code, pointer_local);
        code.push(OP_I32_EQZ);
        code.push(OP_IF);
        code.push(0x40);
        self.emit_allocation_exception("std::bad_alloc", ctx, code)?;
        code.push(OP_END);
        Ok(())
    }
}
