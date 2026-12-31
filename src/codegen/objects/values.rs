//! Support types for member call lowering.

use crate::codegen::calls::CallSite;
use crate::codegen::statements::local_initializers::InitCursor;
use crate::codegen::*;

pub(in crate::codegen) fn default_sig_from_class(class_name: &str) -> FunctionSig {
    FunctionSig {
        name: class_name.to_string(),
        mangled_name: class_name.to_string(),
        return_type: Type::Int,
        param_types: vec![Type::Pointer(Box::new(Type::Struct(
            class_name.to_string(),
        )))],
        default_args: Vec::new(),
        is_static: false,
        is_explicit: false,
        ref_qualifier: RefQualifier::None,
        qualifiers: FunctionQualifiers::default(),
        declaring_class: None,
    }
}

pub(in crate::codegen) type VirtualSlotInfo = (usize, u32, Option<(String, u32)>, Option<i64>);

pub(in crate::codegen) struct MemberDispatch<'e> {
    pub(in crate::codegen) site: CallSite<'e>,
    pub(in crate::codegen) sname: &'e str,
    pub(in crate::codegen) member: &'e str,
    pub(in crate::codegen) virtual_slot: Option<VirtualSlotInfo>,
    pub(in crate::codegen) resolved: Option<(u32, FunctionSig)>,
    pub(in crate::codegen) sig_for_key: Option<FunctionSig>,
}

#[derive(Clone)]
pub(in crate::codegen) struct VTableDispatch {
    pub(in crate::codegen) class_name: String,
    pub(in crate::codegen) vptr_virtual_owner: Option<(String, u32)>,
    pub(in crate::codegen) vptr_offset: u32,
    pub(in crate::codegen) slot_idx: usize,
    pub(in crate::codegen) this_slot: u32,
    pub(in crate::codegen) fn_slot: u32,
    pub(in crate::codegen) ret_adjust_slot: u32,
    /// Covariant correction: subtracted from the stored return adjustment
    /// when the static return type is more derived than the slot owner's.
    pub(in crate::codegen) ret_correction: i32,
    /// When set, the loaded primary vptr is resolved through the PMF
    /// registry with this declaring-class id before reading the entry.
    pub(in crate::codegen) registry_decl_id: Option<i64>,
    /// Return correction for the registry-hit path (dropped-table entry
    /// adjustments are relative to the declaring class's return type).
    pub(in crate::codegen) ret_correction_hit: i32,
}

impl<'a> Codegen<'a> {
    pub(in crate::codegen) fn emit_zero_value(&self, ty: &Type, code: &mut Vec<u8>) {
        match ty.strip_const() {
            Type::Float => {
                code.push(OP_F32_CONST);
                code.extend(&0.0f32.to_le_bytes());
            }
            Type::Double | Type::LongDouble => {
                code.push(OP_F64_CONST);
                code.extend(&0.0f64.to_le_bytes());
            }
            ty if ty.is_i64() => {
                code.push(OP_I64_CONST);
                write_i64(code, 0);
            }
            Type::MemberPointer { member_type, .. } => {
                Self::emit_null_member_pointer(member_type, code);
            }
            _ => {
                code.push(OP_I32_CONST);
                write_i32(code, 0);
            }
        }
    }

    /// Initializes a frame slot, calling a default constructor when available.
    pub(in crate::codegen) fn emit_zero_local(
        &mut self,
        ty: &Type,
        offset: u32,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let clean = ty.strip_const();
        if let Type::Struct(sname) = clean {
            if self.emit_default_ctor_call(sname, offset, ctx, code)? {
                return Ok(());
            }
            if let Some(layout) = self.sema.struct_layouts.get(sname).cloned() {
                for fld in &layout.fields {
                    let field_offset = offset
                        .checked_add(fld.offset as u32)
                        .ok_or_else(|| self.internal_error("object is too large"))?;
                    self.emit_zero_local(&fld.ty, field_offset, ctx, code)?;
                }
                return Ok(());
            }
        } else if let Type::Array(elem_ty, count) = clean {
            let elem_size = u32::try_from(elem_ty.size_of(&self.sema.struct_sizes))
                .map_err(|_| self.internal_error("array element is too large"))?;
            for i in 0..*count {
                let elem_offset = offset
                    .checked_add((i as u32) * elem_size)
                    .ok_or_else(|| self.internal_error("array is too large"))?;
                self.emit_zero_local(elem_ty, elem_offset, ctx, code)?;
            }
            return Ok(());
        }

        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        self.emit_zero_value(ty, code);
        self.emit_store(ty, offset, code);
        Ok(())
    }

    pub(in crate::codegen) fn emit_vtable_field_load(
        &mut self,
        field_offset: i32,
        ctx: &FunctionContext,
        code: &mut Vec<u8>,
    ) {
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.scratch2);
        code.push(OP_I32_CONST);
        write_i32(code, field_offset);
        code.push(OP_I32_ADD);
        code.push(OP_I32_LOAD);
        write_u32(code, 2);
        write_u32(code, 0);
    }

    pub(in crate::codegen) fn compile_struct_value_call(
        &mut self,
        name: &str,
        args: &[Expr],
        is_brace: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // A struct-valued call such as `Item(args)` produces a prvalue
        // in a heap temporary; the caller materializes and cleans it up.
        self.compile_guarded_heap_temp(name, ctx, code, |cg, ctx, code, temp_ptr_slot| {
            cg.emit_vtable_stores(&cg.vtable_installs(name), code, |code| {
                Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
            });
            cg.emit_vbptr_stores(name, true, code, |code| {
                Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
            });
            cg.compile_struct_value_ctor(name, temp_ptr_slot, args, is_brace, ctx, code)
        })
    }

    pub(in crate::codegen) fn compile_struct_value_ctor(
        &mut self,
        name: &str,
        temp_ptr_slot: u32,
        args: &[Expr],
        is_brace: bool,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let arg_types: Vec<Type> = args.iter().map(|a| self.get_expr_type(a, ctx)).collect();
        let is_same_struct = match arg_types.first() {
            Some(ty) => matches!(
            ty.strip_const().strip_reference(),
            Type::Struct(s) if QualifiedName::new(s).matches(QualifiedName::new(name))
            ),
            None => false,
        };
        if let [only] = args
            && is_same_struct
        {
            let is_const = arg_types[0].strip_reference().is_const();
            let move_ctor = if self.is_expr_xvalue(only, ctx) {
                self.find_move_constructor(name, true)
            } else {
                None
            };
            if let Some(ctor_idx) = move_ctor.or_else(|| self.find_copy_constructor(name, is_const))
            {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, temp_ptr_slot); // this
                self.compile_expr(only, ctx, code)?;
                code.push(OP_CALL);
                write_u32(code, ctor_idx);
            } else {
                let raw_size = self.sema.struct_layouts[name].size;
                self.compile_expr(only, ctx, code)?;
                code.push(OP_LOCAL_SET);
                write_u32(code, ctx.scratch1);
                super::cleanup::emit_struct_byte_copy(
                    raw_size,
                    0,
                    super::cleanup::ByteCopyAddr::Slot {
                        fp_local: ctx.fp_local,
                        slot: temp_ptr_slot,
                    },
                    super::cleanup::ByteCopyAddr::Local(ctx.scratch1),
                    code,
                );
            }
        } else if is_brace
            && !args.is_empty()
            && let Some((ctor_idx, sig, call_args)) = self.resolve_ilist_ctor_args(name, args, ctx)
        {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, temp_ptr_slot); // this
            self.emit_ctor_call_with_caller_cleanup((ctor_idx, &sig), &call_args, ctx, code)?;
        } else if let Some((ctor_idx, sig)) =
            self.find_constructor_sig_with_args(name, &arg_types, Some(args))
        {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, temp_ptr_slot); // this
            self.emit_ctor_call((ctor_idx, &sig), args, ctx, code)?;
        } else if self.sema.struct_layouts.contains_key(name) {
            self.compile_struct_value_aggregate(name, temp_ptr_slot, args, ctx, code)?;
        }
        Ok(())
    }

    fn compile_struct_value_aggregate(
        &mut self,
        name: &str,
        temp_ptr_slot: u32,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        let Some(layout) = self.sema.struct_layouts.get(name).cloned() else {
            return Ok(());
        };
        let mut field_idx = 0;
        let mut cursor = InitCursor { list: args, idx: 0 };
        let mut cleanups = Vec::new();
        for (base_name, base_off) in &layout.base_offsets {
            if let Some(base_layout) = self.sema.struct_layouts.get(base_name).cloned()
                && let Some(
                    Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. },
                ) = cursor.peek()
            {
                cursor.next();
                let base_slot = self.compute_base_ptr_slot(temp_ptr_slot, *base_off, ctx, code)?;
                self.compile_struct_value_ctor(base_name, base_slot, elements, true, ctx, code)?;
                self.register_aggregate_subobject_cleanup(
                    base_name,
                    base_slot,
                    &mut cleanups,
                    ctx,
                    code,
                )?;
                field_idx += base_layout.fields.len();
            }
        }
        for fld in layout.fields.iter().skip(field_idx) {
            // Calls without a lowered constructor still use the field-store path.
            if layout.has_user_declared_constructors
                && matches!(fld.ty.strip_const(), Type::Array(..))
                && let Some(init) = cursor.peek()
                && !matches!(
                    init,
                    Expr::InitializerList { .. } | Expr::TypedInitList { .. }
                )
            {
                cursor.next();
                Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
                self.compile_field_init_value(&fld.ty, init, ctx, code)?;
                self.emit_store(&fld.ty, fld.offset as u32, code);
                continue;
            }
            let mut default = InitCursor {
                list: fld.default_init.as_slice(),
                idx: 0,
            };
            let cursor = if cursor.is_empty() {
                &mut default
            } else {
                &mut cursor
            };
            self.compile_struct_value_element(
                (&fld.ty, fld.offset),
                (temp_ptr_slot, &mut cleanups),
                cursor,
                ctx,
                code,
            )?;
        }
        for clean_idx in cleanups {
            self.emit_mark_cleanup_inactive(clean_idx, ctx, code);
        }
        Ok(())
    }

    fn register_aggregate_subobject_cleanup(
        &self,
        sname: &str,
        slot: u32,
        cleanups: &mut Vec<usize>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Some(dtor_idx) = self.lookup_struct_dtor(sname) {
            let clean_idx = ctx.register_indirect_cleanup(dtor_idx, slot)?;
            self.emit_mark_cleanup_active(clean_idx, ctx, code);
            cleanups.push(clean_idx);
        }
        Ok(())
    }

    fn compile_struct_value_element(
        &mut self,
        (ty, offset): (&Type, usize),
        (slot, cleanups): (u32, &mut Vec<usize>),
        cursor: &mut InitCursor<'_>,
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        if let Type::Array(elem, count) = ty.strip_const() {
            let mut explicit;
            let cursor = if let Some(item @ Expr::InitializerList { elements, .. }) = cursor.peek()
                && !self.sema.is_subaggregate_element_init(elem, item)
            {
                cursor.next();
                explicit = InitCursor {
                    list: elements,
                    idx: 0,
                };
                &mut explicit
            } else {
                cursor
            };
            let stride = elem.size_of(&self.sema.struct_sizes);
            for i in 0..*count {
                self.compile_struct_value_element(
                    (elem, offset + i * stride),
                    (slot, cleanups),
                    cursor,
                    ctx,
                    code,
                )?;
            }
            return Ok(());
        }
        let init = cursor.next();
        if let Type::Struct(name) = ty.strip_const() {
            let element_slot = self.compute_base_ptr_slot(slot, offset, ctx, code)?;
            let args = match init {
                Some(
                    Expr::InitializerList { elements, .. } | Expr::TypedInitList { elements, .. },
                ) => elements,
                Some(Expr::Call { callee, args, .. }) if matches!(&**callee, Expr::Identifier(callee) if QualifiedName::new(callee).matches(QualifiedName::new(name))) => {
                    args
                }
                other => other.map(std::slice::from_ref).unwrap_or_default(),
            };
            self.emit_vtable_stores(&self.vtable_installs(name), code, |code| {
                Self::emit_slot_load(element_slot, ctx.fp_local, code);
            });
            self.emit_vbptr_stores(name, true, code, |code| {
                Self::emit_slot_load(element_slot, ctx.fp_local, code);
            });
            self.compile_struct_value_ctor(name, element_slot, args, false, ctx, code)?;
            return self.register_aggregate_subobject_cleanup(
                name,
                element_slot,
                cleanups,
                ctx,
                code,
            );
        }
        Self::emit_slot_load(slot, ctx.fp_local, code);
        match init {
            Some(Expr::InitializerList { elements, .. }) if elements.is_empty() => {
                self.emit_zero_value(ty, code)
            }
            Some(init) => self.compile_field_init_value(
                ty,
                super::constructors::unpack_single_element_init(init),
                ctx,
                code,
            )?,
            None => self.emit_zero_value(ty, code),
        }
        self.emit_store(ty, offset as u32, code);
        Ok(())
    }
}
