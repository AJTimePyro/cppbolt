//! Support types for member call lowering.

use super::*;

pub(super) fn default_sig_from_class(class_name: &str) -> FunctionSig {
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

pub(super) struct MemberDispatch<'e> {
    pub(super) site: CallSite<'e>,
    pub(super) sname: &'e str,
    pub(super) member: &'e str,
    pub(super) virtual_slot: Option<(usize, u32)>,
    pub(super) resolved: Option<(u32, FunctionSig)>,
    pub(super) sig_for_key: Option<FunctionSig>,
}

#[derive(Clone, Copy)]
pub(super) struct VTableDispatch {
    pub(super) vptr_offset: u32,
    pub(super) slot_idx: usize,
    pub(super) this_slot: u32,
    pub(super) fn_slot: u32,
    pub(super) ret_adjust_slot: u32,
}

impl<'a> Codegen<'a> {
    /// Loads a field of the vtable pointer that `emit_vptr_of_this` stashed in
    /// `scratch2`.
    pub(super) fn emit_vtable_field_load(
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

    pub(super) fn compile_struct_value_call(
        &mut self,
        name: &str,
        args: &[Expr],
        ctx: &mut FunctionContext,
        code: &mut Vec<u8>,
    ) -> Result<(), CompileError> {
        // A struct-valued call such as `Item(args)` produces a prvalue
        // in a heap temporary; the caller materializes and cleans it up.
        let size = i32::try_from(self.sema.struct_layouts[name].size)
            .map_err(|_| self.internal_error("object is too large"))?;
        let temp_ptr_slot = ctx.alloc_frame(4, 4)?;
        code.push(OP_I32_CONST);
        write_i32(code, size);
        code.push(OP_CALL);
        write_u32(code, self.func_indices["malloc"]);
        code.push(OP_LOCAL_SET);
        write_u32(code, ctx.scratch1); // temp_ptr
        Self::emit_slot_store(temp_ptr_slot, ctx.fp_local, ctx.scratch1, code);

        for (vptr_offset, v_off) in self.vtable_installs(name) {
            Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
            code.push(OP_I32_CONST);
            write_i32(code, v_off as i32);
            code.push(OP_I32_STORE);
            write_u32(code, 2);
            write_u32(code, vptr_offset);
        }

        self.compile_struct_value_ctor(name, temp_ptr_slot, args, ctx, code)?;

        // Save the temporary pointer in a frame slot so statement
        // cleanup can destroy and free it after the full expression.
        let (temp_slot, clean_idx) = self.acquire_temp_slot_and_cleanup(name, ctx, code)?;
        code.push(OP_LOCAL_GET);
        write_u32(code, ctx.fp_local);
        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        code.push(OP_I32_STORE);
        write_u32(code, 2);
        write_u32(code, temp_slot);
        ctx.temp_objects
            .push((name.to_string(), temp_slot, true, clean_idx));

        Self::emit_slot_load(temp_ptr_slot, ctx.fp_local, code);
        Ok(())
    }

    pub(super) fn compile_struct_value_ctor(
        &mut self,
        name: &str,
        temp_ptr_slot: u32,
        args: &[Expr],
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
            if let Some(ctor_idx) = self.find_copy_constructor(name, is_const) {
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
                super::raii::emit_struct_byte_copy(
                    raw_size,
                    0,
                    super::raii::ByteCopyAddr::Slot {
                        fp_local: ctx.fp_local,
                        slot: temp_ptr_slot,
                    },
                    super::raii::ByteCopyAddr::Local(ctx.scratch1),
                    code,
                );
            }
        } else if let Some((ctor_idx, sig)) =
            self.find_constructor_sig_with_args(name, &arg_types, Some(args))
        {
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, temp_ptr_slot); // this
            let full_args = self.constructor_arguments(&sig, args);
            self.compile_call_arguments_and_deactivate_byval(
                &full_args,
                &sig.param_types,
                1,
                ctx,
                code,
            )?;
            code.push(OP_CALL);
            write_u32(code, ctor_idx);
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
        let mut elem_idx = 0;
        for (base_name, base_off) in &layout.base_offsets {
            if let Some(base_layout) = self.sema.struct_layouts.get(base_name).cloned()
                && elem_idx < args.len()
                && matches!(
                    &args[elem_idx],
                    Expr::InitializerList { .. } | Expr::TypedInitList { .. }
                )
            {
                let sub_elements = match &args[elem_idx] {
                    Expr::InitializerList { elements, .. }
                    | Expr::TypedInitList { elements, .. } => elements.as_slice(),
                    _ => &[],
                };
                let base_slot = self.compute_base_ptr_slot(temp_ptr_slot, *base_off, ctx, code)?;
                self.compile_struct_value_ctor(base_name, base_slot, sub_elements, ctx, code)?;
                elem_idx += 1;
                field_idx += base_layout.fields.len();
            }
        }
        while elem_idx < args.len() {
            let a = &args[elem_idx];
            if let Some(fld) = layout.fields.get(field_idx) {
                code.push(OP_LOCAL_GET);
                write_u32(code, ctx.fp_local);
                code.push(OP_I32_LOAD);
                write_u32(code, 2);
                write_u32(code, temp_ptr_slot); // this
                let a_ty = self.get_expr_type(a, ctx);
                self.compile_expr(a, ctx, code)?;
                self.emit_conversion(&a_ty, &fld.ty, code);
                self.emit_store(&fld.ty, fld.offset as u32, code);
                field_idx += 1;
            }
            elem_idx += 1;
        }
        while field_idx < layout.fields.len() {
            let fld = &layout.fields[field_idx];
            code.push(OP_LOCAL_GET);
            write_u32(code, ctx.fp_local);
            code.push(OP_I32_LOAD);
            write_u32(code, 2);
            write_u32(code, temp_ptr_slot); // this
            self.emit_field_init_or_zero(fld, ctx, code)?;
            self.emit_store(&fld.ty, fld.offset as u32, code);
            field_idx += 1;
        }
        Ok(())
    }
}
